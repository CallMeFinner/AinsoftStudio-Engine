//! Mesh geometry: vertices and indices the GPU draws.
//!
//! A cube is 12 triangles. Each face gets its own 4 vertices
//! (24 total) so every face can carry one flat color.

/// One vertex: position in meters, then face color.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

const GREEN: [f32; 3] = [0.35, 0.95, 0.25];
const ORANGE: [f32; 3] = [0.98, 0.45, 0.10];
const RED: [f32; 3] = [0.90, 0.15, 0.15];
const BLUE: [f32; 3] = [0.20, 0.45, 0.95];
const YELLOW: [f32; 3] = [0.95, 0.85, 0.25];
const PURPLE: [f32; 3] = [0.60, 0.35, 0.90];

/// Unit cube centered on origin, one color per face:
/// +Z green, -Z orange, +X red, -X blue, +Y yellow, -Y purple.
pub fn cube_vertices() -> [Vertex; 24] {
    let face = |color: [f32; 3], corners: [[f32; 3]; 4]| {
        corners.map(|position| Vertex { position, color })
    };
    let h = 0.5;
    let mut vertices = [Vertex {
        position: [0.0; 3],
        color: [0.0; 3],
    }; 24];
    vertices[0..4].copy_from_slice(&face(
        GREEN,
        [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
    ));
    vertices[4..8].copy_from_slice(&face(
        ORANGE,
        [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
    ));
    vertices[8..12].copy_from_slice(&face(RED, [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]]));
    vertices[12..16].copy_from_slice(&face(
        BLUE,
        [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
    ));
    vertices[16..20].copy_from_slice(&face(
        YELLOW,
        [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
    ));
    vertices[20..24].copy_from_slice(&face(
        PURPLE,
        [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
    ));
    vertices
}

/// Two triangles per face, counter-clockwise seen from outside.
pub fn cube_indices() -> [u16; 36] {
    let mut indices = [0u16; 36];
    for face in 0..6u16 {
        let base = face * 4;
        let slot = (face as usize) * 6;
        indices[slot..slot + 6].copy_from_slice(&[
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
    }
    indices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_has_24_vertices_and_36_indices() {
        assert_eq!(cube_vertices().len(), 24);
        assert_eq!(cube_indices().len(), 36);
        assert!(cube_indices().iter().all(|&i| (i as usize) < 24));
    }
}
