//! Groups: folders in the Explorer. A group node stays at the identity
//! transform, so its members keep their own world transforms.

use super::EditorState;
use ainsoft_core::{NodeId, NodeKind, Transform};

impl EditorState {
    /// Every object inside a folder, however deeply.
    pub(super) fn members(&self, group: NodeId) -> Vec<NodeId> {
        super::hierarchy::descendants(&self.scene, group)
            .into_iter()
            .filter(|id| {
                self.scene
                    .node(*id)
                    .is_some_and(|n| n.kind != NodeKind::Group)
            })
            .collect()
    }

    /// Selected nodes that may go into a group. The ground stays out.
    fn groupable(&self) -> Vec<NodeId> {
        self.targets()
            .into_iter()
            .filter(|id| {
                self.scene
                    .node(*id)
                    .is_some_and(|n| !matches!(n.kind, NodeKind::Ground | NodeKind::Group))
            })
            .collect()
    }

    pub(crate) fn can_group(&self) -> bool {
        self.is_editing() && !self.groupable().is_empty()
    }

    /// Moves the selection into a new group, as one undo step.
    pub(crate) fn group_selected(&mut self) {
        if !self.can_group() {
            return;
        }
        let members = self.groupable();
        // A whole folder selected is nested as a folder; children stay
        // with their parent object.
        let units = match self.picked_group() {
            Some(folder) => vec![folder],
            None => super::hierarchy::roots(&self.scene, &members),
        };
        let parent_of = |id: &NodeId| self.scene.node(*id).and_then(|n| n.parent);
        let parent = units.first().and_then(parent_of).filter(|p| {
            self.scene
                .node(*p)
                .is_some_and(|n| n.kind == NodeKind::Group)
                && units.iter().all(|id| parent_of(id) == Some(*p))
        });
        self.begin_action();
        let name = self.unused_name("Group");
        let group = self
            .scene
            .add_node_kind(name, NodeKind::Group, parent, Transform::default());
        for id in &units {
            if let Some(node) = self.scene.node_mut(*id) {
                node.parent = Some(group);
            }
        }
        self.remove_empty_groups();
        self.select_all_of(members);
        self.end_action();
    }

    /// Releases the members to the top level and removes the group.
    pub(crate) fn ungroup(&mut self, group: NodeId) {
        let is_group = self
            .scene
            .node(group)
            .is_some_and(|n| n.kind == NodeKind::Group);
        if !self.is_editing() || !is_group {
            return;
        }
        self.begin_action();
        let Some((parent, environment)) = self.scene.node(group).map(|n| (n.parent, n.environment))
        else {
            return;
        };
        let children: Vec<NodeId> = self.scene.children_of(Some(group)).map(|n| n.id).collect();
        for id in children {
            if let Some(node) = self.scene.node_mut(id) {
                node.parent = parent;
                node.environment = environment;
            }
        }
        self.scene.remove_node(group);
        self.closed_groups.retain(|x| *x != group);
        self.prune_selection();
        self.end_action();
    }

    /// Tapping a group selects its members, so they move together. With
    /// Multi already on, it adds them, or removes them if all are picked.
    pub(crate) fn pick_group(&mut self, group: NodeId) {
        let members = self.members(group);
        if !self.multi_mode || self.group_pick {
            self.set_multi(true);
            self.group_pick = true;
            self.select_all_of(members);
            return;
        }
        let drop = self.group_selected_fully(group);
        let mut picked = self.multi_selected.clone();
        picked.retain(|id| !members.contains(id));
        if !drop {
            picked.extend(members);
        }
        self.select_all_of(picked);
    }

    pub(crate) fn group_selected_fully(&self, group: NodeId) -> bool {
        let members = self.members(group);
        !members.is_empty() && members.iter().all(|id| self.is_selected(*id))
    }

    pub(crate) fn group_locked(&self, group: NodeId) -> bool {
        let members = self.members(group);
        !members.is_empty() && members.iter().all(|id| self.is_locked(*id))
    }

    pub(crate) fn unlock_group(&mut self, group: NodeId) {
        for id in self.members(group) {
            self.unlock(id);
        }
    }

    /// Hides all members if any is visible, else shows them all.
    pub(crate) fn toggle_group_visible(&mut self, group: NodeId) {
        if !self.is_editing() || self.scene.node(group).is_none() {
            return;
        }
        let below = super::hierarchy::descendants(&self.scene, group);
        let show = !below.iter().any(|id| {
            self.scene
                .node(*id)
                .is_some_and(|n| n.kind != NodeKind::Group && n.visible)
        });
        self.begin_action();
        for id in below.into_iter().chain([group]) {
            if let Some(node) = self.scene.node_mut(id) {
                node.visible = show;
            }
        }
        self.end_action();
    }

    /// Part of the caller's undo step.
    pub(crate) fn remove_empty_groups(&mut self) {
        // Repeats: removing a folder can leave its parent folder empty.
        while let Some(id) = self
            .scene
            .nodes()
            .iter()
            .find(|n| {
                n.kind == NodeKind::Group && self.scene.children_of(Some(n.id)).next().is_none()
            })
            .map(|n| n.id)
        {
            self.scene.remove_node(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_and_ungroup_keep_transforms() {
        let mut st = EditorState::default();
        let cube = st.selected.expect("cube");
        let before = st.scene.world_matrix(cube);
        st.group_selected();
        let group = st.scene.node(cube).and_then(|n| n.parent).expect("grouped");
        assert_eq!(st.scene.world_matrix(cube), before);
        st.ungroup(group);
        assert!(st.scene.node(group).is_none());
        assert_eq!(st.scene.node(cube).and_then(|n| n.parent), None);
    }

    #[test]
    fn deleting_all_members_removes_the_group() {
        let mut st = EditorState::default();
        let count = st.scene.nodes().len();
        st.group_selected();
        st.delete_selected();
        assert_eq!(st.scene.nodes().len(), count - 1);
    }
}
