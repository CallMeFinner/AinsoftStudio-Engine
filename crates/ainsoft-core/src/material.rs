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
    /// Self-lit strength. Absent in older scene files.
    #[serde(default)]
    pub emission: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            base_color: [0.91, 0.91, 0.91, 1.0],
            roughness: 0.8,
            metallic: 0.0,
            emission: 0.0,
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
        self.emission = unit_or(self.emission, default.emission);
        self
    }

    /// The built-in library, as (category, material).
    pub fn presets() -> Vec<(&'static str, Self)> {
        // name, linear rgb, roughness, metallic, emission
        type Row = (&'static str, &'static str, [f32; 3], f32, f32, f32);
        const TABLE: [Row; 18] = [
            ("Basic", "Default", [0.91, 0.91, 0.91], 0.8, 0.0, 0.0),
            ("Basic", "Matte", [0.35, 0.35, 0.36], 1.0, 0.0, 0.0),
            ("Basic", "Plastic", [0.8, 0.05, 0.04], 0.3, 0.0, 0.0),
            ("Basic", "Rubber", [0.02, 0.02, 0.022], 0.95, 0.0, 0.0),
            ("Basic", "Ceramic", [0.82, 0.8, 0.74], 0.1, 0.0, 0.0),
            ("Basic", "Car paint", [0.02, 0.09, 0.45], 0.08, 0.3, 0.0),
            ("Metal", "Gold", [1.0, 0.71, 0.29], 0.25, 1.0, 0.0),
            ("Metal", "Silver", [0.95, 0.93, 0.88], 0.2, 1.0, 0.0),
            ("Metal", "Chrome", [0.55, 0.56, 0.55], 0.02, 1.0, 0.0),
            ("Metal", "Copper", [0.95, 0.64, 0.54], 0.3, 1.0, 0.0),
            ("Metal", "Iron", [0.56, 0.57, 0.58], 0.6, 1.0, 0.0),
            ("Nature", "Wood", [0.23, 0.11, 0.04], 0.7, 0.0, 0.0),
            ("Nature", "Grass", [0.08, 0.25, 0.04], 0.9, 0.0, 0.0),
            ("Nature", "Sand", [0.6, 0.45, 0.23], 1.0, 0.0, 0.0),
            ("Nature", "Concrete", [0.25, 0.25, 0.23], 0.9, 0.0, 0.0),
            ("Glow", "Neon blue", [0.02, 0.35, 1.0], 0.5, 0.0, 0.9),
            ("Glow", "Neon pink", [1.0, 0.04, 0.35], 0.5, 0.0, 0.9),
            ("Glow", "Lava", [1.0, 0.16, 0.01], 0.8, 0.0, 0.7),
        ];
        TABLE
            .iter()
            .map(
                |&(category, name, [r, g, b], roughness, metallic, emission)| {
                    let material = Self {
                        roughness,
                        metallic,
                        emission,
                        ..Self::new(name, [r, g, b, 1.0])
                    };
                    (category, material)
                },
            )
            .collect()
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
