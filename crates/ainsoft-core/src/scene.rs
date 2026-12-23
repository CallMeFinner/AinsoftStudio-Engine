use std::collections::{HashMap, HashSet};

use glam::Mat4;
use serde::{Deserialize, Serialize};

use crate::{Material, Transform};

/// Bump when the JSON layout changes; loaders reject newer versions
/// instead of silently misreading them.
pub const SCENE_FORMAT_VERSION: u32 = 3;

/// Farthest a node may be from the origin on any axis, in meters. Beyond
/// this `f32` is too coarse for physics, and an infinite value would be
/// written as `null`, which makes the file unloadable.
pub const MAX_COORDINATE: f32 = 100_000.0;

/// `position` kept finite and within `MAX_COORDINATE`.
pub fn clamp_position(position: glam::Vec3) -> glam::Vec3 {
    if position.is_finite() {
        position.clamp(
            glam::Vec3::splat(-MAX_COORDINATE),
            glam::Vec3::splat(MAX_COORDINATE),
        )
    } else {
        glam::Vec3::ZERO
    }
}

/// Stable node handle. Ids are never reused inside one scene, so a
/// stale selection in the editor cannot point at a different node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

/// What a node is. Stored separately from the name so renaming a
/// node never changes its shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Ground,
    #[default]
    Cube,
    Sphere,
    Cylinder,
    Plane,
    Cone,
    Capsule,
    Torus,
    /// A folder in the hierarchy. Never drawn or simulated; its members
    /// keep their own world transforms.
    Group,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyType {
    Static,
    #[default]
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysicsSettings {
    #[serde(default)]
    pub body_type: BodyType,
    #[serde(default = "default_mass")]
    pub mass: f32,
    #[serde(default)]
    pub restitution: f32,
    #[serde(default = "default_friction")]
    pub friction: f32,
}

fn default_mass() -> f32 {
    1.0
}

fn default_friction() -> f32 {
    0.5
}

impl Default for PhysicsSettings {
    fn default() -> Self {
        Self {
            body_type: BodyType::Dynamic,
            mass: 1.0,
            restitution: 0.0,
            friction: 0.5,
        }
    }
}

impl PhysicsSettings {
    pub fn sanitized(mut self) -> Self {
        if !self.mass.is_finite() {
            self.mass = 1.0;
        }
        self.mass = self.mass.clamp(0.01, 1000.0);
        self.restitution = if self.restitution.is_finite() {
            self.restitution.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.friction = if self.friction.is_finite() {
            self.friction.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self
    }
}

fn default_script() -> String {
    "on start:\n    say hello\n".to_string()
}

fn default_gravity() -> f32 {
    -9.81
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    #[serde(default)]
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub transform: Transform,
    pub material: Material,
    #[serde(default)]
    pub physics: PhysicsSettings,
    pub visible: bool,
    #[serde(default)]
    pub script: String,
    /// Listed under Environment in the Explorer (top-level nodes only).
    #[serde(default)]
    pub environment: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format_version: u32,
    pub name: String,
    #[serde(default = "default_gravity")]
    pub gravity: f32,
    #[serde(default = "default_script")]
    pub script: String,
    #[serde(default)]
    pub ui_elements: Vec<(String, String, f32, f32, f32, f32, bool)>,
    /// Joystick touch zone [x, y, width, height] on the 1604x720 screen.
    #[serde(default)]
    pub joystick_zone: Option<[f32; 4]>,
    #[serde(default)]
    pub saved_data: std::collections::HashMap<String, String>,
    nodes: Vec<Node>,
    next_id: u64,
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: SCENE_FORMAT_VERSION,
            name: name.into(),
            gravity: -9.81,
            script: default_script(),
            ui_elements: vec![("Score".into(), "Score: 0".into(), 3.0, 5.0, 1.0, 1.0, true)],
            joystick_zone: None,
            saved_data: Default::default(),
            nodes: Vec::new(),
            next_id: 1,
        }
    }

    /// Starter scene shown on first launch: ground, cube, sphere.
    pub fn starter() -> Self {
        let mut scene = Self::new("Untitled");
        scene.add_node_kind("Ground", NodeKind::Ground, None, Transform::default());
        scene.add_node_kind(
            "Cube",
            NodeKind::Cube,
            None,
            Transform::from_position(glam::Vec3::new(0.0, 0.5, 0.0)),
        );
        scene.add_node_kind(
            "Sphere",
            NodeKind::Sphere,
            None,
            Transform::from_position(glam::Vec3::new(1.7, 0.5, 0.0)),
        );
        scene.add_node_kind(
            "Cylinder",
            NodeKind::Cylinder,
            None,
            Transform::from_position(glam::Vec3::new(-1.7, 0.5, 0.0)),
        );
        scene
    }

    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        parent: Option<NodeId>,
        transform: Transform,
    ) -> NodeId {
        self.add_node_kind(name, NodeKind::Cube, parent, transform)
    }

    pub fn add_node_kind(
        &mut self,
        name: impl Into<String>,
        kind: NodeKind,
        parent: Option<NodeId>,
        transform: Transform,
    ) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(Node {
            id,
            name: name.into(),
            kind,
            parent,
            transform,
            material: Material::default(),
            physics: PhysicsSettings {
                body_type: if kind == NodeKind::Ground {
                    BodyType::Static
                } else {
                    BodyType::Dynamic
                },
                ..PhysicsSettings::default()
            },
            visible: true,
            script: String::new(),
            environment: false,
        });
        id
    }

    /// Removes a node and its whole subtree.
    pub fn remove_node(&mut self, id: NodeId) -> bool {
        if self.node(id).is_none() {
            return false;
        }
        let mut doomed = HashSet::from([id]);
        let mut pending = vec![id];
        while let Some(parent) = pending.pop() {
            for node in &self.nodes {
                if node.parent == Some(parent) && doomed.insert(node.id) {
                    pending.push(node.id);
                }
            }
        }
        self.nodes.retain(|node| !doomed.contains(&node.id));
        true
    }

    /// Moves a node just before or after `anchor` in listing order.
    /// Parents are not changed. False if either node is missing.
    pub fn place(&mut self, id: NodeId, anchor: NodeId, after: bool) -> bool {
        if id == anchor || self.node(anchor).is_none() {
            return false;
        }
        let Some(from) = self.nodes.iter().position(|n| n.id == id) else {
            return false;
        };
        let node = self.nodes.remove(from);
        let to = self.nodes.iter().position(|n| n.id == anchor).unwrap_or(0);
        self.nodes.insert(to + usize::from(after), node);
        true
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn children_of(&self, parent: Option<NodeId>) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(move |node| node.parent == parent)
    }

    /// World matrix by walking the parent chain. A missing parent is
    /// treated as root so a damaged scene still renders something.
    /// The walk is a loop capped at the node count, so a parent cycle
    /// cannot overflow the stack or hang the frame.
    pub fn world_matrix(&self, id: NodeId) -> Option<Mat4> {
        let mut node = self.node(id)?;
        let mut world = node.transform.to_matrix();
        for _ in 0..self.nodes.len() {
            let Some(parent) = node.parent.and_then(|parent| self.node(parent)) else {
                break;
            };
            world = parent.transform.to_matrix() * world;
            node = parent;
        }
        Some(world)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, SceneError> {
        let mut scene: Scene = serde_json::from_str(text)?;
        if scene.format_version > SCENE_FORMAT_VERSION {
            return Err(SceneError::UnsupportedVersion(scene.format_version));
        }
        if scene.format_version < 2 {
            // Version 1 had no kind field; shape came from the name.
            for node in &mut scene.nodes {
                node.kind = if node.name == "Ground" {
                    NodeKind::Ground
                } else if node.name.starts_with("Sphere") {
                    NodeKind::Sphere
                } else if node.name.starts_with("Cylinder") {
                    NodeKind::Cylinder
                } else {
                    NodeKind::Cube
                };
            }
        }
        scene.format_version = SCENE_FORMAT_VERSION;
        scene.validate()?;
        Ok(scene)
    }

    /// Checks the invariants the rest of the engine relies on. Run on
    /// load, because JSON can be damaged or edited by hand.
    fn validate(&mut self) -> Result<(), SceneError> {
        let mut seen = HashSet::new();
        for node in &self.nodes {
            if !seen.insert(node.id) {
                return Err(SceneError::Invalid(format!(
                    "duplicate node id {}",
                    node.id.0
                )));
            }
        }
        // Ids are never reused, so the counter must be past every id in
        // use. A stale `next_id` would hand out an id that already exists.
        if let Some(highest) = self.nodes.iter().map(|node| node.id.0).max() {
            self.next_id = self.next_id.max(highest.saturating_add(1));
        }
        // A dangling parent id would hide the node from the
        // hierarchy; repair it to a root instead of dropping it.
        let ids: HashSet<NodeId> = self.nodes.iter().map(|node| node.id).collect();
        for node in &mut self.nodes {
            if node.parent.is_some_and(|parent| !ids.contains(&parent)) {
                node.parent = None;
            }
        }
        // Material values come straight from the file. Out-of-range
        // roughness/metallic/color would reach the renderer unchecked,
        // so clamp them here, the same way editor input is clamped.
        for node in &mut self.nodes {
            node.material = std::mem::take(&mut node.material).sanitized();
            // A saved scale of 129 made the cylinder fill the viewport
            // and broke picking; clamp transforms on load too.
            node.transform.scale = node
                .transform
                .scale
                .clamp(glam::Vec3::splat(0.1), glam::Vec3::splat(10.0));
            node.transform.position = clamp_position(node.transform.position);
            node.physics = node.physics.sanitized();
            match node.kind {
                NodeKind::Sphere => {
                    let s = node.transform.scale.x;
                    node.transform.scale = glam::Vec3::splat(s);
                }
                NodeKind::Cylinder => {
                    node.transform.scale.z = node.transform.scale.x;
                }
                _ => {}
            }
        }
        if !self.gravity.is_finite() {
            self.gravity = -9.81;
        }
        self.gravity = self.gravity.clamp(-100.0, 100.0);
        // A parent cycle leaves nodes unreachable from the root list.
        // Following parents from any node must end within `len` steps.
        let parents: HashMap<NodeId, Option<NodeId>> = self
            .nodes
            .iter()
            .map(|node| (node.id, node.parent))
            .collect();
        for start in &self.nodes {
            let mut current = start.parent;
            let mut steps = 0;
            while let Some(parent_id) = current {
                steps += 1;
                if steps > self.nodes.len() {
                    return Err(SceneError::Invalid(format!(
                        "parent cycle at node {}",
                        start.id.0
                    )));
                }
                current = parents.get(&parent_id).copied().flatten();
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum SceneError {
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    /// Parsed fine but breaks a scene invariant (duplicate ids, cycles).
    Invalid(String),
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(f, "scene JSON error: {error}"),
            Self::UnsupportedVersion(version) => write!(
                f,
                "scene format v{version} is newer than supported v{SCENE_FORMAT_VERSION}"
            ),
            Self::Invalid(reason) => write!(f, "invalid scene: {reason}"),
        }
    }
}

impl std::error::Error for SceneError {}

impl From<serde_json::Error> for SceneError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn starter_scene_has_four_root_nodes() {
        let scene = Scene::starter();
        assert_eq!(scene.children_of(None).count(), 4);
    }

    #[test]
    fn ui_elements_survive_save_load() {
        let mut scene = Scene::starter();
        scene.ui_elements.push((
            "Jump Button".into(),
            "Jump".into(),
            85.0,
            82.0,
            1.0,
            1.0,
            true,
        ));
        let loaded = Scene::from_json(&scene.to_json().unwrap()).unwrap();
        assert_eq!(loaded.ui_elements, scene.ui_elements);
    }

    #[test]
    fn renaming_never_changes_kind() {
        let mut scene = Scene::starter();
        for node in scene.nodes.clone() {
            scene.node_mut(node.id).unwrap().name = "Ground".into();
        }
        let kinds: Vec<NodeKind> = scene.nodes().iter().map(|n| n.kind).collect();
        assert_eq!(
            kinds,
            [
                NodeKind::Ground,
                NodeKind::Cube,
                NodeKind::Sphere,
                NodeKind::Cylinder
            ]
        );
        let loaded = Scene::from_json(&scene.to_json().unwrap()).unwrap();
        assert_eq!(loaded.nodes()[2].kind, NodeKind::Sphere);
    }

    #[test]
    fn remove_node_removes_subtree() {
        let mut scene = Scene::new("Test");
        let parent = scene.add_node("Parent", None, Transform::default());
        let child = scene.add_node("Child", Some(parent), Transform::default());
        scene.add_node("Grandchild", Some(child), Transform::default());
        scene.add_node("Sibling", None, Transform::default());

        assert!(scene.remove_node(parent));
        assert_eq!(scene.nodes().len(), 1);
        assert_eq!(scene.nodes()[0].name, "Sibling");
        assert!(!scene.remove_node(parent));
    }

    #[test]
    fn ids_are_never_reused() {
        let mut scene = Scene::new("Test");
        let first = scene.add_node("A", None, Transform::default());
        scene.remove_node(first);
        let second = scene.add_node("B", None, Transform::default());
        assert_ne!(first, second);
    }

    #[test]
    fn world_matrix_combines_parents() {
        let mut scene = Scene::new("Test");
        let parent = scene.add_node(
            "Parent",
            None,
            Transform::from_position(Vec3::new(1.0, 0.0, 0.0)),
        );
        let child = scene.add_node(
            "Child",
            Some(parent),
            Transform::from_position(Vec3::new(0.0, 3.0, 0.0)),
        );
        let world = scene.world_matrix(child).expect("child exists");
        assert_eq!(world.transform_point3(Vec3::ZERO), Vec3::new(1.0, 3.0, 0.0));
    }

    /// Round-trips the starter scene through JSON with `edit` applied,
    /// to simulate a damaged or hand-edited scene file.
    fn damaged_json(edit: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut value: serde_json::Value =
            serde_json::from_str(&Scene::starter().to_json().expect("serialize"))
                .expect("valid json");
        edit(&mut value);
        value.to_string()
    }

    #[test]
    fn duplicate_ids_are_rejected_on_load() {
        let json = damaged_json(|v| {
            let first = v["nodes"][0]["id"].clone();
            v["nodes"][1]["id"] = first;
        });
        assert!(matches!(
            Scene::from_json(&json),
            Err(SceneError::Invalid(_))
        ));
    }

    #[test]
    fn stale_next_id_cannot_cause_id_reuse() {
        let json = damaged_json(|v| v["next_id"] = serde_json::json!(1));
        let mut scene = Scene::from_json(&json).expect("loads");
        let fresh = scene.add_node("New", None, Transform::default());
        assert_eq!(scene.nodes().iter().filter(|n| n.id == fresh).count(), 1);
    }

    #[test]
    fn parent_cycles_are_rejected_on_load() {
        let json = damaged_json(|v| {
            let (a, b) = (v["nodes"][0]["id"].clone(), v["nodes"][1]["id"].clone());
            v["nodes"][0]["parent"] = b;
            v["nodes"][1]["parent"] = a;
        });
        assert!(matches!(
            Scene::from_json(&json),
            Err(SceneError::Invalid(_))
        ));
    }

    #[test]
    fn out_of_range_material_values_are_clamped_on_load() {
        let json = damaged_json(|v| {
            v["nodes"][0]["material"]["roughness"] = serde_json::json!(5.0);
            v["nodes"][0]["material"]["metallic"] = serde_json::json!(-2.0);
            v["nodes"][0]["material"]["base_color"] = serde_json::json!([3.0, 0.5, -1.0, 1.0]);
        });
        let scene = Scene::from_json(&json).expect("loads");
        let material = &scene.nodes()[0].material;
        assert_eq!(material.roughness, 1.0);
        assert_eq!(material.metallic, 0.0);
        assert_eq!(material.base_color, [1.0, 0.5, 0.0, 1.0]);
    }

    #[test]
    fn world_matrix_terminates_on_parent_cycle() {
        let mut scene = Scene::new("Test");
        let a = scene.add_node("A", None, Transform::default());
        let b = scene.add_node("B", Some(a), Transform::default());
        scene.node_mut(a).expect("a exists").parent = Some(b);
        assert!(scene.world_matrix(a).is_some());
    }

    #[test]
    fn json_round_trip_preserves_scene() {
        let scene = Scene::starter();
        let restored = Scene::from_json(&scene.to_json().expect("serialize")).expect("parse");
        assert_eq!(scene, restored);
    }

    #[test]
    fn newer_format_version_is_rejected() {
        let mut scene = Scene::new("Test");
        scene.format_version = SCENE_FORMAT_VERSION + 1;
        let json = scene.to_json().expect("serialize");
        assert!(matches!(
            Scene::from_json(&json),
            Err(SceneError::UnsupportedVersion(_))
        ));
    }
}
