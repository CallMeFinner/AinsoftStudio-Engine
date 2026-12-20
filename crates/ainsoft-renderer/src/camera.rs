//! Camera math: where the eye is and how 3D flattens to screen.
//!
//! Y-up, right-handed, 1 unit = 1 meter (locked engine-wide).

use glam::{Mat4, Vec3};

/// A perspective camera looking at a target point.
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub fov_y_degrees: f32,
}

impl Camera {
    /// Starter view: slightly above and to the side of origin,
    /// so three cube faces are visible at once.
    pub fn starter() -> Self {
        Self {
            position: Vec3::new(2.4, 1.8, 3.4),
            target: Vec3::ZERO,
            fov_y_degrees: 45.0,
        }
    }

    /// View-projection matrix for the given viewport aspect
    /// (width / height). Depth range is 0..1, wgpu style.
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        // Vulkan convention: depth 0..1 with Y flip, which is
        // what wgpu expects on both Vulkan and GLES.
        let projection = glam::camera::rh::proj::vulkan::perspective(
            self.fov_y_degrees.to_radians(),
            aspect.max(0.01),
            0.1,
            100.0,
        );
        let view = glam::camera::rh::view::look_at_mat4(self.position, self.target, Vec3::Y);
        projection * view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_projects_inside_clip_space() {
        let camera = Camera::starter();
        let clip = camera.view_projection(0.5) * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0);
        assert!(ndc.z > 0.0 && ndc.z < 1.0);
    }
}
