//! Tap picking and gizmo axis math (Step 6).
//!
//! Pure math, unit-tested: screen tap to world ray, ray vs
//! object bounds, and dragging along one world axis.

use glam::{Quat, Vec3};

use crate::camera::OrbitCamera;

/// World ray through a screen point (pixels, origin top-left).
pub fn screen_ray(camera: &OrbitCamera, x: f32, y: f32, width: f32, height: f32) -> (Vec3, Vec3) {
    let aspect = (width / height.max(1.0)).max(0.01);
    let inverse = camera.view_projection(aspect).inverse();
    let ndc_x = 2.0 * x / width.max(1.0) - 1.0;
    let ndc_y = 1.0 - 2.0 * y / height.max(1.0);
    let near = inverse * glam::Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
    let far = inverse * glam::Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
    let near = near.truncate() / near.w;
    let far = far.truncate() / far.w;
    (near, (far - near).normalize())
}

/// Nearest hit distance of a ray against an axis-aligned box.
pub fn ray_box(origin: Vec3, dir: Vec3, center: Vec3, half: Vec3) -> Option<f32> {
    let min = center - half;
    let max = center + half;
    let mut t_min = 0.0f32;
    let mut t_max = f32::MAX;
    for axis in 0..3 {
        let (o, d) = (origin[axis], dir[axis]);
        if d.abs() < 1e-8 {
            if o < min[axis] || o > max[axis] {
                return None;
            }
        } else {
            let mut t1 = (min[axis] - o) / d;
            let mut t2 = (max[axis] - o) / d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
}

/// Ray vs rotated/scaled box: move ray into object local space.
pub fn ray_obb(
    origin: Vec3,
    dir: Vec3,
    center: Vec3,
    half: Vec3,
    rotation: Quat,
    scale: Vec3,
) -> Option<f32> {
    let inverse = rotation.inverse();
    let local_origin = inverse * (origin - center) / scale;
    let local_dir = inverse * dir / scale;
    ray_box(local_origin, local_dir, Vec3::ZERO, half)
}

/// Angle swept around `axis` between two screen points, by
/// projecting both rays onto the ring plane through `center`.
pub fn rotate_angle(
    camera: &OrbitCamera,
    center: Vec3,
    axis: usize,
    prev: (f32, f32),
    pos: (f32, f32),
    width: f32,
    height: f32,
) -> f32 {
    let normal = Vec3::AXES[axis];
    let point_on_plane = |x: f32, y: f32| -> Option<Vec3> {
        let (origin, dir) = screen_ray(camera, x, y, width, height);
        let denom = dir.dot(normal);
        if denom.abs() < 0.2 {
            return None; // ring edge-on
        }
        let t = (center - origin).dot(normal) / denom;
        if t <= 0.0 {
            return None;
        }
        Some(origin + dir * t - center)
    };
    let (Some(a), Some(b)) = (point_on_plane(prev.0, prev.1), point_on_plane(pos.0, pos.1)) else {
        return 0.0;
    };
    if a.length_squared() < 1e-6 || b.length_squared() < 1e-6 {
        return 0.0;
    }
    let angle = a.angle_between(b);
    if a.cross(b).dot(normal) < 0.0 {
        -angle
    } else {
        angle
    }
}

/// Which gizmo axis a tap grabs: the axis whose segment
/// (center to center+axis*length) passes nearest the ray,
/// within `threshold` meters. Returns axis index 0/1/2.
pub fn gizmo_axis(
    origin: Vec3,
    dir: Vec3,
    center: Vec3,
    length: f32,
    threshold: f32,
) -> Option<usize> {
    gizmo_axis_dirs(origin, dir, center, length, threshold, Vec3::AXES)
}

pub fn gizmo_axis_dirs(
    origin: Vec3,
    dir: Vec3,
    center: Vec3,
    length: f32,
    threshold: f32,
    axes: [Vec3; 3],
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (axis, dir_axis) in axes.iter().enumerate() {
        let end = center + *dir_axis * length;
        let distance = segment_ray_distance(center, end, origin, dir);
        if distance < threshold && best.is_none_or(|(_, d)| distance < d) {
            best = Some((axis, distance));
        }
    }
    best.map(|(axis, _)| axis)
}

/// Which rotate ring a tap grabs: nearest ring circle within
/// threshold. Rings lie in the plane perpendicular to their axis.
pub fn gizmo_ring(
    origin: Vec3,
    dir: Vec3,
    center: Vec3,
    radius: f32,
    threshold: f32,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for axis in 0..3 {
        let u = Vec3::AXES[(axis + 1) % 3];
        let v = Vec3::AXES[(axis + 2) % 3];
        let mut distance = f32::MAX;
        for i in 0..32 {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            let point = center + (u * a.cos() + v * a.sin()) * radius;
            let along = (point - origin).dot(dir).max(0.0);
            distance = distance.min((origin + dir * along - point).length());
        }
        if distance < threshold && best.is_none_or(|(_, d)| distance < d) {
            best = Some((axis, distance));
        }
    }
    best.map(|(axis, _)| axis)
}

fn segment_ray_distance(a: Vec3, b: Vec3, origin: Vec3, dir: Vec3) -> f32 {
    // Sample the segment; gizmo arrows are short and taps are
    // rare, so 16 samples are plenty and obviously correct.
    let mut best = f32::MAX;
    for i in 0..=16 {
        let point = a.lerp(b, i as f32 / 16.0);
        let to_point = point - origin;
        let along = to_point.dot(dir).max(0.0);
        best = best.min((origin + dir * along - point).length());
    }
    best
}

/// Move amount along `axis` for a screen drag: project the
/// axis direction to screen, then map drag pixels onto it.
/// `world_per_pixel` scales pixels to meters at the object.
pub fn axis_drag_amount(
    camera: &OrbitCamera,
    center: Vec3,
    axis: usize,
    drag_pixels: (f32, f32),
    width: f32,
    height: f32,
) -> f32 {
    axis_drag_amount_dir(camera, center, Vec3::AXES[axis], drag_pixels, width, height)
}

/// Rotation (radians about +axis) for a finger drag on a rotate ring.
///
/// The finger is matched to the nearest point on the ring, and its drag is
/// projected onto the ring's on-screen tangent there. Unlike intersecting
/// the ring plane, this works at every camera angle (even edge-on rings)
/// and the object turns the way the finger moves.
pub fn rotate_drag(
    camera: &OrbitCamera,
    center: Vec3,
    axis: usize,
    radius: f32,
    pos: (f32, f32),
    drag: (f32, f32),
    view: (f32, f32),
) -> f32 {
    let (width, height) = view;
    let aspect = (width / height.max(1.0)).max(0.01);
    let vp = camera.view_projection(aspect);
    let project = |point: Vec3| -> Option<glam::Vec2> {
        let clip = vp * point.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(glam::Vec2::new(
            (ndc.x + 1.0) * 0.5 * width,
            (1.0 - ndc.y) * 0.5 * height,
        ))
    };
    let u = Vec3::AXES[(axis + 1) % 3];
    let v = Vec3::AXES[(axis + 2) % 3];
    let ring = |a: f32| center + (u * a.cos() + v * a.sin()) * radius;

    // Ring point nearest the finger.
    let finger = glam::Vec2::new(pos.0, pos.1);
    let mut best: Option<(f32, f32)> = None;
    for i in 0..64 {
        let a = i as f32 / 64.0 * std::f32::consts::TAU;
        if let Some(screen) = project(ring(a)) {
            let d = screen.distance(finger);
            if best.is_none_or(|(_, best_d)| d < best_d) {
                best = Some((a, d));
            }
        }
    }
    let Some((angle, _)) = best else {
        return 0.0;
    };

    // Screen motion per radian of rotation at that point.
    const STEP: f32 = 0.05;
    let (Some(s0), Some(s1)) = (project(ring(angle)), project(ring(angle + STEP))) else {
        return 0.0;
    };
    let tangent = s1 - s0;
    let tangent_dir = tangent.normalize_or_zero();
    if tangent_dir == glam::Vec2::ZERO {
        return 0.0;
    }

    // Floor the speed so an edge-on ring cannot spin the object wildly:
    // never faster than 2x the face-on feel.
    let forward = (camera.target - camera.position()).normalize_or_zero();
    let mut right = forward.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO {
        right = Vec3::X;
    }
    let nominal = match (project(center), project(center + right * radius)) {
        (Some(a), Some(b)) => (b - a).length(),
        _ => 100.0,
    };
    let px_per_rad = (tangent.length() / STEP).max(nominal * 0.5).max(1.0);

    let along = glam::Vec2::new(drag.0, drag.1).dot(tangent_dir);
    let radians = along / px_per_rad;
    if radians.is_finite() {
        radians
    } else {
        0.0
    }
}

/// Like `axis_drag_amount`, along any unit world direction
/// (e.g. an object's rotated local axis).
pub fn axis_drag_amount_dir(
    camera: &OrbitCamera,
    center: Vec3,
    dir: Vec3,
    drag_pixels: (f32, f32),
    width: f32,
    height: f32,
) -> f32 {
    let aspect = (width / height.max(1.0)).max(0.01);
    let vp = camera.view_projection(aspect);
    // A point on or behind the camera plane (w <= 0) has no valid
    // screen position; dividing by it gives inf/NaN or a mirrored
    // result, and a NaN drag would poison the object's position.
    let project = |point: Vec3| -> Option<glam::Vec2> {
        let clip = vp * point.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(glam::Vec2::new(
            (ndc.x + 1.0) * 0.5 * width,
            (1.0 - ndc.y) * 0.5 * height,
        ))
    };
    let (Some(start), Some(end)) = (project(center), project(center + dir)) else {
        return 0.0;
    };
    let axis_screen = end - start;
    let length_sq = axis_screen.length_squared();
    if length_sq < 1.0 {
        return 0.0; // axis points at the camera; ignore drag
    }
    // Drag projected onto the axis, in meters (1 unit = axis).
    let amount = glam::Vec2::new(drag_pixels.0, drag_pixels.1).dot(axis_screen) / length_sq;
    if amount.is_finite() {
        amount
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_tap_ray_hits_origin_box() {
        let camera = OrbitCamera::starter();
        let (origin, dir) = screen_ray(&camera, 800.0, 360.0, 1600.0, 720.0);
        let hit = ray_box(origin, dir, Vec3::new(0.0, 0.5, 0.0), Vec3::splat(0.5));
        assert!(hit.is_some(), "center tap must hit the cube");
    }

    #[test]
    fn corner_tap_misses_all_objects() {
        let camera = OrbitCamera::starter();
        let (origin, dir) = screen_ray(&camera, 10.0, 10.0, 1600.0, 720.0);
        for center in [
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(1.7, 0.5, 0.0),
            Vec3::new(-1.7, 0.5, 0.0),
        ] {
            assert!(ray_box(origin, dir, center, Vec3::splat(0.5)).is_none());
        }
    }

    #[test]
    fn gizmo_axis_picks_nearest_arrow() {
        let camera = OrbitCamera::starter();
        let center = Vec3::new(0.0, 0.5, 0.0);
        // Ray aimed at the Y arrow tip.
        let tip = center + Vec3::Y * 0.9;
        let origin = camera.position();
        let dir = (tip - origin).normalize();
        assert_eq!(gizmo_axis(origin, dir, center, 1.0, 0.25), Some(1));
    }

    #[test]
    fn rotated_box_pick_matches_visual() {
        // Cube rotated 45 deg about Y: corner reaches x=0.707.
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let hit = ray_obb(
            Vec3::new(0.65, 0.5, 3.0),
            Vec3::NEG_Z,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::splat(0.5),
            rot,
            Vec3::ONE,
        );
        assert!(hit.is_some(), "rotated corner must be tappable");
        let miss = ray_obb(
            Vec3::new(0.65, 0.5, 3.0),
            Vec3::NEG_Z,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::splat(0.5),
            Quat::IDENTITY,
            Vec3::ONE,
        );
        assert!(miss.is_none());
    }

    #[test]
    fn ring_grab_picks_y_ring_at_its_edge() {
        let camera = OrbitCamera::starter();
        let center = Vec3::new(0.0, 0.5, 0.0);
        let point = center + Vec3::Z * 0.75; // on Y ring (XZ plane)
        let origin = camera.position();
        let dir = (point - origin).normalize();
        assert_eq!(gizmo_ring(origin, dir, center, 0.75, 0.2), Some(1));
    }

    #[test]
    fn drag_ignores_points_behind_the_camera() {
        let camera = OrbitCamera::starter();
        let behind = camera.position() * 2.0 - camera.target;
        for axis in 0..3 {
            let amount = axis_drag_amount(&camera, behind, axis, (30.0, -20.0), 1600.0, 720.0);
            assert_eq!(amount, 0.0);
        }
    }

    #[test]
    fn drag_along_screen_axis_moves_positive() {
        let camera = OrbitCamera::starter();
        let center = Vec3::new(0.0, 0.5, 0.0);
        // Dragging up on screen should raise Y.
        let amount = axis_drag_amount(&camera, center, 1, (0.0, -50.0), 1600.0, 720.0);
        assert!(amount > 0.0, "up drag must move +Y, got {amount}");
    }
}
