//! Steps 5-6: grid, primitives, tap selection and gizmo.
//!
//! Owns the triangle and grid-line pipelines, merged primitive
//! buffers, and the MVP uniform. Depth testing makes nearer
//! faces win; the grid draws without depth writes.

use glam::{Mat4, Quat, Vec3};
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
    outline_count: u32,
    gizmo_count: u32,
    gizmo_pipeline: wgpu::RenderPipeline,
    objects: Vec<SceneObject>,
    selected: Option<usize>,
    scene_dirty: bool,
    gizmo_mode: GizmoMode,
}

/// One selectable primitive: kind, center, half extents.
#[derive(Clone, Copy, PartialEq)]
pub struct SceneObject {
    pub kind: ObjectKind,
    pub center: Vec3,
    pub half: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub tint: [f32; 3],
}

#[derive(Clone, Copy, PartialEq)]
pub enum GizmoMode {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ObjectKind {
    Cube,
    Sphere,
    Cylinder,
    Plane,
    Cone,
    Capsule,
    Torus,
}

/// Gizmo arrow length in meters.
pub const GIZMO_LENGTH: f32 = 0.75;

/// Overlay buffer layout: depth-tested outline first, gizmo after.
/// Writing past the buffer is a wgpu validation error, which aborts
/// the app on release builds, so every part is truncated to its cap.
pub const MAX_OBJECTS: usize = 512;
const OUTLINE_MAX_VERTICES: usize = 1536;
/// Rotate mode is the largest gizmo: 3 rings x CIRCLE_SEGMENTS thick lines.
/// (It used to be 512, which cut the Z ring off: 3 * 32 * 6 = 576.)
const GIZMO_MAX_VERTICES: usize = 3 * CIRCLE_SEGMENTS * VERTS_PER_THICK_LINE;
const OVERLAY_MAX_VERTICES: usize = OUTLINE_MAX_VERTICES + GIZMO_MAX_VERTICES;
const CIRCLE_SEGMENTS: usize = 32;
const OUTLINE_PAD: f32 = 1.0; // exact object size (user rule)
/// Meters per pixel per meter of camera distance.
const PIXEL_PER_UNIT: f32 = 0.0010;
/// Extra strands on each side of a line (2 gives 5 in total).
const STRANDS: i32 = 1;
/// Vertices one thick line emits: (2 * STRANDS + 1) strands, 2 vertices each.
const VERTS_PER_THICK_LINE: usize = (2 * STRANDS as usize + 1) * 2;
/// The outline is pulled this far toward the camera so it
/// never z-fights with the surface it lies on.
const OUTLINE_LIFT: f32 = 0.012;
const OUTLINE_COLOR: [f32; 3] = [1.0, 1.0, 1.0];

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
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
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
        let grid_pipeline = line_pipeline(
            device,
            &layout,
            &shader,
            format,
            "ainsoft grid pipeline",
            wgpu::CompareFunction::LessEqual,
        );
        let gizmo_pipeline = line_pipeline(
            device,
            &layout,
            &shader,
            format,
            "ainsoft gizmo pipeline",
            wgpu::CompareFunction::Always,
        );
        let (_vertices, indices) = build_scene(&starter_objects());
        let index_count = indices.len() as u32;
        let grid_vertices = primitives::grid(10);
        let grid_count = grid_vertices.len() as u32;
        let grid_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ainsoft grid vertices"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        // Capacity for MAX_OBJECTS spheres (largest primitive), so
        // add/duplicate/delete never reallocates GPU buffers.
        let sphere = primitives::sphere(0.5, [1.0; 3]);
        let max_vertices = sphere.vertices.len() * MAX_OBJECTS;
        let max_indices = sphere.indices.len() * MAX_OBJECTS;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ainsoft scene vertices"),
            size: (max_vertices * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ainsoft scene indices"),
            size: (max_indices * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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
            outline_count: 0,
            gizmo_count: 0,
            gizmo_pipeline,
            objects: starter_objects(),
            selected: None,
            scene_dirty: true,
            gizmo_mode: GizmoMode::Move,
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
            let (vertices, indices) = build_scene(&self.objects);
            if !vertices.is_empty() {
                queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));
                queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(&indices));
            }
            self.index_count = indices.len() as u32;
            self.scene_dirty = false;
        }
        let (mut outline, mut gizmo) = self.overlay_vertices(camera.position());
        outline.truncate(OUTLINE_MAX_VERTICES);
        gizmo.truncate(GIZMO_MAX_VERTICES);
        self.outline_count = outline.len() as u32;
        self.gizmo_count = gizmo.len() as u32;
        outline.extend(gizmo);
        if !outline.is_empty() {
            queue.write_buffer(&self.overlay_buffer, 0, bytemuck::cast_slice(&outline));
        }
    }

    /// Replace all objects (editor add/duplicate/delete/visibility).
    pub fn set_objects(&mut self, objects: Vec<SceneObject>) {
        let objects: Vec<_> = objects.into_iter().take(MAX_OBJECTS).collect();
        if objects != self.objects {
            self.objects = objects;
            self.scene_dirty = true;
            if self.selected.is_some_and(|i| i >= self.objects.len()) {
                self.selected = None;
            }
        }
    }

    pub fn select_index(&mut self, index: Option<usize>) {
        self.selected = index.filter(|i| *i < self.objects.len());
    }

    pub fn set_object_center(&mut self, index: usize, center: Vec3) {
        if let Some(object) = self.objects.get_mut(index) {
            if object.center != center && center.is_finite() {
                object.center = center;
                self.scene_dirty = true;
            }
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
            let precise = match object.kind {
                ObjectKind::Sphere => {
                    let to_center = object.center - origin;
                    let along = to_center.dot(dir);
                    along > 0.0 && (to_center - dir * along).length() <= 0.5 * object.scale.x
                }
                _ => true,
            };
            if precise {
                if let Some(distance) = crate::picking::ray_obb(
                    origin,
                    dir,
                    object.center,
                    object.half,
                    object.rotation,
                    object.scale,
                ) {
                    if best.is_none_or(|(_, d)| distance < d) {
                        best = Some((index, distance));
                    }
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
        let threshold = (camera.distance * 0.04).max(0.12);
        match self.gizmo_mode {
            GizmoMode::Rotate => crate::picking::gizmo_ring(
                origin,
                dir,
                center,
                GIZMO_LENGTH,
                (camera.distance * 0.055).max(0.16),
            ),
            GizmoMode::Scale => {
                let rotation = self
                    .selected
                    .and_then(|i| self.objects.get(i))
                    .map(|o| o.rotation)
                    .unwrap_or(Quat::IDENTITY);
                crate::picking::gizmo_axis_dirs(
                    origin,
                    dir,
                    center,
                    GIZMO_LENGTH,
                    threshold,
                    [rotation * Vec3::X, rotation * Vec3::Y, rotation * Vec3::Z],
                )
            }
            GizmoMode::Move => {
                crate::picking::gizmo_axis(origin, dir, center, GIZMO_LENGTH, threshold)
            }
        }
    }

    /// Move the selected object along one axis by meters.
    pub fn move_selected(&mut self, axis: usize, amount: f32) {
        // A NaN/inf amount would permanently corrupt the center and
        // the vertex buffer, leaving an object that cannot be tapped.
        if axis > 2 || !amount.is_finite() {
            return;
        }
        if let Some(object) = self.selected.and_then(|i| self.objects.get_mut(i)) {
            object.center[axis] += amount;
            self.scene_dirty = true;
        }
    }

    pub fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        self.gizmo_mode = mode;
    }

    pub fn rotate_selected(&mut self, axis: usize, radians: f32) {
        if axis > 2 || !radians.is_finite() {
            return;
        }
        if let Some(object) = self.selected.and_then(|i| self.objects.get_mut(i)) {
            // Drag amount arrives in meters; convert gently and
            // clamp per event so one swipe cannot spin many turns.
            let step = radians.clamp(-0.25, 0.25);
            object.rotation =
                (Quat::from_axis_angle(Vec3::AXES[axis], step) * object.rotation).normalize();
            self.scene_dirty = true;
        }
    }

    /// True when a touch at screen pixels lands on the selected object.
    pub fn selected_hit(
        &self,
        camera: &OrbitCamera,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> bool {
        let Some(object) = self.selected.and_then(|i| self.objects.get(i)) else {
            return false;
        };
        let (origin, dir) = crate::picking::screen_ray(camera, x, y, width, height);
        crate::picking::ray_obb(
            origin,
            dir,
            object.center,
            object.half,
            object.rotation,
            object.scale,
        )
        .is_some()
    }

    /// Rotate the selected object by a world-space quaternion.
    pub fn rotate_selected_by(&mut self, delta: Quat) {
        if !delta.is_finite() {
            return;
        }
        if let Some(object) = self.selected.and_then(|i| self.objects.get_mut(i)) {
            object.rotation = (delta * object.rotation).normalize();
            self.scene_dirty = true;
        }
    }

    /// Trackball-style turn from a finger drag on the object: sideways
    /// spins it around world Y, up/down around the camera's right axis.
    pub fn rotate_selected_free(&mut self, camera: &OrbitCamera, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let forward = (camera.target - camera.position()).normalize_or_zero();
        let mut right = forward.cross(Vec3::Y).normalize_or_zero();
        if right == Vec3::ZERO {
            right = Vec3::X;
        }
        let yaw = Quat::from_axis_angle(Vec3::Y, (dx * 0.01).clamp(-0.6, 0.6));
        let pitch = Quat::from_axis_angle(right, (dy * 0.01).clamp(-0.6, 0.6));
        self.rotate_selected_by(pitch * yaw);
    }

    pub fn scale_selected(&mut self, axis: usize, amount: f32) {
        if axis > 2 || !amount.is_finite() {
            return;
        }
        if let Some(object) = self.selected.and_then(|i| self.objects.get_mut(i)) {
            let factor = amount.clamp(-0.5, 0.5).exp();
            object.scale = scaled_along_axis(object.kind, object.scale, axis, factor);
            self.scene_dirty = true;
        }
    }

    pub fn selected_transform(&self) -> Option<(Vec3, Quat, Vec3)> {
        self.selected
            .and_then(|i| self.objects.get(i))
            .map(|o| (o.center, o.rotation, o.scale))
    }

    /// Returns (outline, gizmo). The outline is depth-tested; the
    /// gizmo is drawn on top of everything.
    fn overlay_vertices(&self, eye: Vec3) -> (Vec<Vertex>, Vec<Vertex>) {
        let Some(object) = self.selected.and_then(|i| self.objects.get(i)) else {
            return (Vec::new(), Vec::new());
        };
        let mut outline = Vec::new();
        let c = object.center;
        let h = object.half * object.scale * OUTLINE_PAD;
        let rot = object.rotation;
        let color = OUTLINE_COLOR;
        match object.kind {
            ObjectKind::Cube
            | ObjectKind::Plane
            | ObjectKind::Cone
            | ObjectKind::Capsule
            | ObjectKind::Torus => {
                let corner =
                    |sx: f32, sy: f32, sz: f32| c + rot * Vec3::new(sx * h.x, sy * h.y, sz * h.z);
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
                        &mut outline,
                        corner(a.0, a.1, a.2),
                        corner(b.0, b.1, b.2),
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                }
            }
            ObjectKind::Sphere => {
                // Exact silhouette, non-uniform scale included:
                // unit-sphere tangent circle mapped back to world.
                let radii = (object.half * object.scale).max(Vec3::splat(1e-4));
                let eye_unit = (rot.inverse() * (eye - c)) / radii;
                let d = eye_unit.length();
                if d > 1.02 {
                    let view = eye_unit / d;
                    let ring_center = view / d;
                    let ring_radius = (1.0 - 1.0 / (d * d)).sqrt() * OUTLINE_PAD;
                    let mut u = view.cross(Vec3::Y);
                    if u.length_squared() < 1e-6 {
                        u = view.cross(Vec3::X);
                    }
                    let u = u.normalize_or_zero();
                    let v = view.cross(u).normalize_or_zero();
                    let to_world = |p: Vec3| rot * (p * radii);
                    push_ellipse(
                        &mut outline,
                        c + to_world(ring_center),
                        to_world(u * ring_radius),
                        to_world(v * ring_radius),
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                }
            }
            ObjectKind::Cylinder => {
                let (x, z) = (rot * (Vec3::X * h.x), rot * (Vec3::Z * h.z));
                let top = c + rot * (Vec3::Y * h.y);
                let bottom = c - rot * (Vec3::Y * h.y);
                push_ellipse(&mut outline, top, x, z, color, eye, OUTLINE_LIFT);
                push_ellipse(&mut outline, bottom, x, z, color, eye, OUTLINE_LIFT);
                // Two side lines at the silhouette, no seam in the middle.
                let local_eye = rot.inverse() * (eye - c);
                // Treat the oval cross-section as a unit circle.
                let flat = Vec3::new(local_eye.x / h.x, 0.0, local_eye.z / h.z);
                let d = flat.length();
                if d > 1.05 {
                    let dir = flat / d;
                    let perp = Vec3::new(-dir.z, 0.0, dir.x);
                    let cos = 1.0 / d;
                    let sin = (1.0 - cos * cos).sqrt();
                    for sign in [1.0, -1.0] {
                        let p = dir * cos + perp * sin * sign;
                        let offset = rot * Vec3::new(p.x * h.x, 0.0, p.z * h.z);
                        push_thick_line(
                            &mut outline,
                            top + offset,
                            bottom + offset,
                            color,
                            eye,
                            OUTLINE_LIFT,
                        );
                    }
                }
            }
            ObjectKind::Plane => {
                let corner = |sx: f32, sz: f32| c + rot * Vec3::new(sx * h.x, 0.0, sz * h.z);
                for (a, b) in [
                    ((-1., -1.), (1., -1.)),
                    ((1., -1.), (1., 1.)),
                    ((1., 1.), (-1., 1.)),
                    ((-1., 1.), (-1., -1.)),
                ] {
                    push_thick_line(
                        &mut outline,
                        corner(a.0, a.1),
                        corner(b.0, b.1),
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                }
            }
            ObjectKind::Cone => {
                let (x, z) = (rot * (Vec3::X * h.x), rot * (Vec3::Z * h.z));
                let bottom = c - rot * (Vec3::Y * h.y);
                let apex = c + rot * (Vec3::Y * h.y);
                push_ellipse(&mut outline, bottom, x, z, color, eye, OUTLINE_LIFT);
                for sign in [1.0, -1.0] {
                    push_thick_line(
                        &mut outline,
                        apex,
                        bottom + x * sign,
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                    push_thick_line(
                        &mut outline,
                        apex,
                        bottom + z * sign,
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                }
            }
            ObjectKind::Capsule => {
                let (x, z) = (rot * (Vec3::X * h.x), rot * (Vec3::Z * h.z));
                let top = c + rot * (Vec3::Y * h.y);
                let bottom = c - rot * (Vec3::Y * h.y);
                push_ellipse(&mut outline, top, x, z, color, eye, OUTLINE_LIFT);
                push_ellipse(&mut outline, bottom, x, z, color, eye, OUTLINE_LIFT);
                for sign in [1.0, -1.0] {
                    push_thick_line(
                        &mut outline,
                        top + x * sign,
                        bottom + x * sign,
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                    push_thick_line(
                        &mut outline,
                        top + z * sign,
                        bottom + z * sign,
                        color,
                        eye,
                        OUTLINE_LIFT,
                    );
                }
            }
            ObjectKind::Torus => {
                let (x, z) = (rot * (Vec3::X * h.x), rot * (Vec3::Z * h.z));
                push_ellipse(&mut outline, c, x, z, color, eye, OUTLINE_LIFT);
                let inner = 0.16 / 0.48;
                push_ellipse(
                    &mut outline,
                    c,
                    x * inner,
                    z * inner,
                    color,
                    eye,
                    OUTLINE_LIFT,
                );
            }
        }
        // Gizmo by tool: arrows (move), rings (rotate), cube tips (scale).
        let mut gizmo = Vec::new();
        let axis_colors = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.2, 1.0]];
        for (axis, arrow_color) in axis_colors.iter().enumerate() {
            let arrow_color = *arrow_color;
            let dir = if self.gizmo_mode == GizmoMode::Scale {
                object.rotation * Vec3::AXES[axis]
            } else {
                Vec3::AXES[axis]
            };
            let tip = c + dir * GIZMO_LENGTH;
            match self.gizmo_mode {
                GizmoMode::Rotate => {
                    let u = Vec3::AXES[(axis + 1) % 3] * GIZMO_LENGTH;
                    let v = Vec3::AXES[(axis + 2) % 3] * GIZMO_LENGTH;
                    push_ellipse(&mut gizmo, c, u, v, arrow_color, eye, 0.0);
                }
                GizmoMode::Move => {
                    push_thick_line(&mut gizmo, c, tip, arrow_color, eye, 0.0);
                    for side in [Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]] {
                        for sign in [1.0, -1.0] {
                            let base = tip - Vec3::AXES[axis] * 0.18 + side * sign * 0.07;
                            push_thick_line(&mut gizmo, tip, base, arrow_color, eye, 0.0);
                        }
                    }
                }
                GizmoMode::Scale => {
                    push_thick_line(&mut gizmo, c, tip, arrow_color, eye, 0.0);
                    // Box handle at the end point.
                    let h = 0.07;
                    let corners: Vec<Vec3> = (0..8)
                        .map(|i| {
                            tip + Vec3::new(
                                if i & 1 == 0 { -h } else { h },
                                if i & 2 == 0 { -h } else { h },
                                if i & 4 == 0 { -h } else { h },
                            )
                        })
                        .collect();
                    for (a, b) in [
                        (0, 1),
                        (1, 3),
                        (3, 2),
                        (2, 0),
                        (4, 5),
                        (5, 7),
                        (7, 6),
                        (6, 4),
                        (0, 4),
                        (1, 5),
                        (2, 6),
                        (3, 7),
                    ] {
                        push_thick_line(&mut gizmo, corners[a], corners[b], arrow_color, eye, 0.0);
                    }
                }
            }
        }
        (outline, gizmo)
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
        let total = self.outline_count + self.gizmo_count;
        if total > 0 {
            pass.set_vertex_buffer(0, self.overlay_buffer.slice(..));
            pass.draw(0..self.outline_count, 0..1);
            pass.set_pipeline(&self.gizmo_pipeline);
            pass.draw(self.outline_count..total, 0..1);
        }
    }
}

/// Scale after dragging one gizmo axis by `factor`, keeping the shape
/// invariants the scene format and the physics colliders rely on
/// (`Scene::validate`, Inspector): a sphere stays uniform, a cylinder
/// keeps X == Z. Without this, the Scale gizmo could turn a sphere into
/// a flat disc while its collider (a ball) stayed round.
pub fn scaled_along_axis(kind: ObjectKind, scale: Vec3, axis: usize, factor: f32) -> Vec3 {
    let grown = (scale[axis] * factor).clamp(0.1, 10.0);
    match kind {
        ObjectKind::Sphere => Vec3::splat(grown),
        ObjectKind::Cylinder if axis != 1 => Vec3::new(grown, scale.y, grown),
        _ => {
            let mut out = scale;
            out[axis] = grown;
            out
        }
    }
}

fn starter_objects() -> Vec<SceneObject> {
    vec![
        SceneObject {
            kind: ObjectKind::Cube,
            center: Vec3::new(0.0, 0.5, 0.0),
            half: Vec3::splat(0.5),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            tint: [1.0, 1.0, 1.0],
        },
        SceneObject {
            kind: ObjectKind::Sphere,
            center: Vec3::new(1.7, 0.5, 0.0),
            half: Vec3::splat(0.5),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            tint: [1.0, 1.0, 1.0],
        },
        SceneObject {
            kind: ObjectKind::Cylinder,
            center: Vec3::new(-1.7, 0.5, 0.0),
            half: Vec3::new(0.4, 0.5, 0.4),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            tint: [1.0, 1.0, 1.0],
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
            ObjectKind::Sphere => primitives::sphere(0.5, [1.0, 1.0, 1.0]),
            ObjectKind::Cylinder => primitives::cylinder(0.4, 1.0, [1.0, 1.0, 1.0]),
            ObjectKind::Plane => primitives::plane(1.0, [1.0, 1.0, 1.0]),
            ObjectKind::Cone => primitives::cone([1.0, 1.0, 1.0]),
            ObjectKind::Capsule => primitives::capsule([1.0, 1.0, 1.0]),
            ObjectKind::Torus => primitives::torus([1.0, 1.0, 1.0]),
        };
        let base = vertices.len() as u32;
        for vertex in mesh.vertices {
            vertices.push(Vertex {
                position: (object.center
                    + object.rotation * (Vec3::from_array(vertex.position) * object.scale))
                    .to_array(),
                // Material base color replaces the mesh color, so
                // white really is white; shading gives the 3D look.
                color: object.tint,
                normal: (object.rotation * (Vec3::from_array(vertex.normal) / object.scale))
                    .normalize_or_zero()
                    .to_array(),
            });
        }
        indices.extend(mesh.indices.iter().map(|i| i + base));
    }
    (vertices, indices)
}

fn push_line(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, color: [f32; 3]) {
    // Normal toward the light: lines stay full bright, unshaded.
    out.push(Vertex {
        position: a.into(),
        color,
        normal: [0.45, 0.8, 0.35],
    });
    out.push(Vertex {
        position: b.into(),
        color,
        normal: [0.45, 0.8, 0.35],
    });
}

/// A line drawn as several parallel strands, offset sideways relative
/// to the camera, so it looks a few pixels thick at any zoom.
fn push_thick_line(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, color: [f32; 3], eye: Vec3, lift: f32) {
    let a = a + (eye - a).normalize_or_zero() * lift;
    let b = b + (eye - b).normalize_or_zero() * lift;
    let to_eye = eye - (a + b) * 0.5;
    let side = (b - a).cross(to_eye).normalize_or_zero();
    let step = side * (to_eye.length() * PIXEL_PER_UNIT);
    for k in -STRANDS..=STRANDS {
        push_line(out, a + step * k as f32, b + step * k as f32, color);
    }
}

/// Ellipse around `center`; `u` and `v` are the two semi-axes.
fn push_ellipse(
    out: &mut Vec<Vertex>,
    center: Vec3,
    u: Vec3,
    v: Vec3,
    color: [f32; 3],
    eye: Vec3,
    lift: f32,
) {
    let point = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / CIRCLE_SEGMENTS as f32;
        center + u * angle.cos() + v * angle.sin()
    };
    for i in 0..CIRCLE_SEGMENTS {
        push_thick_line(out, point(i), point(i + 1), color, eye, lift);
    }
}

fn line_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    label: &str,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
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
            depth_compare: Some(depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gizmo_buffer_fits_three_full_rings() {
        let ring = CIRCLE_SEGMENTS * VERTS_PER_THICK_LINE;
        assert!(GIZMO_MAX_VERTICES >= 3 * ring);
    }

    #[test]
    fn thick_line_vertex_count_matches_constant() {
        let mut out = Vec::new();
        push_thick_line(
            &mut out,
            Vec3::ZERO,
            Vec3::X,
            [1.0; 3],
            Vec3::new(0.0, 2.0, 5.0),
            0.0,
        );
        assert_eq!(out.len(), VERTS_PER_THICK_LINE);
    }

    #[test]
    fn sphere_scale_stays_uniform() {
        let out = scaled_along_axis(ObjectKind::Sphere, Vec3::ONE, 0, 2.0);
        assert_eq!(out, Vec3::splat(2.0));
        let out = scaled_along_axis(ObjectKind::Sphere, Vec3::splat(1.5), 1, 0.5);
        assert_eq!(out, Vec3::splat(0.75));
    }

    #[test]
    fn cylinder_keeps_x_equal_z_but_height_is_free() {
        let out = scaled_along_axis(ObjectKind::Cylinder, Vec3::ONE, 2, 2.0);
        assert_eq!(out, Vec3::new(2.0, 1.0, 2.0));
        let out = scaled_along_axis(ObjectKind::Cylinder, Vec3::ONE, 1, 3.0);
        assert_eq!(out, Vec3::new(1.0, 3.0, 1.0));
    }

    #[test]
    fn cube_scales_one_axis_and_clamps() {
        let out = scaled_along_axis(ObjectKind::Cube, Vec3::ONE, 0, 100.0);
        assert_eq!(out, Vec3::new(10.0, 1.0, 1.0));
        let out = scaled_along_axis(ObjectKind::Cube, Vec3::ONE, 2, 0.0001);
        assert_eq!(out, Vec3::new(1.0, 1.0, 0.1));
    }
}
