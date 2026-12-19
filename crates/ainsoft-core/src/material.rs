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
            base_color: [0.8, 0.8, 0.8, 1.0],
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
    pub fn sanitized(mut self) -> Self {
        for channel in &mut self.base_color {
            *channel = channel.clamp(0.0, 1.0);
        }
        self.roughness = self.roughness.clamp(0.0, 1.0);
        self.metallic = self.metallic.clamp(0.0, 1.0);
        self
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
}
