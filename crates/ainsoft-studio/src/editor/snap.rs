//! Grid, angle and surface snapping, and drop-to-ground.

use super::{EditorState, Tool};
use ainsoft_core::glam::{Mat3, Vec3};
use ainsoft_core::{NodeId, NodeKind, Transform};

pub(crate) const GRID_STEP: f32 = 0.5;
pub(crate) const ANGLE_STEP: f32 = std::f32::consts::PI / 12.0;

/// Half size of each shape at scale 1.
pub(crate) fn base_half(kind: NodeKind) -> Vec3 {
    match kind {
        NodeKind::Cylinder | NodeKind::Cone => Vec3::new(0.4, 0.5, 0.4),
        NodeKind::Plane => Vec3::new(0.5, 0.02, 0.5),
        NodeKind::Capsule => Vec3::new(0.35, 0.65, 0.35),
        NodeKind::Torus => Vec3::new(0.48, 0.16, 0.48),
        _ => Vec3::splat(0.5),
    }
}

/// World-axis box around a node (slightly generous for round shapes).
pub(super) fn bounds(kind: NodeKind, t: Transform) -> (Vec3, Vec3) {
    let half = base_half(kind) * t.scale;
    let extent = if kind == NodeKind::Sphere {
        half
    } else {
        let m = Mat3::from_quat(t.rotation);
        Mat3::from_cols(m.x_axis.abs(), m.y_axis.abs(), m.z_axis.abs()) * half
    };
    (t.position - extent, t.position + extent)
}

impl EditorState {
    fn solid(&self, id: NodeId) -> Option<(NodeKind, Transform)> {
        self.scene
            .node(id)
            .filter(|n| !matches!(n.kind, NodeKind::Ground | NodeKind::Group))
            .map(|n| (n.kind, n.transform))
    }

    fn ground_height(&self) -> f32 {
        self.scene
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Ground)
            .map_or(0.0, |n| n.transform.position.y)
    }

    /// `ids` with everything that moves along with them.
    fn with_children(&self, ids: &[NodeId]) -> Vec<NodeId> {
        let mut all = ids.to_vec();
        for id in ids {
            for child in super::hierarchy::descendants(&self.scene, *id) {
                if !all.contains(&child) && !self.is_locked(child) {
                    all.push(child);
                }
            }
        }
        all
    }

    fn shift_y(&mut self, ids: &[NodeId], by: f32) {
        for id in ids {
            if let Some(node) = self.scene.node_mut(*id) {
                if node.kind != NodeKind::Group {
                    node.transform.position.y += by;
                    node.transform.position = ainsoft_core::clamp_position(node.transform.position);
                }
            }
        }
    }

    /// Lowers (or raises) each selected object onto the ground, keeping
    /// its children in place relative to it. One undo step.
    pub(crate) fn drop_to_ground(&mut self) {
        if !self.is_editing() {
            return;
        }
        let picked: Vec<NodeId> = self
            .targets()
            .into_iter()
            .filter(|id| !self.is_locked(*id) && self.solid(*id).is_some())
            .collect();
        if picked.is_empty() {
            return;
        }
        self.begin_action();
        let ground = self.ground_height();
        for root in super::hierarchy::roots(&self.scene, &picked) {
            let moving = self.with_children(&[root]);
            let low = moving
                .iter()
                .filter_map(|id| self.solid(*id))
                .map(|(kind, t)| bounds(kind, t).0.y)
                .fold(f32::MAX, f32::min);
            if low < f32::MAX {
                self.shift_y(&moving, ground - low);
            }
        }
        self.end_action();
    }

    /// Rests the selection on the highest thing under it, else the ground.
    pub(crate) fn settle_on_surface(&mut self) {
        if !self.snap_surface || !self.is_editing() {
            return;
        }
        let picked: Vec<NodeId> = self
            .targets()
            .into_iter()
            .filter(|id| !self.is_locked(*id) && self.solid(*id).is_some())
            .collect();
        let moving = self.with_children(&picked);
        let mut low = Vec3::splat(f32::MAX);
        let mut high = Vec3::splat(f32::MIN);
        for (kind, t) in moving.iter().filter_map(|id| self.solid(*id)) {
            let (a, b) = bounds(kind, t);
            low = low.min(a);
            high = high.max(b);
        }
        if low.y == f32::MAX {
            return;
        }
        let middle = (low.y + high.y) * 0.5;
        let support = self
            .scene
            .nodes()
            .iter()
            .filter(|n| n.visible && !moving.contains(&n.id))
            .filter(|n| !matches!(n.kind, NodeKind::Ground | NodeKind::Group))
            .map(|n| bounds(n.kind, n.transform))
            .filter(|(a, b)| {
                a.x < high.x - 0.01
                    && b.x > low.x + 0.01
                    && a.z < high.z - 0.01
                    && b.z > low.z + 0.01
                    && a.y <= middle
            })
            .map(|(_, b)| b.y)
            .fold(self.ground_height(), f32::max);
        self.shift_y(&moving, support - low.y);
    }

    pub(crate) fn begin_drag(&mut self) {
        self.snap_rem = 0.0;
    }

    /// Turns a raw gizmo drag into whole snap steps. Small movements add
    /// up until they reach the next step.
    pub(crate) fn snap_amount(&mut self, axis: usize, amount: f32) -> f32 {
        if axis > 2 || !amount.is_finite() {
            return 0.0;
        }
        // Degrees left over from Rotate must not become a Move step.
        if self.snap_tool != self.tool {
            self.snap_tool = self.tool;
            self.snap_rem = 0.0;
        }
        match self.tool {
            Tool::Rotate if self.snap_angle => {
                self.snap_rem += amount;
                if self.snap_rem.abs() < ANGLE_STEP {
                    return 0.0;
                }
                let step = ANGLE_STEP.copysign(self.snap_rem);
                self.snap_rem -= step;
                step
            }
            Tool::Move | Tool::Select if self.snap_grid => {
                let here = self.group_pivot().or_else(|| {
                    self.selected
                        .and_then(|id| self.scene.node(id))
                        .map(|n| n.transform.position)
                });
                let Some(here) = here else {
                    return 0.0;
                };
                self.snap_rem += amount;
                let wanted = ((here[axis] + self.snap_rem) / GRID_STEP).round() * GRID_STEP;
                let step = wanted - here[axis];
                if step.abs() < 1e-4 {
                    return 0.0;
                }
                self.snap_rem -= step;
                step
            }
            _ => amount,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_puts_the_bottom_on_the_ground() {
        let mut st = EditorState::default();
        let cube = st.selected.expect("cube");
        st.scene.node_mut(cube).expect("cube").transform.position.y = 4.0;
        st.drop_to_ground();
        let y = st.scene.node(cube).expect("cube").transform.position.y;
        assert!((y - 0.5).abs() < 1e-5);
    }

    #[test]
    fn small_drags_add_up_to_a_grid_step() {
        let mut st = EditorState {
            tool: Tool::Move,
            snap_grid: true,
            ..Default::default()
        };
        st.begin_drag();
        let total: f32 = (0..6).map(|_| st.snap_amount(0, 0.05)).sum();
        assert!((total - 0.5).abs() < 1e-5, "moved {total}");
    }

    #[test]
    fn surface_snap_rests_on_the_object_below() {
        let mut st = EditorState {
            snap_surface: true,
            ..Default::default()
        };
        let cube = st.selected.expect("cube");
        // Above the sphere at x = 1.7.
        st.scene.node_mut(cube).expect("cube").transform.position = Vec3::new(1.7, 3.0, 0.0);
        st.settle_on_surface();
        let y = st.scene.node(cube).expect("cube").transform.position.y;
        assert!((y - 1.5).abs() < 1e-5, "y={y}");
    }
}
