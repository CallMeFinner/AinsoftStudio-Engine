//! Play-mode physics (Phase 1).
//!
//! The editor `Scene` is never touched while playing: `from_scene`
//! copies what physics needs into a private Rapier world, `step`
//! advances that world, and `transform` reports where a node is now.
//! Stop drops the world, so the scene is exactly as it was before Play.
//!
//! Rapier builds on glam 0.33 (through glamx) while the engine is on
//! glam 0.34, so the two never share a type. Every value crosses the
//! boundary as a plain `[f32; N]` array (`to_array` / `from_array`).

use std::collections::{HashMap, HashSet};

use ainsoft_core::{glam, BodyType, NodeId, NodeKind, Scene, Transform};
use rapier3d::glamx::{Pose3, Quat as PhysQuat, Vec3 as PhysVec3};
use rapier3d::prelude::*;

/// Fixed simulation step: 60 Hz, independent of the render frame rate.
pub const STEP: f32 = 1.0 / 60.0;

/// Longest stretch of simulated time one frame may owe. A hitch (app
/// backgrounded, slow frame) must not trigger a catch-up spiral, so
/// anything beyond this is discarded.
pub const MAX_ACCUMULATED: f32 = 5.0 * STEP;

/// Half the side of the ground slab on X and Z. Big enough that nothing
/// in an editor scene walks off it; the grid is only visual.
const GROUND_HALF_EXTENT: f32 = 500.0;
const GROUND_HALF_THICKNESS: f32 = 0.5;

fn to_phys_vec(v: glam::Vec3) -> PhysVec3 {
    PhysVec3::from_array(v.to_array())
}

fn to_phys_quat(q: glam::Quat) -> PhysQuat {
    PhysQuat::from_array(q.to_array())
}

fn from_phys_vec(v: PhysVec3) -> glam::Vec3 {
    glam::Vec3::from_array(v.to_array())
}

fn from_phys_quat(q: PhysQuat) -> glam::Quat {
    glam::Quat::from_array(q.to_array())
}

/// Unit quaternion for Rapier even if the scene holds a NaN or
/// unnormalized rotation (same repair `Transform::to_matrix` applies).
fn safe_rotation(q: glam::Quat) -> glam::Quat {
    if q.is_normalized() {
        q
    } else if q.is_finite() && q.length_squared() > 1e-12 {
        q.normalize()
    } else {
        glam::Quat::IDENTITY
    }
}

/// How far a node's collider reaches below its center. Keep in step with
/// the shapes built in `from_scene`.
fn half_extent_y(kind: NodeKind, scale: glam::Vec3, rotation: glam::Quat) -> f32 {
    let ax = rotation * glam::Vec3::X;
    let ay = rotation * glam::Vec3::Y;
    let az = rotation * glam::Vec3::Z;
    match kind {
        NodeKind::Cube => {
            let h = scale * 0.5;
            ax.y.abs() * h.x + ay.y.abs() * h.y + az.y.abs() * h.z
        }
        NodeKind::Sphere => 0.5 * scale.x,
        NodeKind::Cylinder => {
            let half_h = 0.5 * scale.y;
            let radius = 0.4 * scale.x;
            let c = ay.y.abs().min(1.0);
            half_h * c + radius * (1.0 - c * c).sqrt()
        }
        NodeKind::Plane => {
            ax.y.abs() * 0.5 * scale.x + ay.y.abs() * 0.02 + az.y.abs() * 0.5 * scale.z
        }
        NodeKind::Cone => {
            // Either the apex or the rim of the base is lowest.
            let c = ay.y.clamp(-1.0, 1.0);
            let apex = 0.5 * scale.y * c;
            let rim = apex + 0.4 * scale.x * (1.0 - c * c).sqrt();
            rim.max(-apex)
        }
        NodeKind::Capsule => 0.3 * scale.y * ay.y.abs() + 0.35 * scale.x,
        NodeKind::Torus => 0.32 * (scale.x * ax.y).hypot(scale.z * az.y) + 0.16 * scale.x,
        NodeKind::Ground | NodeKind::Group => 0.0,
    }
}

struct Tracked {
    handle: RigidBodyHandle,
    collider: ColliderHandle,
    /// Scale is not simulated; it is carried through so `transform`
    /// returns a complete `Transform` the renderer can use as is.
    scale: glam::Vec3,
}

/// A private Rapier world built from one `Scene` snapshot.
pub struct PhysicsWorld {
    pub hud: crate::hud::Hud,
    pipeline: PhysicsPipeline,
    params: IntegrationParameters,
    islands: IslandManager,
    broad_phase: BroadPhaseBvh,
    narrow_phase: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    soft_bodies: SoftBodySet,
    ccd: CCDSolver,
    gravity: PhysVec3,
    tracked: HashMap<NodeId, Tracked>,
    names: HashMap<String, NodeId>,
    pub said: Vec<String>,
    /// Total `say` calls, so the editor can tell a new message from an old one.
    pub say_count: u64,
    /// Top of the ground, if the scene has one.
    ground_top: Option<f32>,
    ground: Option<NodeId>,
    kinds: HashMap<NodeId, NodeKind>,
    accumulator: f32,
    /// Node name behind each collider (the ground is left out).
    collider_names: HashMap<ColliderHandle, String>,
    /// Pairs that were already touching after the previous step.
    touching: HashSet<(ColliderHandle, ColliderHandle)>,
    /// Names of objects that started touching another object.
    collisions: Vec<String>,
    pub saved_data: HashMap<String, String>,
}

impl PhysicsWorld {
    /// Ground is a static slab (top at node Y); every other visible node,
    /// parented or not, gets a collider matching its mesh. Groups have none.
    pub fn from_scene(scene: &Scene) -> Self {
        let mut world = Self {
            pipeline: PhysicsPipeline::new(),
            params: IntegrationParameters {
                dt: STEP,
                ..IntegrationParameters::default()
            },
            islands: IslandManager::new(),
            broad_phase: BroadPhaseBvh::new(),
            narrow_phase: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            soft_bodies: SoftBodySet::new(),
            ccd: CCDSolver::new(),
            gravity: PhysVec3::new(0.0, scene.gravity, 0.0),
            tracked: HashMap::new(),
            names: HashMap::new(),
            hud: Default::default(),
            said: Vec::new(),
            say_count: 0,
            ground_top: None,
            ground: None,
            kinds: HashMap::new(),
            accumulator: 0.0,
            collider_names: HashMap::new(),
            touching: HashSet::new(),
            collisions: Vec::new(),
            saved_data: scene.saved_data.clone(),
        };

        let ground_top: Option<f32> = scene
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Ground)
            .map(|n| n.transform.position.y);
        world.ground_top = ground_top;
        for node in scene.nodes() {
            // Every node stores a world transform, parented or not.
            if node.kind == NodeKind::Group {
                continue;
            }
            let t = node.transform;
            let rotation = safe_rotation(t.rotation);
            let mut position = t.position;
            // A hidden node is not drawn, so it must not collide either
            // (otherwise it acts as an invisible wall). Ground is never drawn
            // as an object and always stays.
            if !node.visible && node.kind != NodeKind::Ground {
                continue;
            }
            let settings = node.physics.sanitized();
            let dynamic = settings.body_type == BodyType::Dynamic && node.kind != NodeKind::Ground;
            let builder = if dynamic {
                // Fast or thin bodies must not tunnel through the ground slab.
                RigidBodyBuilder::dynamic().ccd_enabled(true)
            } else {
                RigidBodyBuilder::fixed()
            };
            if dynamic {
                if let Some(top) = ground_top {
                    let lowest = position.y - half_extent_y(node.kind, t.scale, rotation);
                    if lowest < top {
                        position.y += top - lowest + 0.001;
                    }
                }
            }
            let pose = Pose3::from_parts(to_phys_vec(position), to_phys_quat(rotation));
            let body = world.bodies.insert(builder.pose(pose));
            let shape = match node.kind {
                // Skipped above.
                NodeKind::Group => continue,
                NodeKind::Ground => ColliderBuilder::cuboid(
                    GROUND_HALF_EXTENT,
                    GROUND_HALF_THICKNESS,
                    GROUND_HALF_EXTENT,
                )
                .translation(PhysVec3::new(0.0, -GROUND_HALF_THICKNESS, 0.0)),
                NodeKind::Cube => {
                    let half = t.scale * 0.5;
                    ColliderBuilder::cuboid(half.x, half.y, half.z)
                }
                // Sphere scale is kept uniform by the editor and by
                // `Scene::validate`, so one axis gives the radius.
                NodeKind::Sphere => ColliderBuilder::ball(0.5 * t.scale.x),
                NodeKind::Cylinder => ColliderBuilder::cylinder(0.5 * t.scale.y, 0.4 * t.scale.x),
                NodeKind::Plane => ColliderBuilder::cuboid(0.5 * t.scale.x, 0.02, 0.5 * t.scale.z),
                NodeKind::Cone => ColliderBuilder::cone(0.5 * t.scale.y, 0.4 * t.scale.x),
                NodeKind::Capsule => ColliderBuilder::capsule_y(0.3 * t.scale.y, 0.35 * t.scale.x),
                NodeKind::Torus => {
                    // Ring of balls: the hole stays open.
                    let parts = (0..12)
                        .map(|i| {
                            let a = std::f32::consts::TAU * i as f32 / 12.0;
                            (
                                Pose3::from_parts(
                                    PhysVec3::new(
                                        0.32 * t.scale.x * a.cos(),
                                        0.0,
                                        0.32 * t.scale.z * a.sin(),
                                    ),
                                    PhysQuat::IDENTITY,
                                ),
                                SharedShape::ball(0.16 * t.scale.x),
                            )
                        })
                        .collect();
                    ColliderBuilder::compound(parts)
                }
            }
            .restitution(settings.restitution)
            .friction(settings.friction);
            // Inspector "Mass" is the body's mass in kg. It used to be passed
            // as density, so the real mass was Mass x volume (a scale-3 cube
            // weighed 27x more than its Mass field said).
            let shape = if dynamic {
                shape.mass(settings.mass)
            } else {
                shape
            };
            let collider = world
                .colliders
                .insert_with_parent(shape, body, &mut world.bodies);
            if node.kind != NodeKind::Ground {
                world.collider_names.insert(collider, node.name.clone());
            }
            // First node wins on duplicate names, like the preview.
            world
                .names
                .entry(node.name.to_ascii_lowercase())
                .or_insert(node.id);
            world.kinds.insert(node.id, node.kind);
            if node.kind == NodeKind::Ground {
                world.ground.get_or_insert(node.id);
            }
            world.tracked.insert(
                node.id,
                Tracked {
                    handle: body,
                    collider,
                    scale: t.scale,
                },
            );
        }
        world
    }

    /// Runs one fixed step.
    pub fn step(&mut self) {
        self.pipeline.step(
            self.gravity,
            &self.params,
            &mut self.islands,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.soft_bodies,
            &mut self.ccd,
            &(),
            &(),
        );
        self.record_collisions();
    }

    /// Notes every pair of objects that began touching in this step.
    fn record_collisions(&mut self) {
        let now: HashSet<_> = self
            .narrow_phase
            .contact_pairs()
            .filter(|pair| pair.has_any_active_contact())
            .map(|pair| (pair.collider1, pair.collider2))
            .filter(|(a, b)| {
                self.collider_names.contains_key(a) && self.collider_names.contains_key(b)
            })
            .collect();
        let mut started: Vec<_> = now
            .difference(&self.touching)
            .flat_map(|(a, b)| [&self.collider_names[a], &self.collider_names[b]])
            .cloned()
            .collect();
        started.sort();
        self.collisions.append(&mut started);
        self.touching = now;
    }

    /// Objects that started touching another object since the last call.
    pub fn take_collisions(&mut self) -> Vec<String> {
        std::mem::take(&mut self.collisions)
    }

    /// Feeds one frame's elapsed time in and runs as many fixed steps as
    /// it covers. The accumulator is capped at `MAX_ACCUMULATED` (excess
    /// discarded). While paused, simply do not call this: no time is
    /// added, so Resume continues without a catch-up burst.
    /// Returns the number of steps run.
    pub fn advance(&mut self, dt: f32) -> u32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        self.accumulator = (self.accumulator + dt).min(MAX_ACCUMULATED);
        let mut steps = 0;
        while self.accumulator >= STEP {
            self.step();
            self.accumulator -= STEP;
            steps += 1;
        }
        steps
    }

    /// Current simulated transform of `id`, or `None` if it has no body.
    pub fn transform(&self, id: NodeId) -> Option<Transform> {
        let tracked = self.tracked.get(&id)?;
        let pose = self.bodies.get(tracked.handle)?.position();
        Some(Transform {
            position: from_phys_vec(pose.translation),
            rotation: from_phys_quat(pose.rotation),
            scale: tracked.scale,
        })
    }

    fn body_mut(&mut self, name: &str) -> Option<&mut RigidBody> {
        let id = *self.names.get(&name.to_ascii_lowercase())?;
        let handle = self.tracked.get(&id)?.handle;
        self.bodies.get_mut(handle)
    }
}

impl ainsoft_script::ScriptHost for PhysicsWorld {
    fn object_names(&self) -> Vec<String> {
        {
            let mut v: Vec<_> = self.names.keys().cloned().collect();
            v.sort();
            v
        }
    }

    fn position(&self, name: &str) -> Option<glam::Vec3> {
        let id = self.names.get(&name.to_ascii_lowercase())?;
        let body = self.bodies.get(self.tracked.get(id)?.handle)?;
        Some(from_phys_vec(body.position().translation))
    }

    fn grounded(&self, name: &str) -> bool {
        let Some(id) = self.names.get(&name.to_ascii_lowercase()) else {
            return false;
        };
        let Some(tracked) = self.tracked.get(id) else {
            return false;
        };
        // Real contact: something touches this object from below, so the
        // contact normal (pointing from the first collider to the second)
        // must point down away from this object, or up toward it.
        self.narrow_phase.contact_pairs().any(|pair| {
            if !pair.has_any_active_contact() {
                return false;
            }
            let sign = if pair.collider1 == tracked.collider {
                -1.0
            } else if pair.collider2 == tracked.collider {
                1.0
            } else {
                return false;
            };
            pair.manifolds()
                .iter()
                .any(|m| sign * m.data.normal.y > 0.5)
        })
    }

    fn move_object(&mut self, name: &str, delta: glam::Vec3) -> bool {
        let Some(&id) = self.names.get(&name.to_ascii_lowercase()) else {
            return false;
        };
        let Some(tracked) = self.tracked.get(&id) else {
            return false;
        };
        let scale = tracked.scale;
        let Some(body) = self.bodies.get_mut(tracked.handle) else {
            return false;
        };
        let pose = *body.position();
        let moved = from_phys_vec(pose.translation) + delta;
        let mut target = to_phys_vec(ainsoft_core::clamp_position(moved));
        // A script move must not push an object under the ground. It never
        // lifts one that already starts lower, and the ground itself (and a
        // scene without ground) moves freely.
        if let Some(top) = self.ground_top.filter(|_| self.ground != Some(id)) {
            let rotation = from_phys_quat(pose.rotation);
            let floor = top + half_extent_y(self.kinds[&id], scale, rotation);
            target.y = target.y.max(floor.min(pose.translation.y));
        }
        body.set_position(Pose3::from_parts(target, pose.rotation), true);
        // Stop only the axes being moved: walking must not cancel a fall
        // or a jump.
        let mut velocity = body.linvel();
        if delta.x != 0.0 {
            velocity.x = 0.0;
        }
        if delta.y != 0.0 {
            velocity.y = 0.0;
        }
        if delta.z != 0.0 {
            velocity.z = 0.0;
        }
        body.set_linvel(velocity, true);
        true
    }

    fn rotate_object(&mut self, name: &str, rotation: glam::Quat) -> bool {
        let Some(&id) = self.names.get(&name.to_ascii_lowercase()) else {
            return false;
        };
        let Some(tracked) = self.tracked.get(&id) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(tracked.handle) else {
            return false;
        };
        let pose = *body.position();
        body.set_position(
            Pose3::from_parts(
                pose.translation,
                to_phys_quat(rotation * from_phys_quat(pose.rotation)),
            ),
            true,
        );
        body.set_angvel(PhysVec3::ZERO, true);
        true
    }

    fn jump_object(&mut self, name: &str, power: f32) -> bool {
        let Some(body) = self.body_mut(name) else {
            return false;
        };
        // Clamp so a typo like `jump 500` cannot launch the body away.
        // Clean vertical jump: sideways drift made the cube slide and
        // look stretched while airborne.
        body.set_linvel(PhysVec3::new(0.0, power.clamp(0.0, 50.0), 0.0), true);
        body.set_angvel(PhysVec3::ZERO, true);
        true
    }

    fn push_object(&mut self, name: &str, velocity: glam::Vec3) -> bool {
        let Some(body) = self.body_mut(name) else {
            return false;
        };
        // Impulse = velocity change x mass, so `push right 3` feels the
        // same on a heavy cube as on a light one. Fixed bodies ignore it.
        let change = velocity.clamp_length_max(50.0);
        body.apply_impulse(to_phys_vec(change) * body.mass(), true);
        true
    }

    fn velocity(&self, name: &str) -> Option<glam::Vec3> {
        let id = self.names.get(&name.to_ascii_lowercase())?;
        let body = self.bodies.get(self.tracked.get(id)?.handle)?;
        Some(from_phys_vec(body.linvel()))
    }

    fn set_velocity(&mut self, name: &str, velocity: glam::Vec3) -> bool {
        let Some(body) = self.body_mut(name) else {
            return false;
        };
        // Same limit as `jump` and `push`.
        body.set_linvel(to_phys_vec(velocity.clamp_length_max(50.0)), true);
        true
    }

    fn effect(&mut self, effect: ainsoft_script::Effect) {
        self.hud.apply(effect);
    }

    fn say(&mut self, text: &str) {
        self.say_count += 1;
        self.said.push(text.to_string());
        if self.said.len() > 20 {
            self.said.remove(0);
        }
    }
    fn save_data(&mut self, key: &str, value: &str) {
        self.saved_data.insert(key.to_string(), value.to_string());
    }
    fn load_data(&self, key: &str) -> Option<String> {
        self.saved_data.get(key).cloned()
    }
    fn delete_data(&mut self, key: &str) {
        self.saved_data.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    fn assert_near(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-5, "{a:?} != {b:?}");
    }

    fn scene_with_cube(transform: Transform) -> (Scene, NodeId) {
        let mut scene = Scene::new("Test");
        scene.add_node_kind("Ground", NodeKind::Ground, None, Transform::default());
        let cube = scene.add_node_kind("Cube", NodeKind::Cube, None, transform);
        (scene, cube)
    }

    #[test]
    fn landing_on_an_object_reports_one_collision_per_side() {
        let (mut scene, lower) =
            scene_with_cube(Transform::from_position(Vec3::new(0.0, 0.5, 0.0)));
        scene.node_mut(lower).expect("cube").physics.body_type = BodyType::Dynamic;
        let upper = scene.add_node_kind(
            "Box",
            NodeKind::Cube,
            None,
            Transform::from_position(Vec3::new(0.0, 3.0, 0.0)),
        );
        scene.node_mut(upper).expect("box").physics.body_type = BodyType::Dynamic;
        let mut world = PhysicsWorld::from_scene(&scene);
        let mut hits = Vec::new();
        for _ in 0..180 {
            world.step();
            hits.append(&mut world.take_collisions());
        }
        assert_eq!(hits.iter().filter(|n| *n == "Box").count(), 1, "{hits:?}");
        assert_eq!(hits.iter().filter(|n| *n == "Cube").count(), 1, "{hits:?}");
    }

    #[test]
    fn grounded_needs_a_real_contact_below() {
        use ainsoft_script::ScriptHost;
        // In the air: not grounded, even though it will land later.
        let (scene, _) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 3.0, 0.0)));
        let mut world = PhysicsWorld::from_scene(&scene);
        world.step();
        assert!(!world.grounded("cube"));
        // Landed on the ground: grounded.
        for _ in 0..180 {
            world.step();
        }
        assert!(world.grounded("cube"));

        // Standing on a raised platform: grounded far above y=0.6, which
        // the old height check got wrong.
        let (mut scene, _) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 4.0, 0.0)));
        scene.add_node_kind(
            "Platform",
            NodeKind::Cube,
            None,
            Transform::from_position(Vec3::new(0.0, 2.0, 0.0)),
        );
        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..180 {
            world.step();
        }
        assert!(world.grounded("cube"));
        assert!(!world.grounded("missing"));
    }

    #[test]
    fn rotated_shapes_start_on_top_of_the_ground() {
        use std::f32::consts::FRAC_PI_2;
        let cases = [
            // A wide cone on its side reaches down by its base radius.
            (
                NodeKind::Cone,
                Quat::from_rotation_z(FRAC_PI_2),
                Vec3::new(10.0, 1.0, 10.0),
                4.0,
            ),
            // A torus stood on edge reaches down by ring plus tube.
            (
                NodeKind::Torus,
                Quat::from_rotation_x(FRAC_PI_2),
                Vec3::splat(2.0),
                0.96,
            ),
            (
                NodeKind::Capsule,
                Quat::from_rotation_z(FRAC_PI_2),
                Vec3::splat(2.0),
                0.7,
            ),
        ];
        for (kind, rotation, scale, height) in cases {
            let mut scene = Scene::new("Test");
            scene.add_node_kind("Ground", NodeKind::Ground, None, Transform::default());
            let transform = Transform {
                position: Vec3::ZERO,
                rotation,
                scale,
            };
            let id = scene.add_node_kind("Shape", kind, None, transform);
            let world = PhysicsWorld::from_scene(&scene);
            let y = world.transform(id).expect("body").position.y;
            assert!((y - height).abs() < 0.01, "{kind:?}: {y} != {height}");
        }
    }

    #[test]
    fn a_parented_node_is_simulated() {
        let (mut scene, parent) =
            scene_with_cube(Transform::from_position(Vec3::new(0.0, 0.5, 0.0)));
        let child = scene.add_node_kind(
            "Child",
            NodeKind::Cube,
            Some(parent),
            Transform::from_position(Vec3::new(3.0, 3.0, 0.0)),
        );
        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..120 {
            world.step();
        }
        let y = world.transform(child).expect("body").position.y;
        assert!((y - 0.5).abs() < 0.05, "{y}");
    }

    /// Gate 1: what goes in is what comes out before any step, with
    /// distinct X/Y/Z so a swapped or mirrored axis cannot hide.
    #[test]
    fn round_trip_before_step_keeps_transform() {
        let original = Transform {
            position: Vec3::new(1.25, 3.5, -2.75),
            rotation: Quat::from_euler(glam::EulerRot::YXZ, 0.4, 0.3, 0.2),
            scale: Vec3::new(1.0, 2.0, 3.0),
        };
        let (scene, cube) = scene_with_cube(original);
        let world = PhysicsWorld::from_scene(&scene);
        let out = world.transform(cube).expect("cube has a body");

        assert_near(out.position, original.position);
        assert_near(out.scale, original.scale);
        assert!(
            out.rotation.dot(original.rotation).abs() > 1.0 - 1e-6,
            "{:?} != {:?}",
            out.rotation,
            original.rotation
        );
    }

    /// Gate 2: 120 steps (2 s) from y=3 lands the cube on the ground
    /// (center y ~ 0.5) and the editor scene is byte-for-byte unchanged.
    #[test]
    fn cube_falls_and_lands_without_touching_scene() {
        let (scene, cube) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 3.0, 0.0)));
        let before = scene.to_json().expect("serialize");

        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..120 {
            world.step();
        }
        let y = world.transform(cube).expect("cube has a body").position.y;
        assert!((y - 0.5).abs() < 0.02, "cube settled at y={y}");
        assert_eq!(scene.to_json().expect("serialize"), before);
    }

    #[test]
    fn advance_caps_accumulator_and_discards_excess() {
        let (scene, _) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 3.0, 0.0)));
        let mut world = PhysicsWorld::from_scene(&scene);
        // A 2 s hitch owes 120 steps but may only run the cap.
        assert_eq!(world.advance(2.0), 5);
        // Nothing carried over: a tiny next frame runs nothing.
        assert_eq!(world.advance(STEP * 0.25), 0);
    }

    #[test]
    fn advance_accumulates_fractional_time() {
        let (scene, _) = scene_with_cube(Transform::default());
        let mut world = PhysicsWorld::from_scene(&scene);
        assert_eq!(world.advance(STEP * 0.6), 0);
        assert_eq!(world.advance(STEP * 0.6), 1);
    }

    #[test]
    fn advance_ignores_bad_dt() {
        let (scene, _) = scene_with_cube(Transform::default());
        let mut world = PhysicsWorld::from_scene(&scene);
        for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(world.advance(dt), 0);
        }
    }

    #[test]
    fn sphere_has_a_body_and_unknown_id_returns_none() {
        let scene = Scene::starter();
        let sphere = scene
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Sphere)
            .map(|n| n.id)
            .expect("starter has a sphere");
        let world = PhysicsWorld::from_scene(&scene);
        assert!(world.transform(sphere).is_some());
        assert!(world.transform(NodeId(9999)).is_none());
    }

    #[test]
    fn sphere_and_cylinder_land_on_ground() {
        let mut scene = Scene::starter();
        for node in scene.nodes().to_vec() {
            if node.kind != NodeKind::Ground {
                scene.node_mut(node.id).unwrap().transform.position.y = 3.0;
            }
        }
        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..240 {
            world.step();
        }
        for node in scene.nodes() {
            if node.kind == NodeKind::Sphere || node.kind == NodeKind::Cylinder {
                let y = world.transform(node.id).unwrap().position.y;
                assert!((y - 0.5).abs() < 0.05, "{:?} y={y}", node.kind);
            }
        }
    }

    #[test]
    fn static_and_zero_gravity_do_not_fall() {
        let mut scene = Scene::starter();
        let cube = scene.nodes()[1].id;
        scene.node_mut(cube).unwrap().transform.position.y = 3.0;
        scene.node_mut(cube).unwrap().physics.body_type = BodyType::Static;
        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..120 {
            world.step();
        }
        assert!((world.transform(cube).unwrap().position.y - 3.0).abs() < 0.01);

        scene.node_mut(cube).unwrap().physics.body_type = BodyType::Dynamic;
        scene.gravity = 0.0;
        let mut world = PhysicsWorld::from_scene(&scene);
        for _ in 0..120 {
            world.step();
        }
        assert!((world.transform(cube).unwrap().position.y - 3.0).abs() < 0.01);
    }

    /// Mass field is mass, not density: a big cube and a small cube with the
    /// same Mass setting weigh the same.
    #[test]
    fn mass_setting_is_independent_of_scale() {
        let mut scene = Scene::new("Test");
        scene.add_node_kind("Ground", NodeKind::Ground, None, Transform::default());
        let small = scene.add_node_kind("Small", NodeKind::Cube, None, Transform::default());
        let mut big_t = Transform::from_position(glam::Vec3::new(5.0, 0.0, 0.0));
        big_t.scale = glam::Vec3::splat(3.0);
        let big = scene.add_node_kind("Big", NodeKind::Cube, None, big_t);
        for id in [small, big] {
            scene.node_mut(id).unwrap().physics.mass = 4.0;
        }
        let world = PhysicsWorld::from_scene(&scene);
        for id in [small, big] {
            let handle = world.tracked[&id].handle;
            let mass = world.bodies.get(handle).unwrap().mass();
            assert!((mass - 4.0).abs() < 1e-3, "mass {mass}");
        }
    }

    #[test]
    fn hidden_nodes_have_no_collider() {
        let (mut scene, cube) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 3.0, 0.0)));
        scene.node_mut(cube).unwrap().visible = false;
        let world = PhysicsWorld::from_scene(&scene);
        assert!(world.transform(cube).is_none());
    }
    #[test]
    fn script_jump_and_push_change_velocity() {
        use ainsoft_script::ScriptHost;
        let (scene, cube) = scene_with_cube(Transform::from_position(Vec3::new(0.0, 0.5, 0.0)));
        let mut world = PhysicsWorld::from_scene(&scene);
        assert!(world.jump_object("Cube", 5.0));
        assert!(world.push_object("cube", Vec3::new(3.0, 0.0, 0.0)));
        assert!(!world.jump_object("Ghost", 5.0));
        for _ in 0..12 {
            world.step();
        }
        let position = world.transform(cube).unwrap().position;
        assert!(position.y > 1.0, "cube did not jump, y={}", position.y);
        assert!(position.x > 0.3, "cube was not pushed, x={}", position.x);
    }

    #[test]
    fn tilted_cube_starting_inside_ground_is_not_launched() {
        let mut scene = Scene::starter();
        let cube = scene.nodes()[1].id;
        let node = scene.node_mut(cube).unwrap();
        node.transform.position = glam::Vec3::new(0.0, 0.5, 0.0);
        node.transform.rotation = glam::Quat::from_euler(glam::EulerRot::XYZ, 0.8, 0.5, 0.7);
        let mut world = PhysicsWorld::from_scene(&scene);
        let mut peak = f32::MIN;
        for _ in 0..240 {
            world.step();
            peak = peak.max(world.transform(cube).unwrap().position.y);
        }
        assert!(peak < 1.5, "cube launched to y={peak}");
    }
}
