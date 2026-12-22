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
    // Back face so the plane is visible from below too
    // (the pipeline culls back faces).
    push_quad_normal(
        &mut mesh,
        [[-h, 0.0, -h], [h, 0.0, -h], [h, 0.0, h], [-h, 0.0, h]],
        color,
        [0.0, -1.0, 0.0],
    );
    mesh
}

/// UV sphere. 24 x 36 gives a round silhouette and is still
/// under 1,000 vertices, cheap on entry GPUs.
pub fn sphere(radius: f32, color: [f32; 3]) -> MeshData {
    const RINGS: usize = 18;
    const SECTORS: usize = 28;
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
            // At the poles one triangle of each pair has zero area.
            if ring != 0 {
                mesh.indices.extend_from_slice(&[a, a + 1, b]);
            }
            if ring != RINGS - 1 {
                mesh.indices.extend_from_slice(&[a + 1, b + 1, b]);
            }
        }
    }
    mesh
}

/// Cylinder with caps, height along Y. Side normals are radial
/// per vertex (smooth shading); caps keep their own vertices so
/// the rim stays sharp.
pub fn cylinder(radius: f32, height: f32, color: [f32; 3]) -> MeshData {
    const SECTORS: usize = 28;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let half = height / 2.0;
    let rim: Vec<(f32, f32)> = (0..=SECTORS)
        .map(|sector| {
            let a = 2.0 * std::f32::consts::PI * sector as f32 / SECTORS as f32;
            (a.cos(), a.sin())
        })
        .collect();

    // Side: a bottom and top vertex at each rim point.
    for &(c, s) in &rim {
        for y in [-half, half] {
            mesh.vertices.push(Vertex {
                position: [radius * c, y, radius * s],
                color,
                normal: [c, 0.0, s],
            });
        }
    }
    for sector in 0..SECTORS as u32 {
        let a = sector * 2;
        mesh.indices
            .extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
    }

    // Caps: a center vertex followed by its own rim.
    for (y, up) in [(half, 1.0), (-half, -1.0)] {
        let center = mesh.vertices.len() as u32;
        let normal = [0.0, up, 0.0];
        mesh.vertices.push(Vertex {
            position: [0.0, y, 0.0],
            color,
            normal,
        });
        for &(c, s) in &rim {
            mesh.vertices.push(Vertex {
                position: [radius * c, y, radius * s],
                color,
                normal,
            });
        }
        for sector in 0..SECTORS as u32 {
            let p0 = center + 1 + sector;
            let p1 = p0 + 1;
            // Winding flips between top and bottom.
            let tri = if up > 0.0 {
                [center, p1, p0]
            } else {
                [center, p0, p1]
            };
            mesh.indices.extend_from_slice(&tri);
        }
    }
    mesh
}

/// Cone, apex up, base radius 0.4, height 1.
pub fn cone(color: [f32; 3]) -> MeshData {
    const SECTORS: usize = 28;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for sector in 0..=SECTORS {
        let a = 2.0 * std::f32::consts::PI * sector as f32 / SECTORS as f32;
        let (c, s) = (a.cos(), a.sin());
        mesh.vertices.push(Vertex {
            position: [0.4 * c, -0.5, 0.4 * s],
            color,
            normal: [c, 0.4, s],
        });
        mesh.vertices.push(Vertex {
            position: [0.0, 0.5, 0.0],
            color,
            normal: [c, 0.4, s],
        });
    }
    for sector in 0..SECTORS as u32 {
        let a = sector * 2;
        mesh.indices.extend_from_slice(&[a, a + 2, a + 1]);
    }
    mesh
}

/// Capsule approximated by a stretched sphere profile.
pub fn capsule(color: [f32; 3]) -> MeshData {
    let mut mesh = sphere(0.35, color);
    for v in &mut mesh.vertices {
        v.position[1] = v.position[1] * 1.4 + v.position[1].signum() * 0.15;
    }
    mesh
}

/// Torus in the XZ plane.
pub fn torus(color: [f32; 3]) -> MeshData {
    const RINGS: usize = 20;
    const SECTORS: usize = 12;
    let mut mesh = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for ring in 0..=RINGS {
        let u = 2.0 * std::f32::consts::PI * ring as f32 / RINGS as f32;
        for sector in 0..=SECTORS {
            let v = 2.0 * std::f32::consts::PI * sector as f32 / SECTORS as f32;
            let r = 0.32 + 0.16 * v.cos();
            let normal = [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()];
            mesh.vertices.push(Vertex {
                position: [r * u.cos(), 0.16 * v.sin(), r * u.sin()],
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
                .extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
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
