//! Parent and child objects. Every node stores a world transform (the
//! renderer and physics read it directly), so parenting is applied at
//! edit time: whatever changes a parent is carried to its children.

use super::EditorState;
use ainsoft_core::{NodeId, NodeKind, Scene, Transform};

/// Deepest nesting the Explorer allows.
pub(super) const MAX_DEPTH: usize = 16;

/// Every node below `id`, parents before children. `id` is not included.
pub(super) fn descendants(scene: &Scene, id: NodeId) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = scene.children_of(Some(id)).map(|n| n.id).collect();
    let mut next = 0;
    while next < out.len() {
        let more: Vec<NodeId> = scene.children_of(Some(out[next])).map(|n| n.id).collect();
        for child in more {
            if child != id && !out.contains(&child) {
                out.push(child);
            }
        }
        next += 1;
    }
    out
}

/// How many parents `id` has.
pub(super) fn depth(scene: &Scene, id: NodeId) -> usize {
    let mut at = scene.node(id).and_then(|n| n.parent);
    let mut steps = 0;
    while let Some(parent) = at {
        steps += 1;
        if steps > scene.nodes().len() {
            break;
        }
        at = scene.node(parent).and_then(|n| n.parent);
    }
    steps
}

/// `ids` without any node whose ancestor is also listed.
pub(super) fn roots(scene: &Scene, ids: &[NodeId]) -> Vec<NodeId> {
    ids.iter()
        .copied()
        .filter(|id| {
            !ids.iter()
                .any(|other| other != id && descendants(scene, *other).contains(id))
        })
        .collect()
}

/// Copies `root` and everything below it from `from` into `to`. The copy
/// of `root` goes under `parent`. Returns `(old, new)` ids, root first.
pub(super) fn copy_subtree(
    from: &Scene,
    root: NodeId,
    to: &mut Scene,
    parent: Option<NodeId>,
) -> Vec<(NodeId, NodeId)> {
    let mut map: Vec<(NodeId, NodeId)> = Vec::new();
    for old in std::iter::once(root).chain(descendants(from, root)) {
        let Some(node) = from.node(old).cloned() else {
            continue;
        };
        let under = if old == root {
            parent
        } else {
            node.parent
                .and_then(|p| map.iter().find(|(o, _)| *o == p).map(|(_, n)| *n))
        };
        let new = to.add_node_kind(node.name.clone(), node.kind, under, node.transform);
        if let Some(copy) = to.node_mut(new) {
            copy.material = node.material;
            copy.physics = node.physics;
            copy.visible = node.visible;
            copy.script = node.script;
            copy.environment = node.environment;
        }
        map.push((old, new));
    }
    map
}

impl EditorState {
    /// Call after editing transforms, with their values from before the
    /// edit. Children that were not edited themselves follow along.
    /// Locked children, and what hangs below them, stay put.
    pub(super) fn carry_children(&mut self, before: &[(NodeId, Transform)]) {
        let edited: Vec<NodeId> = before.iter().map(|(id, _)| *id).collect();
        // Deepest first, so a child is claimed by its nearest edited parent.
        let mut order = before.to_vec();
        order.sort_by_key(|(id, _)| std::cmp::Reverse(depth(&self.scene, *id)));
        let mut done: Vec<NodeId> = Vec::new();
        for (id, old) in order {
            let Some(new) = self.scene.node(id).map(|n| n.transform) else {
                continue;
            };
            let below = descendants(&self.scene, id);
            let turn = new.rotation * old.rotation.inverse();
            let ratio = new.scale / old.scale;
            let mut frozen: Vec<NodeId> = Vec::new();
            for child in below {
                let parent = self.scene.node(child).and_then(|n| n.parent);
                if edited.contains(&child)
                    || done.contains(&child)
                    || self.is_locked(child)
                    || parent.is_some_and(|p| frozen.contains(&p))
                {
                    frozen.push(child);
                    continue;
                }
                done.push(child);
                if new == old || !ratio.is_finite() {
                    continue;
                }
                let Some(node) = self.scene.node_mut(child) else {
                    continue;
                };
                if node.kind == NodeKind::Group {
                    continue;
                }
                let t = &mut node.transform;
                let local = old.rotation.inverse() * (t.position - old.position);
                t.position =
                    ainsoft_core::clamp_position(new.position + new.rotation * (local * ratio));
                t.rotation = (turn * t.rotation).normalize();
                if new.scale != old.scale {
                    let wanted = (t.scale * ratio).clamp(
                        ainsoft_core::glam::Vec3::splat(0.1),
                        ainsoft_core::glam::Vec3::splat(10.0),
                    );
                    t.scale = super::inspector::locked_scale(
                        node.kind,
                        t.scale.to_array(),
                        wanted.to_array(),
                    )
                    .into();
                }
            }
        }
    }

    /// Current transforms of `ids`, to hand to `carry_children` later.
    pub(super) fn transforms_of(&self, ids: &[NodeId]) -> Vec<(NodeId, Transform)> {
        ids.iter()
            .filter_map(|id| self.scene.node(*id).map(|n| (*id, n.transform)))
            .collect()
    }

    /// Inspector multi-edit: copies what changed on `before` (the primary
    /// node as it was) to the other unlocked targets. Position moves them
    /// by the same amount; every other field gets the same value.
    pub(super) fn apply_edit_to_targets(&mut self, before: &ainsoft_core::Node) {
        let Some(after) = self.scene.node(before.id).cloned() else {
            return;
        };
        if after == *before {
            return;
        }
        let others: Vec<NodeId> = self
            .targets()
            .into_iter()
            .filter(|id| *id != before.id && !self.is_locked(*id))
            .collect();
        let mut old = self.transforms_of(&others);
        old.push((before.id, before.transform));
        let moved = after.transform.position - before.transform.position;
        for id in others {
            let Some(node) = self.scene.node_mut(id) else {
                continue;
            };
            let kind = node.kind;
            let t = &mut node.transform;
            t.position = ainsoft_core::clamp_position(t.position + moved);
            if after.transform.rotation != before.transform.rotation {
                t.rotation = after.transform.rotation;
            }
            for axis in 0..3 {
                if after.transform.scale[axis] != before.transform.scale[axis] {
                    let mut wanted = t.scale;
                    wanted[axis] = after.transform.scale[axis];
                    t.scale =
                        super::inspector::locked_scale(kind, t.scale.to_array(), wanted.to_array())
                            .into();
                }
            }
            let (new, was) = (&after.material, &before.material);
            if new.name != was.name && new.name != "Custom" {
                // A preset was picked: take all of it.
                node.material = new.clone();
            } else if new != was {
                let m = &mut node.material;
                if new.base_color != was.base_color {
                    m.base_color = new.base_color;
                }
                if new.roughness != was.roughness {
                    m.roughness = new.roughness;
                }
                if new.metallic != was.metallic {
                    m.metallic = new.metallic;
                }
                if new.emission != was.emission {
                    m.emission = new.emission;
                }
                m.name.clone_from(&new.name);
            }
            let (new, was) = (after.physics, before.physics);
            let p = &mut node.physics;
            if new.body_type != was.body_type {
                p.body_type = new.body_type;
            }
            if new.mass != was.mass {
                p.mass = new.mass;
            }
            if new.restitution != was.restitution {
                p.restitution = new.restitution;
            }
            if new.friction != was.friction {
                p.friction = new.friction;
            }
        }
        self.carry_children(&old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ainsoft_core::glam::Vec3;

    fn id(st: &EditorState, name: &str) -> NodeId {
        st.scene
            .nodes()
            .iter()
            .find(|n| n.name == name)
            .expect(name)
            .id
    }

    fn pos(st: &EditorState, id: NodeId) -> Vec3 {
        st.scene.node(id).expect("node").transform.position
    }

    #[test]
    fn moving_a_parent_carries_the_child() {
        let mut st = EditorState::default();
        let (cube, sphere) = (id(&st, "Cube"), id(&st, "Sphere"));
        st.move_node(sphere, Some(cube), false);
        let before = pos(&st, sphere);
        let mut t = st.scene.node(cube).expect("cube").transform;
        t.position.y += 2.0;
        st.selected = Some(cube);
        st.transform_primary(t);
        assert_eq!(pos(&st, sphere), before + Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn a_parent_cannot_go_inside_its_own_child() {
        let mut st = EditorState::default();
        let (cube, sphere) = (id(&st, "Cube"), id(&st, "Sphere"));
        st.move_node(sphere, Some(cube), false);
        st.move_node(cube, Some(sphere), false);
        assert_eq!(st.scene.node(cube).expect("cube").parent, None);
    }

    #[test]
    fn duplicate_copies_children_and_scripts() {
        let mut st = EditorState::default();
        let (cube, sphere) = (id(&st, "Cube"), id(&st, "Sphere"));
        st.move_node(sphere, Some(cube), false);
        st.scene.node_mut(cube).expect("cube").script = "on start:\n    say hi\n".into();
        st.selected = Some(cube);
        let count = st.scene.nodes().len();
        st.duplicate_selected();
        assert_eq!(st.scene.nodes().len(), count + 2);
        let copy = st.selected.expect("copy");
        assert!(st.scene.node(copy).expect("copy").script.contains("say hi"));
        assert_eq!(st.scene.children_of(Some(copy)).count(), 1);
    }

    #[test]
    fn multi_edit_sets_the_same_material_value() {
        let mut st = EditorState::default();
        let (cube, sphere) = (id(&st, "Cube"), id(&st, "Sphere"));
        st.selected = Some(cube);
        st.set_multi(true);
        st.pick(Some(sphere));
        st.selected = Some(cube);
        let before = st.scene.node(cube).expect("cube").clone();
        st.scene.node_mut(cube).expect("cube").material.roughness = 0.2;
        st.apply_edit_to_targets(&before);
        assert_eq!(st.scene.node(sphere).expect("s").material.roughness, 0.2);
    }
}
