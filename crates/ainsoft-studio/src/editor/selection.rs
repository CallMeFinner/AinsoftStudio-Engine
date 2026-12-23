//! Multi-select and node locking. `selected` is the primary node (gizmo
//! and Inspector); `multi_selected` is the whole group while Multi is on.

use super::EditorState;
use ainsoft_core::{glam, NodeId, NodeKind, Transform};

impl EditorState {
    /// Every node the toolbar actions apply to.
    pub(crate) fn targets(&self) -> Vec<NodeId> {
        if self.multi_mode {
            self.multi_selected.clone()
        } else {
            self.selected.into_iter().collect()
        }
    }

    pub(crate) fn is_selected(&self, id: NodeId) -> bool {
        if self.multi_mode {
            self.multi_selected.contains(&id)
        } else {
            self.selected == Some(id)
        }
    }

    pub(crate) fn is_locked(&self, id: NodeId) -> bool {
        self.locked_nodes.contains(&id)
    }

    pub(crate) fn primary_locked(&self) -> bool {
        self.selected.is_some_and(|id| self.is_locked(id))
    }

    pub(crate) fn all_targets_locked(&self) -> bool {
        let targets = self.targets();
        !targets.is_empty() && targets.iter().all(|id| self.is_locked(*id))
    }

    pub(crate) fn any_target_unlocked(&self) -> bool {
        self.targets().iter().any(|id| !self.is_locked(*id))
    }

    /// The gizmo goes to the newest unlocked member of the group.
    fn choose_primary(&mut self) {
        if self.multi_mode {
            self.selected = self
                .multi_selected
                .iter()
                .rev()
                .find(|id| !self.locked_nodes.contains(id))
                .or(self.multi_selected.last())
                .copied();
        }
    }

    /// A tap on a node (or on empty space) in the viewport or Explorer.
    /// With Multi on it adds or removes the node; empty space keeps the
    /// group, so a missed tap cannot throw it away.
    pub(crate) fn pick(&mut self, id: Option<NodeId>) {
        if self.group_pick {
            self.set_multi(false);
        }
        if !self.multi_mode {
            self.selected = id;
            return;
        }
        let Some(id) = id else {
            return;
        };
        if self.multi_selected.contains(&id) {
            self.multi_selected.retain(|x| *x != id);
        } else {
            self.multi_selected.push(id);
        }
        self.choose_primary();
    }

    /// Replaces the whole selection with `ids`.
    pub(crate) fn select_all_of(&mut self, ids: Vec<NodeId>) {
        self.selected = ids.last().copied();
        if self.multi_mode {
            self.multi_selected = ids;
            self.choose_primary();
        }
    }

    pub(crate) fn set_multi(&mut self, on: bool) {
        self.group_pick = false;
        self.multi_mode = on;
        self.multi_selected = if on {
            self.selected.into_iter().collect()
        } else {
            Vec::new()
        };
    }

    /// Unlocks the targets if all are locked, otherwise locks them all.
    pub(crate) fn toggle_lock_targets(&mut self) {
        let unlock = self.all_targets_locked();
        for id in self.targets() {
            self.locked_nodes.retain(|x| *x != id);
            if !unlock {
                self.locked_nodes.push(id);
            }
        }
        self.choose_primary();
    }

    pub(crate) fn unlock(&mut self, id: NodeId) {
        self.locked_nodes.retain(|x| *x != id);
        self.choose_primary();
    }

    /// Forgets nodes that no longer exist (after Delete, Undo, Redo).
    pub(crate) fn prune_selection(&mut self) {
        let scene = &self.scene;
        self.multi_selected.retain(|id| scene.node(*id).is_some());
        self.locked_nodes.retain(|id| scene.node(*id).is_some());
        if self.selected.is_some_and(|id| scene.node(id).is_none()) {
            self.selected = None;
        }
        self.choose_primary();
    }

    /// For a newly loaded world: node ids repeat between worlds.
    pub(crate) fn reset_selection(&mut self) {
        self.locked_nodes.clear();
        self.closed_groups.clear();
        // Prefer a real object: the ground is usually first in the scene.
        let nodes = self.scene.nodes();
        self.selected = nodes
            .iter()
            .find(|n| n.visible && !matches!(n.kind, NodeKind::Ground | NodeKind::Group))
            .or(nodes.first())
            .map(|n| n.id);
        self.multi_selected = if self.multi_mode {
            self.selected.into_iter().collect()
        } else {
            Vec::new()
        };
    }

    /// Stores a gizmo drag of the primary node and applies the same
    /// change to the rest of the group. Locked nodes never move.
    pub(crate) fn transform_primary(&mut self, new: Transform) {
        let Some(primary) = self.selected.filter(|id| !self.is_locked(*id)) else {
            return;
        };
        let Some(old) = self.scene.node(primary).map(|n| n.transform) else {
            return;
        };
        let moved = new.position - old.position;
        let turned = (new.rotation != old.rotation).then(|| new.rotation * old.rotation.inverse());
        let grown = new.scale / old.scale;
        let mut before = self.transforms_of(&self.targets());
        if !before.iter().any(|(id, _)| *id == primary) {
            before.push((primary, old));
        }
        // A selected child of a selected parent follows the parent, so it
        // is not also moved on its own.
        let roots = super::hierarchy::roots(&self.scene, &self.targets());
        before.retain(|(id, _)| *id == primary || roots.contains(id));
        for id in roots {
            if id == primary || self.is_locked(id) {
                continue;
            }
            let Some(node) = self.scene.node_mut(id) else {
                continue;
            };
            let t = &mut node.transform;
            t.position = ainsoft_core::clamp_position(t.position + moved);
            if let Some(turn) = turned {
                t.rotation = (turn * t.rotation).normalize();
            }
            if grown != glam::Vec3::ONE && grown.is_finite() {
                let wanted =
                    (t.scale * grown).clamp(glam::Vec3::splat(0.1), glam::Vec3::splat(10.0));
                t.scale = super::inspector::locked_scale(
                    node.kind,
                    t.scale.to_array(),
                    wanted.to_array(),
                )
                .into();
            }
        }
        if let Some(node) = self.scene.node_mut(primary) {
            node.transform = new;
        }
        self.carry_children(&before);
    }

    /// Asks the camera to frame the selection.
    pub(crate) fn focus_selection(&mut self) {
        let mut low = glam::Vec3::splat(f32::MAX);
        let mut high = glam::Vec3::splat(f32::MIN);
        for node in self
            .targets()
            .into_iter()
            .filter_map(|id| self.scene.node(id))
        {
            if node.kind == NodeKind::Group {
                continue;
            }
            let (a, b) = super::snap::bounds(node.kind, self.display_transform(node));
            low = low.min(a);
            high = high.max(b);
        }
        if low.x <= high.x {
            self.focus_request = Some(((low + high) * 0.5, (high - low).length() * 0.5));
        }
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

    fn group() -> (EditorState, NodeId, NodeId) {
        let mut st = EditorState::default();
        let (cube, sphere) = (id(&st, "Cube"), id(&st, "Sphere"));
        st.selected = Some(cube);
        st.set_multi(true);
        st.pick(Some(sphere));
        (st, cube, sphere)
    }

    fn pos(st: &EditorState, id: NodeId) -> Vec3 {
        st.scene.node(id).expect("node").transform.position
    }

    #[test]
    fn multi_taps_add_and_remove() {
        let (mut st, cube, sphere) = group();
        assert_eq!(st.targets(), vec![cube, sphere]);
        st.pick(None);
        assert_eq!(st.targets().len(), 2);
        st.pick(Some(sphere));
        assert_eq!(st.targets(), vec![cube]);
        assert_eq!(st.selected, Some(cube));
    }

    #[test]
    fn locked_nodes_survive_delete_and_drag() {
        let (mut st, cube, sphere) = group();
        st.locked_nodes.push(sphere);
        st.pick(Some(sphere));
        st.pick(Some(sphere));
        assert_eq!(st.selected, Some(cube), "gizmo skips the locked node");
        let before = pos(&st, sphere);
        let mut t = st.scene.node(cube).expect("cube").transform;
        t.position.y += 1.0;
        st.transform_primary(t);
        assert_eq!(pos(&st, sphere), before);
        st.delete_selected();
        assert!(st.scene.node(cube).is_none());
        assert!(st.scene.node(sphere).is_some());
        st.delete_node(sphere);
        assert!(st.scene.node(sphere).is_some());
    }

    #[test]
    fn group_drag_duplicate_and_single_undo_delete() {
        let (mut st, cube, sphere) = group();
        let before = pos(&st, cube);
        let mut t = st.scene.node(sphere).expect("sphere").transform;
        t.position.y += 2.0;
        st.transform_primary(t);
        assert_eq!(pos(&st, cube), before + Vec3::new(0.0, 2.0, 0.0));
        let count = st.scene.nodes().len();
        st.duplicate_selected();
        assert_eq!(st.scene.nodes().len(), count + 2);
        assert_eq!(st.targets().len(), 2);
        st.delete_selected();
        assert_eq!(st.scene.nodes().len(), count);
        st.undo();
        assert_eq!(st.scene.nodes().len(), count + 2);
    }

    #[test]
    fn a_loaded_world_selects_an_object_not_the_ground() {
        let mut state = EditorState::default();
        state.reset_selection();
        let kind = state
            .selected
            .and_then(|id| state.scene.node(id))
            .map(|n| n.kind);
        assert_eq!(kind, Some(ainsoft_core::NodeKind::Cube));
    }
}
