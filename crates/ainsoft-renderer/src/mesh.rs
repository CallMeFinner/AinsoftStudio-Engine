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
    pub normal: [f32; 3],
    /// Gloss, metallic, emission. All zero is a plain matte surface.
    pub surface: [f32; 3],
}

/// Unit cube centered on origin, white; material color and
/// lighting shade it. Each face carries its outward normal.
pub fn cube_vertices() -> [Vertex; 24] {
    let face = |normal: [f32; 3], corners: [[f32; 3]; 4]| {
        corners.map(|position| Vertex {
            surface: [0.0; 3],
            position,
            color: [1.0, 1.0, 1.0],
            normal,
        })
    };
    let h = 0.5;
    let mut vertices = [Vertex {
        surface: [0.0; 3],
        position: [0.0; 3],
        color: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
    }; 24];
    vertices[0..4].copy_from_slice(&face(
        [0.0, 0.0, 1.0],
        [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
    ));
    vertices[4..8].copy_from_slice(&face(
        [0.0, 0.0, -1.0],
        [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
    ));
    vertices[8..12].copy_from_slice(&face(
        [1.0, 0.0, 0.0],
        [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
    ));
    vertices[12..16].copy_from_slice(&face(
        [-1.0, 0.0, 0.0],
        [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
    ));
    vertices[16..20].copy_from_slice(&face(
        [0.0, 1.0, 0.0],
        [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
    ));
    vertices[20..24].copy_from_slice(&face(
        [0.0, -1.0, 0.0],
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
    fn cube_is_white_with_face_normals() {
        for vertex in cube_vertices() {
            assert_eq!(vertex.color, [1.0, 1.0, 1.0]);
            let len = vertex.normal.iter().map(|n| n * n).sum::<f32>().sqrt();
            assert!((len - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn cube_has_24_vertices_and_36_indices() {
        assert_eq!(cube_vertices().len(), 24);
        assert_eq!(cube_indices().len(), 36);
        assert!(cube_indices().iter().all(|&i| (i as usize) < 24));
    }
}
