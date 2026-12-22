//! Shared gizmo for several objects, and moving nodes in the tree.

use super::{EditorState, Tool};
use ainsoft_core::{glam, NodeId, NodeKind};
use glam::{Quat, Vec3};

impl EditorState {
    fn movable(&self) -> Vec<NodeId> {
        self.targets()
            .into_iter()
            .filter(|id| !self.is_locked(*id) && self.scene.node(*id).is_some())
            .collect()
    }

    /// Middle of the selection. `None` for a single object.
    pub(crate) fn group_pivot(&self) -> Option<Vec3> {
        let ids = self.movable();
        if ids.len() < 2 {
            return None;
        }
        let sum: Vec3 = ids
            .iter()
            .filter_map(|id| self.scene.node(*id))
            .map(|n| n.transform.position)
            .sum();
        Some(sum / ids.len() as f32)
    }

    /// Applies one gizmo drag to the whole selection, around its middle.
    pub(crate) fn transform_group(&mut self, axis: usize, amount: f32) {
        let Some(pivot) = self.group_pivot() else {
            return;
        };
        if !self.is_editing() || axis > 2 || !amount.is_finite() {
            return;
        }
        let ids = self.movable();
        let turn = Quat::from_axis_angle(Vec3::AXES[axis], amount.clamp(-0.3, 0.3));
        // Scaling is uniform, limited so every member stays in range.
        let mut low = 0.0_f32;
        let mut high = f32::MAX;
        for node in ids.iter().filter_map(|id| self.scene.node(*id)) {
            low = low.max(0.1 / node.transform.scale.min_element());
            high = high.min(10.0 / node.transform.scale.max_element());
        }
        let factor = amount.clamp(-0.5, 0.5).exp().max(low).min(high);
        let tool = self.tool;
        let before = self.transforms_of(&ids);
        for id in ids {
            let Some(node) = self.scene.node_mut(id) else {
                continue;
            };
            let t = &mut node.transform;
            match tool {
                Tool::Rotate => {
                    t.position = pivot + turn * (t.position - pivot);
                    t.rotation = (turn * t.rotation).normalize();
                }
                Tool::Scale => {
                    t.position = pivot + (t.position - pivot) * factor;
                    t.scale *= factor;
                }
                _ => t.position[axis] += amount,
            }
            t.position = ainsoft_core::clamp_position(t.position);
        }
        self.carry_children(&before);
    }

    /// The group whose members are exactly the selection.
    pub(crate) fn picked_group(&self) -> Option<NodeId> {
        let count = self.targets().len();
        self.scene
            .nodes()
            .iter()
            .filter(|n| n.kind == NodeKind::Group)
            .find(|n| self.group_selected_fully(n.id) && self.members(n.id).len() == count)
            .map(|n| n.id)
    }

    /// Drag and drop in the Explorer. Objects go in folders or under
    /// other objects; folders only go in folders.
    pub(crate) fn move_node(&mut self, id: NodeId, parent: Option<NodeId>, environment: bool) {
        let Some(node) = self.scene.node(id) else {
            return;
        };
        let folder = node.kind == NodeKind::Group;
        let same = node.parent == parent && node.environment == environment;
        if !self.is_editing() || node.kind == NodeKind::Ground || same {
            return;
        }
        if let Some(parent) = parent {
            let below = super::hierarchy::descendants(&self.scene, id);
            let Some(target) = self.scene.node(parent) else {
                return;
            };
            let height = below
                .iter()
                .map(|d| super::hierarchy::depth(&self.scene, *d))
                .max()
                .map_or(0, |d| d - super::hierarchy::depth(&self.scene, id));
            if parent == id
                || below.contains(&parent)
                || target.kind == NodeKind::Ground
                || (folder && target.kind != NodeKind::Group)
                || super::hierarchy::depth(&self.scene, parent) + 1 + height
                    > super::hierarchy::MAX_DEPTH
            {
                return;
            }
        }
        self.begin_action();
        if let Some(node) = self.scene.node_mut(id) {
            node.parent = parent;
            node.environment = environment;
        }
        self.remove_empty_groups();
        self.prune_selection();
        self.end_action();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_a_selection_keeps_its_middle() {
        let mut st = EditorState::default();
        st.set_multi(true);
        let ids: Vec<_> = st
            .scene
            .nodes()
            .iter()
            .filter(|n| n.kind != NodeKind::Ground)
            .map(|n| n.id)
            .collect();
        st.select_all_of(ids);
        let before = st.group_pivot().expect("several");
        st.tool = Tool::Rotate;
        st.transform_group(1, 0.2);
        assert!(st.group_pivot().expect("several").distance(before) < 1e-4);
    }
}
