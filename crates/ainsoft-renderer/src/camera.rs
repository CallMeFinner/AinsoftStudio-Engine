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
        // wgpu NDC is Y-up with depth 0..1 on every backend (it flips
        // Y internally for Vulkan). glam's `directx` projection is the
        // matching one; its `vulkan` projection is Y-down and would
        // render the scene upside down with front faces culled.
        let projection = glam::camera::rh::proj::directx::perspective(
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

    fn project(camera: &Camera, point: Vec3) -> Vec3 {
        let clip = camera.view_projection(1.0) * point.extend(1.0);
        clip.truncate() / clip.w
    }

    /// wgpu NDC is Y-up, so a point above the target must land above
    /// the screen center. A Y-down (Vulkan-style) matrix fails this.
    #[test]
    fn world_up_is_screen_up() {
        let camera = Camera::starter();
        let center = project(&camera, Vec3::ZERO);
        let above = project(&camera, Vec3::new(0.0, 0.5, 0.0));
        assert!(above.y > center.y, "image is upside down");
    }

    /// Front faces must stay counter-clockwise on screen, or back-face
    /// culling removes the faces the camera should see.
    #[test]
    fn visible_cube_faces_stay_counter_clockwise() {
        use crate::mesh::cube_vertices;
        let camera = Camera::starter();
        let vertices = cube_vertices();
        // +Z, +X and +Y faces start at vertices 0, 8 and 16; the
        // starter camera sits on the +X/+Y/+Z side of the cube.
        for base in [0usize, 8, 16] {
            let p = |i: usize| project(&camera, Vec3::from(vertices[base + i].position));
            let (a, b, c) = (p(0), p(1), p(2));
            let signed_area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            assert!(signed_area > 0.0, "face at vertex {base} is clockwise");
        }
    }
}
