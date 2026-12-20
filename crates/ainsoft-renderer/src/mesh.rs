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

/// Face colors, authored in sRGB and stored linear: the GPU
/// sRGB-encodes the surface, so linear vertex colors are what
/// make the authored color appear. Values precomputed with the
/// sRGB transfer function, e.g. GREEN = sRGB(0.35, 0.95, 0.25).
const GREEN: [f32; 3] = [0.1005, 0.8900, 0.0509];
const ORANGE: [f32; 3] = [0.9551, 0.1706, 0.0100];
const RED: [f32; 3] = [0.7874, 0.0196, 0.0196];
const BLUE: [f32; 3] = [0.0331, 0.1706, 0.8900];
const YELLOW: [f32; 3] = [0.8900, 0.6921, 0.0509];
const PURPLE: [f32; 3] = [0.3185, 0.1005, 0.7874];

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
    fn face_colors_are_linear_not_srgb() {
        // sRGB 0.95 must darken to roughly 0.89 linear; if this
        // regresses to identity the cube washes out on device.
        assert!((GREEN[1] - 0.89).abs() < 0.02);
        const { assert!(GREEN[1] < 0.95) };
    }

    #[test]
    fn cube_has_24_vertices_and_36_indices() {
        assert_eq!(cube_vertices().len(), 24);
        assert_eq!(cube_indices().len(), 36);
        assert!(cube_indices().iter().all(|&i| (i as usize) < 24));
    }
}
