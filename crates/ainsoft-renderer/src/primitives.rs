//! Primitive meshes and the editor ground grid (Step 5).
//!
//! Each generator returns indexed triangles in meters, centered
//! on origin, with a single flat color. The scene renderer
//! places them; Step 6 selection will address them by node.

use crate::mesh::Vertex;

/// Indexed triangle mesh ready for GPU upload.
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

fn push_quad(mesh: &mut MeshData, corners: [[f32; 3]; 4], color: [f32; 3]) {
    push_quad_normal(mesh, corners, color, [0.0, 1.0, 0.0]);
}

fn push_quad_normal(
    mesh: &mut MeshData,
    corners: [[f32; 3]; 4],
    color: [f32; 3],
    normal: [f32; 3],
) {
    let base = mesh.vertices.len() as u32;
    for position in corners {
        mesh.vertices.push(Vertex {
            position,
            color,
            normal,
        });
    }
    mesh.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Flat ground plane, `size` meters square, facing up.
pub fn plane(size: f32, color: [f32; 3]) -> MeshData {
    let h = size / 2.0;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    push_quad(
        &mut mesh,
        [[-h, 0.0, h], [h, 0.0, h], [h, 0.0, -h], [-h, 0.0, -h]],
        color,
    );
    mesh
}

/// UV sphere. Segments are modest: smooth enough at editor
/// distance, cheap on entry GPUs.
pub fn sphere(radius: f32, color: [f32; 3]) -> MeshData {
    const RINGS: usize = 12;
    const SECTORS: usize = 18;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for ring in 0..=RINGS {
        let phi = std::f32::consts::PI * ring as f32 / RINGS as f32;
        for sector in 0..=SECTORS {
            let theta = 2.0 * std::f32::consts::PI * sector as f32 / SECTORS as f32;
            let normal = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
            mesh.vertices.push(Vertex {
                position: [normal[0] * radius, normal[1] * radius, normal[2] * radius],
                color,
                normal,
            });
        }
    }
    for ring in 0..RINGS {
        for sector in 0..SECTORS {
            let a = (ring * (SECTORS + 1) + sector) as u32;
            let b = a + (SECTORS + 1) as u32;
            mesh.indices
                .extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    mesh
}

/// Cylinder with caps, height along Y.
pub fn cylinder(radius: f32, height: f32, color: [f32; 3]) -> MeshData {
    const SECTORS: usize = 18;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let half = height / 2.0;
    for sector in 0..SECTORS {
        let a0 = 2.0 * std::f32::consts::PI * sector as f32 / SECTORS as f32;
        let a1 = 2.0 * std::f32::consts::PI * (sector + 1) as f32 / SECTORS as f32;
        let (x0, z0) = (radius * a0.cos(), radius * a0.sin());
        let (x1, z1) = (radius * a1.cos(), radius * a1.sin());
        // Side quad, outward facing.
        let mid = (a0 + a1) / 2.0;
        push_quad_normal(
            &mut mesh,
            [
                [x0, -half, z0],
                [x0, half, z0],
                [x1, half, z1],
                [x1, -half, z1],
            ],
            color,
            [mid.cos(), 0.0, mid.sin()],
        );
        // Top and bottom cap triangles.
        let base = mesh.vertices.len() as u32;
        for position in [
            [0.0, half, 0.0],
            [x1, half, z1],
            [x0, half, z0],
            [0.0, -half, 0.0],
            [x0, -half, z0],
            [x1, -half, z1],
        ] {
            mesh.vertices.push(Vertex {
                position,
                color,
                normal: [0.0, if position[1] > 0.0 { 1.0 } else { -1.0 }, 0.0],
            });
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 3, base + 4, base + 5]);
    }
    mesh
}

/// Ground grid line vertices (pairs), 1 m cells. Axis lines are
/// brighter: X red-ish, Z blue-ish, matching editor convention.
pub fn grid(extent: i32) -> Vec<Vertex> {
    let minor = [0.05, 0.06, 0.08];
    let axis_x = [0.45, 0.08, 0.08];
    let axis_z = [0.08, 0.12, 0.45];
    let mut vertices = Vec::new();
    for i in -extent..=extent {
        let f = i as f32;
        let e = extent as f32;
        let color_z = if i == 0 { axis_x } else { minor };
        let color_x = if i == 0 { axis_z } else { minor };
        // Line along X at z = i; line along Z at x = i.
        vertices.push(Vertex {
            position: [-e, 0.0, f],
            color: color_z,
            normal: [0.45, 0.8, 0.35],
        });
        vertices.push(Vertex {
            position: [e, 0.0, f],
            color: color_z,
            normal: [0.45, 0.8, 0.35],
        });
        vertices.push(Vertex {
            position: [f, 0.0, -e],
            color: color_x,
            normal: [0.45, 0.8, 0.35],
        });
        vertices.push(Vertex {
            position: [f, 0.0, e],
            color: color_x,
            normal: [0.45, 0.8, 0.35],
        });
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_have_valid_indices() {
        for mesh in [
            plane(4.0, [0.1; 3]),
            sphere(0.5, [0.1; 3]),
            cylinder(0.4, 1.0, [0.1; 3]),
        ] {
            assert!(!mesh.vertices.is_empty());
            assert_eq!(mesh.indices.len() % 3, 0);
            assert!(mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len()));
        }
    }

    #[test]
    fn sphere_and_cylinder_faces_point_outward() {
        // Back-face culling hides inward-wound triangles, so
        // every face normal must point away from the center.
        for mesh in [sphere(0.5, [0.1; 3]), cylinder(0.4, 1.0, [0.1; 3])] {
            for tri in mesh.indices.chunks(3) {
                let p: Vec<[f32; 3]> = tri
                    .iter()
                    .map(|&i| mesh.vertices[i as usize].position)
                    .collect();
                let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
                let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
                let normal = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let centroid = [
                    (p[0][0] + p[1][0] + p[2][0]) / 3.0,
                    (p[0][1] + p[1][1] + p[2][1]) / 3.0,
                    (p[0][2] + p[1][2] + p[2][2]) / 3.0,
                ];
                let dot =
                    normal[0] * centroid[0] + normal[1] * centroid[1] + normal[2] * centroid[2];
                assert!(dot > -1e-6, "inward face: dot={dot}");
            }
        }
    }

    #[test]
    fn grid_is_line_pairs() {
        assert_eq!(grid(5).len() % 2, 0);
        assert_eq!(grid(5).len(), 11 * 4);
    }
}
