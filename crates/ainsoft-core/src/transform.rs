use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Position, rotation, and scale of a node relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn from_position(position: Vec3) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub fn to_matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.safe_rotation(), self.position)
    }

    /// Rotation that is always a valid unit quaternion. Scene files and
    /// editor input can carry unnormalized or NaN values, which would
    /// otherwise skew the matrix or fill it with NaN.
    fn safe_rotation(self) -> Quat {
        let rotation = self.rotation;
        if rotation.is_normalized() {
            rotation
        } else if rotation.is_finite() && rotation.length_squared() > 1e-12 {
            rotation.normalize()
        } else {
            Quat::IDENTITY
        }
    }

    /// World transform of a child under `parent`. Matrix compose keeps
    /// this correct for rotated parents, unlike adding positions.
    pub fn world_matrix(self, parent: Mat4) -> Mat4 {
        parent * self.to_matrix()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_identity() {
        assert_eq!(Transform::default().to_matrix(), Mat4::IDENTITY);
    }

    #[test]
    fn child_inherits_parent_offset() {
        let parent = Transform::from_position(Vec3::new(10.0, 0.0, 0.0)).to_matrix();
        let child = Transform::from_position(Vec3::new(0.0, 2.0, 0.0));
        let world = child.world_matrix(parent);
        assert_eq!(
            world.transform_point3(Vec3::ZERO),
            Vec3::new(10.0, 2.0, 0.0)
        );
    }

    #[test]
    fn unnormalized_rotation_is_repaired() {
        let transform = Transform {
            rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 2.0),
            ..Transform::default()
        };
        assert_eq!(transform.to_matrix(), Mat4::IDENTITY);
    }

    #[test]
    fn broken_rotation_falls_back_to_identity() {
        for rotation in [
            Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0),
            Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
        ] {
            let matrix = Transform {
                rotation,
                ..Transform::default()
            }
            .to_matrix();
            assert!(matrix.is_finite());
            assert_eq!(matrix, Mat4::IDENTITY);
        }
    }
}
