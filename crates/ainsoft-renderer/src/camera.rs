//! Camera math: where the eye is and how 3D flattens to screen.
//!
//! Y-up, right-handed, 1 unit = 1 meter (locked engine-wide).

use glam::{Mat4, Vec3};

/// Viewport aspect (width / height) the editor layout is designed for.
/// Narrower viewports widen the vertical FOV so the scene shrinks
/// instead of being cropped.
const REFERENCE_ASPECT: f32 = 1.6;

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
        let aspect = aspect.max(0.01);
        let half_tan =
            (self.fov_y_degrees.to_radians() * 0.5).tan() * (REFERENCE_ASPECT / aspect).max(1.0);
        let projection =
            glam::camera::rh::proj::directx::perspective(2.0 * half_tan.atan(), aspect, 0.1, 100.0);
        let view = glam::camera::rh::view::look_at_mat4(self.position, self.target, Vec3::Y);
        projection * view
    }
}

/// Orbit camera: yaw/pitch/distance around a target, driven by
/// touch drag (orbit) and pinch (zoom) in Step 4.
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y_degrees: f32,
}

impl OrbitCamera {
    pub fn starter() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.61,
            pitch: 0.42,
            distance: 5.8,
            fov_y_degrees: 45.0,
        }
    }

    /// Drag delta in pixels. Pitch clamps short of the poles so
    /// the view never flips upside down.
    pub fn orbit(&mut self, dx_pixels: f32, dy_pixels: f32) {
        self.yaw -= dx_pixels * 0.008;
        self.pitch = (self.pitch + dy_pixels * 0.008).clamp(-1.45, 1.45);
    }

    /// Pinch ratio > 1 zooms in. Distance clamps keep the cube
    /// out of the near plane and inside the far plane.
    pub fn pan(&mut self, dx_pixels: f32, dy_pixels: f32) {
        let forward = (self.target - self.position()).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let scale = self.distance * 0.0015;
        self.target += (-right * dx_pixels + up * dy_pixels) * scale;
    }

    pub fn zoom(&mut self, ratio: f32) {
        if ratio > 0.0 {
            self.distance = (self.distance / ratio).clamp(1.6, 20.0);
        }
    }

    /// Centers on a sphere and backs off until it fits.
    pub fn focus(&mut self, center: Vec3, radius: f32) {
        if center.is_finite() && radius.is_finite() {
            self.target = center;
            let half = (self.fov_y_degrees.to_radians() * 0.5).sin().max(0.1);
            self.distance = (radius / half * 1.2).clamp(1.6, 20.0);
        }
    }

    /// Turns the view while the eye stays where it is (fly mode).
    pub fn look(&mut self, dx_pixels: f32, dy_pixels: f32) {
        let eye = self.position();
        self.orbit(dx_pixels * 0.5, dy_pixels * 0.5);
        self.target += eye - self.position();
    }

    /// Moves the camera by meters along (right, up, forward).
    pub fn fly(&mut self, step: Vec3) {
        if !step.is_finite() {
            return;
        }
        let forward = (self.target - self.position()).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let moved = self.target + right * step.x + Vec3::Y * step.y + forward * step.z;
        self.target = moved.clamp(Vec3::splat(-1000.0), Vec3::splat(1000.0));
    }

    pub fn position(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.target
            + Vec3::new(
                self.distance * cos_pitch * sin_yaw,
                self.distance * sin_pitch,
                self.distance * cos_pitch * cos_yaw,
            )
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        Camera {
            position: self.position(),
            target: self.target,
            fov_y_degrees: self.fov_y_degrees,
        }
        .view_projection(aspect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_pitch_clamps_and_zoom_clamps() {
        let mut camera = OrbitCamera::starter();
        camera.orbit(0.0, 10_000.0);
        assert!(camera.pitch <= 1.45);
        camera.orbit(0.0, -20_000.0);
        assert!(camera.pitch >= -1.45);
        camera.zoom(1_000.0);
        assert!(camera.distance >= 1.6);
        camera.zoom(0.0001);
        assert!(camera.distance <= 20.0);
    }

    #[test]
    fn looking_around_keeps_the_eye_still() {
        let mut camera = OrbitCamera::starter();
        let eye = camera.position();
        camera.look(120.0, 40.0);
        assert!(camera.position().distance(eye) < 1e-4);
    }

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
