//! Steps 5-6: grid, primitives, tap selection and gizmo.
//!
//! Owns the triangle and grid-line pipelines, merged primitive
//! buffers, and the MVP uniform. Depth testing makes nearer
//! faces win; the grid draws without depth writes.

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::camera::OrbitCamera;
use crate::mesh::{cube_indices, cube_vertices, Vertex};
use crate::primitives::{self, MeshData};

/// Depth format shared by the pipeline and the studio surface.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Draws one unit cube at the origin.
pub struct SceneRenderer {
    pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    grid_buffer: wgpu::Buffer,
    grid_count: u32,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    overlay_buffer: wgpu::Buffer,
    overlay_count: u32,
    objects: Vec<SceneObject>,
    selected: Option<usize>,
    scene_dirty: bool,
}

/// One selectable primitive: kind, center, half extents.
#[derive(Clone, Copy)]
pub struct SceneObject {
    pub kind: ObjectKind,
    pub center: Vec3,
    pub half: Vec3,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ObjectKind {
    Cube,
    Sphere,
    Cylinder,
}

/// Gizmo arrow length in meters.
pub const GIZMO_LENGTH: f32 = 1.0;

/// Overlay buffer capacity; uploads truncate to this so extra
/// gizmo detail can never overflow into a panic-abort.
const OVERLAY_MAX_VERTICES: usize = 512;

impl SceneRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ainsoft scene shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene.wgsl").into()),
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ainsoft scene mvp uniform"),
            size: std::mem::size_of::<Mat4>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ainsoft scene bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ainsoft scene bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ainsoft scene layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ainsoft scene pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ainsoft grid pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let (vertices, indices) = build_scene(&starter_objects());
        let index_count = indices.len() as u32;
        let grid_vertices = primitives::grid(10);
        let grid_count = grid_vertices.len() as u32;
        let grid_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ainsoft grid vertices"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ainsoft scene vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ainsoft scene indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let overlay_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ainsoft selection overlay"),
            size: (OVERLAY_MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            grid_pipeline,
            vertex_buffer,
            index_buffer,
            index_count,
            grid_buffer,
            grid_count,
            uniform_buffer,
            bind_group,
            overlay_buffer,
            overlay_count: 0,
            objects: starter_objects(),
            selected: None,
            scene_dirty: false,
        }
    }

    /// Upload this frame's MVP; rebuild scene/overlay buffers
    /// when selection or positions changed.
    pub fn update(&mut self, queue: &wgpu::Queue, camera: &OrbitCamera, aspect: f32) {
        let mvp = camera.view_projection(aspect);
        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&mvp.to_cols_array()),
        );
        if self.scene_dirty {
            let (vertices, _) = build_scene(&self.objects);
            queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));
            self.scene_dirty = false;
        }
        let mut overlay = self.overlay_vertices(camera.position());
        overlay.truncate(OVERLAY_MAX_VERTICES);
        self.overlay_count = overlay.len() as u32;
        if !overlay.is_empty() {
            queue.write_buffer(&self.overlay_buffer, 0, bytemuck::cast_slice(&overlay));
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn object_center(&self, index: usize) -> Option<Vec3> {
        self.objects.get(index).map(|object| object.center)
    }

    /// Tap at screen pixels: select nearest object or clear.
    pub fn tap(&mut self, camera: &OrbitCamera, x: f32, y: f32, width: f32, height: f32) {
        let (origin, dir) = crate::picking::screen_ray(camera, x, y, width, height);
        let mut best: Option<(usize, f32)> = None;
        for (index, object) in self.objects.iter().enumerate() {
            if let Some(distance) = crate::picking::ray_box(origin, dir, object.center, object.half)
            {
                if best.is_none_or(|(_, d)| distance < d) {
                    best = Some((index, distance));
                }
            }
        }
        self.selected = best.map(|(index, _)| index);
    }

    /// Gizmo axis grabbed by a touch starting at screen pixels.
    pub fn gizmo_grab(
        &self,
        camera: &OrbitCamera,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Option<usize> {
        let center = self.object_center(self.selected?)?;
        let (origin, dir) = crate::picking::screen_ray(camera, x, y, width, height);
        crate::picking::gizmo_axis(origin, dir, center, GIZMO_LENGTH, 0.3)
    }

    /// Move the selected object along one axis by meters.
    pub fn move_selected(&mut self, axis: usize, amount: f32) {
        if axis > 2 || !amount.is_finite() {
            return;
        }
        if let Some(object) = self.selected.and_then(|i| self.objects.get_mut(i)) {
            object.center[axis] += amount;
            self.scene_dirty = true;
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        // MeshData indices are u32; reading them as Uint16 would
        // split each index into two garbage halves.
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        pass.set_pipeline(&self.grid_pipeline);
        pass.set_vertex_buffer(0, self.grid_buffer.slice(..));
        pass.draw(0..self.grid_count, 0..1);
        if self.overlay_count > 0 {
            pass.set_vertex_buffer(0, self.overlay_buffer.slice(..));
            pass.draw(0..self.overlay_count, 0..1);
        }
    }

    fn overlay_vertices(&self, eye: Vec3) -> Vec<Vertex> {
        let Some(object) = self.selected.and_then(|i| self.objects.get(i)) else {
            return Vec::new();
        };
        let mut vertices = Vec::new();
        // Exact object size (user rule), white so it reads
        // against every primitive color.
        let c = object.center;
        let h = object.half;
        let color = OUTLINE_COLOR;
        match object.kind {
            ObjectKind::Cube => {
                let corner =
                    |sx: f32, sy: f32, sz: f32| c + Vec3::new(sx * h.x, sy * h.y, sz * h.z);
                let edges = [
                    ((-1., -1., -1.), (1., -1., -1.)),
                    ((-1., 1., -1.), (1., 1., -1.)),
                    ((-1., -1., 1.), (1., -1., 1.)),
                    ((-1., 1., 1.), (1., 1., 1.)),
                    ((-1., -1., -1.), (-1., 1., -1.)),
                    ((1., -1., -1.), (1., 1., -1.)),
                    ((-1., -1., 1.), (-1., 1., 1.)),
                    ((1., -1., 1.), (1., 1., 1.)),
                    ((-1., -1., -1.), (-1., -1., 1.)),
                    ((1., -1., -1.), (1., -1., 1.)),
                    ((-1., 1., -1.), (-1., 1., 1.)),
                    ((1., 1., -1.), (1., 1., 1.)),
                ];
                for (a, b) in edges {
                    push_thick_line(
                        &mut vertices,
                        corner(a.0, a.1, a.2),
                        corner(b.0, b.1, b.2),
                        color,
                        eye,
                    );
                }
            }
            ObjectKind::Sphere => {
                // One circle facing the camera: the silhouette.
                let view = (eye - c).normalize_or_zero();
                let mut u = view.cross(Vec3::Y);
                if u.length_squared() < 1e-6 {
                    u = view.cross(Vec3::X);
                }
                let u = u.normalize_or_zero();
                let v = view.cross(u).normalize_or_zero();
                push_ellipse(&mut vertices, c, u * h.x, v * h.x, color, eye);
            }
            ObjectKind::Cylinder => {
                let (x, z) = (Vec3::X * h.x, Vec3::Z * h.z);
                let top = c + Vec3::Y * h.y;
                let bottom = c - Vec3::Y * h.y;
                push_ellipse(&mut vertices, top, x, z, color, eye);
                push_ellipse(&mut vertices, bottom, x, z, color, eye);
                for offset in [x, -x, z, -z] {
                    push_thick_line(&mut vertices, top + offset, bottom + offset, color, eye);
                }
            }
        }
        // Gizmo arrows: shaft plus two head ticks per axis.
        let axis_colors = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.2, 1.0]];
        for (axis, arrow_color) in axis_colors.iter().enumerate() {
            let arrow_color = *arrow_color;
            let tip = c + Vec3::AXES[axis] * GIZMO_LENGTH;
            push_thick_line(&mut vertices, c, tip, arrow_color, eye);
            for side in [Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]] {
                for sign in [1.0, -1.0] {
                    let base = tip - Vec3::AXES[axis] * 0.18 + side * sign * 0.07;
                    push_thick_line(&mut vertices, tip, base, arrow_color, eye);
                }
            }
        }
        vertices
    }
}

fn starter_objects() -> Vec<SceneObject> {
    vec![
        SceneObject {
            kind: ObjectKind::Cube,
            center: Vec3::new(0.0, 0.5, 0.0),
            half: Vec3::splat(0.5),
        },
        SceneObject {
            kind: ObjectKind::Sphere,
            center: Vec3::new(1.7, 0.5, 0.0),
            half: Vec3::splat(0.5),
        },
        SceneObject {
            kind: ObjectKind::Cylinder,
            center: Vec3::new(-1.7, 0.5, 0.0),
            half: Vec3::new(0.4, 0.5, 0.4),
        },
    ]
}

fn build_scene(objects: &[SceneObject]) -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for object in objects {
        let mesh = match object.kind {
            ObjectKind::Cube => MeshData {
                vertices: cube_vertices().to_vec(),
                indices: cube_indices().iter().map(|&i| i as u32).collect(),
            },
            ObjectKind::Sphere => primitives::sphere(0.5, [0.0331, 0.1706, 0.8900]),
            ObjectKind::Cylinder => primitives::cylinder(0.4, 1.0, [0.9551, 0.1706, 0.0100]),
        };
        let base = vertices.len() as u32;
        for vertex in mesh.vertices {
            vertices.push(Vertex {
                position: [
                    vertex.position[0] + object.center.x,
                    vertex.position[1] + object.center.y,
                    vertex.position[2] + object.center.z,
                ],
                color: vertex.color,
            });
        }
        indices.extend(mesh.indices.iter().map(|i| i + base));
    }
    (vertices, indices)
}

const CIRCLE_SEGMENTS: usize = 24;
/// World size of one pixel per meter of camera distance.
const PIXEL_PER_UNIT: f32 = 0.0012;
const OUTLINE_COLOR: [f32; 3] = [1.0, 1.0, 1.0];

fn push_line(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, color: [f32; 3]) {
    out.push(Vertex {
        position: a.into(),
        color,
    });
    out.push(Vertex {
        position: b.into(),
        color,
    });
}

/// Line as 3 parallel strands offset camera-sideways,
/// about 3px thick (GPU lines are always 1px).
fn push_thick_line(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, color: [f32; 3], eye: Vec3) {
    let to_eye = eye - (a + b) * 0.5;
    let side = (b - a).cross(to_eye).normalize_or_zero();
    let offset = side * (to_eye.length() * PIXEL_PER_UNIT);
    for k in [-1.0, 0.0, 1.0] {
        push_line(out, a + offset * k, b + offset * k, color);
    }
}

/// Ellipse around `center`; `u` and `v` are the two semi-axes.
fn push_ellipse(out: &mut Vec<Vertex>, center: Vec3, u: Vec3, v: Vec3, color: [f32; 3], eye: Vec3) {
    let point = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / CIRCLE_SEGMENTS as f32;
        center + u * angle.cos() + v * angle.sin()
    };
    for i in 0..CIRCLE_SEGMENTS {
        push_thick_line(out, point(i), point(i + 1), color, eye);
    }
}
