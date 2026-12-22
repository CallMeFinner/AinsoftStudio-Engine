//! Shared gizmo for several objects, and moving nodes in the tree.

use super::{EditorState, Tool};
use ainsoft_core::{glam, NodeId, NodeKind, Scene};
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

    /// What a drag of `dragged` carries: the whole multi-selection when
    /// the dragged row is part of it, else only that node.
    pub(crate) fn drag_set(&self, dragged: NodeId) -> Vec<NodeId> {
        let targets = self.targets();
        if !self.multi_mode || !targets.contains(&dragged) {
            return vec![dragged];
        }
        self.scene
            .nodes()
            .iter()
            .map(|n| n.id)
            .filter(|id| targets.contains(id))
            .collect()
    }

    /// The carried nodes that move by themselves: children of another
    /// carried node stay under it.
    fn drag_roots(&self, dragged: NodeId) -> Vec<NodeId> {
        let ids = self.drag_set(dragged);
        ids.iter()
            .copied()
            .filter(|id| {
                !ids.iter()
                    .any(|up| super::hierarchy::descendants(&self.scene, *up).contains(id))
            })
            .collect()
    }

    /// True if anything in the drag may go under `parent`.
    pub(crate) fn accepts(&self, dragged: NodeId, parent: Option<NodeId>) -> bool {
        self.drag_roots(dragged)
            .into_iter()
            .any(|id| fits(&self.scene, id, parent))
    }

    /// Drag and drop in the Explorer: into `parent`, or a top-level section.
    pub(crate) fn move_node(&mut self, id: NodeId, parent: Option<NodeId>, environment: bool) {
        self.relocate(id, parent, environment, None);
    }

    /// Drop on a line: just before or after `anchor`, beside it.
    pub(crate) fn place_node(&mut self, id: NodeId, anchor: NodeId, after: bool) {
        let Some(node) = self.scene.node(anchor) else {
            return;
        };
        let environment = node.environment || node.kind == NodeKind::Ground;
        self.relocate(id, node.parent, environment, Some((anchor, after)));
    }

    /// One undo step for everything the drag carries.
    fn relocate(
        &mut self,
        dragged: NodeId,
        parent: Option<NodeId>,
        environment: bool,
        mut beside: Option<(NodeId, bool)>,
    ) {
        let carried = self.drag_set(dragged);
        if !self.is_editing() || beside.is_some_and(|(anchor, _)| carried.contains(&anchor)) {
            return;
        }
        let mut next = self.scene.clone();
        for id in self.drag_roots(dragged) {
            if !fits(&next, id, parent) {
                continue;
            }
            let Some(node) = next.node_mut(id) else {
                continue;
            };
            node.parent = parent;
            node.environment = environment;
            if let Some((anchor, after)) = beside {
                next.place(id, anchor, after);
                // The next one follows this one, keeping their order.
                beside = Some((id, true));
            }
        }
        if next == self.scene {
            return;
        }
        self.begin_action();
        self.scene = next;
        if let Some(parent) = parent {
            self.closed_groups.retain(|x| *x != parent);
        }
        self.remove_empty_groups();
        self.prune_selection();
        self.end_action();
    }
}

/// Objects go in folders or under other objects; folders only go in
/// folders. No cycles, nothing under the ground, limited depth.
fn fits(scene: &Scene, id: NodeId, parent: Option<NodeId>) -> bool {
    let Some(node) = scene.node(id) else {
        return false;
    };
    if node.kind == NodeKind::Ground {
        return false;
    }
    let Some(parent) = parent else {
        return true;
    };
    let Some(target) = scene.node(parent) else {
        return false;
    };
    let below = super::hierarchy::descendants(scene, id);
    let height = below
        .iter()
        .map(|d| super::hierarchy::depth(scene, *d))
        .max()
        .map_or(0, |d| d - super::hierarchy::depth(scene, id));
    !(parent == id
        || below.contains(&parent)
        || target.kind == NodeKind::Ground
        || (node.kind == NodeKind::Group && target.kind != NodeKind::Group)
        || super::hierarchy::depth(scene, parent) + 1 + height > super::hierarchy::MAX_DEPTH)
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

    fn solids(st: &EditorState) -> Vec<NodeId> {
        st.scene
            .nodes()
            .iter()
            .filter(|n| n.kind != NodeKind::Ground)
            .map(|n| n.id)
            .collect()
    }

    #[test]
    fn dropping_on_a_line_reorders_and_undoes_in_one_step() {
        let mut st = EditorState::default();
        let ids = solids(&st);
        st.place_node(ids[2], ids[0], false);
        assert_eq!(solids(&st), [ids[2], ids[0], ids[1]]);
        st.undo();
        assert_eq!(solids(&st), ids);
    }

    #[test]
    fn dragging_one_selected_row_carries_the_selection_in_order() {
        let mut st = EditorState::default();
        let ids = solids(&st);
        st.set_multi(true);
        st.select_all_of(vec![ids[1], ids[0]]);
        st.place_node(ids[1], ids[2], true);
        assert_eq!(solids(&st), [ids[2], ids[0], ids[1]]);
    }
}
