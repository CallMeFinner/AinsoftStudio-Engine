use serde::{Deserialize, Serialize};

/// Surface description shared by editor and renderer.
/// PBR fields land in Phase 3; color and roughness are enough to
/// prove the scene format end to end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    /// Linear RGBA, 0.0..=1.0 per channel.
    pub base_color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            base_color: [0.91, 0.91, 0.91, 1.0],
            roughness: 0.8,
            metallic: 0.0,
        }
    }
}

impl Material {
    pub fn new(name: impl Into<String>, base_color: [f32; 4]) -> Self {
        Self {
            name: name.into(),
            base_color,
            ..Self::default()
        }
    }

    /// Clamp editor input so a bad slider value cannot poison rendering.
    /// NaN survives `clamp`, so it is replaced with the default value.
    pub fn sanitized(mut self) -> Self {
        let default = Self::default();
        for (channel, fallback) in self.base_color.iter_mut().zip(default.base_color) {
            *channel = unit_or(*channel, fallback);
        }
        self.roughness = unit_or(self.roughness, default.roughness);
        self.metallic = unit_or(self.metallic, default.metallic);
        self
    }
}

/// `value` clamped to 0..=1, or `fallback` when it is NaN.
fn unit_or(value: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitized_clamps_out_of_range_values() {
        let material = Material {
            roughness: 4.0,
            metallic: -1.0,
            ..Material::new("Test", [2.0, 0.5, -0.5, 1.0])
        }
        .sanitized();
        assert_eq!(material.base_color, [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(material.roughness, 1.0);
        assert_eq!(material.metallic, 0.0);
    }

    #[test]
    fn sanitized_replaces_nan_with_defaults() {
        let material = Material {
            roughness: f32::NAN,
            metallic: f32::NAN,
            ..Material::new("Test", [f32::NAN, 0.5, f32::NAN, 1.0])
        }
        .sanitized();
        let default = Material::default();
        assert_eq!(material.base_color[0], default.base_color[0]);
        assert_eq!(material.base_color[1], 0.5);
        assert_eq!(material.roughness, default.roughness);
        assert_eq!(material.metallic, default.metallic);
    }
}
