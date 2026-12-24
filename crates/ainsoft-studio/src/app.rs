//! Application state and frame loop.
//!
//! winit owns the window and lifecycle; each redraw request renders
//! one frame (3D viewport + egui overlay) and asks for the next,
//! paced by vsync in `present`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ainsoft_renderer::camera::OrbitCamera;
use ainsoft_renderer::scene_renderer::{GizmoMode, ObjectKind, SceneObject};
use ainsoft_renderer::FpsCounter;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::checker::{self, CheckerInfo};
use crate::editor::{self, EditorState, FrameInfo};
use crate::gpu::{Gpu, CLEAR_COLOR};

pub(crate) struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    fps: FpsCounter,
    last_frame: Instant,
    camera: OrbitCamera,
    editor: EditorState,
    touches: HashMap<u64, (f64, f64)>,
    touch_start: HashMap<u64, ((f64, f64), Instant)>,
    gizmo_drag: Option<(u64, usize)>,
    /// Touch that is spinning the selected object directly (Rotate tool).
    free_drag: Option<u64>,
    pinch_distance: Option<f64>,
    mouse_drag: Option<(f64, f64)>,
    cursor: (f64, f64),
    /// Editor node ids in renderer object order (tap mapping).
    object_ids: Vec<ainsoft_core::NodeId>,
    /// 3D viewport in physical pixels (x, y, w, h).
    viewport_px: (f32, f32, f32, f32),
}

impl Default for App {
    fn default() -> Self {
        Self::new(None)
    }
}

impl App {
    /// `data_dir` is the app's writable folder; worlds are stored in it.
    pub(crate) fn new(data_dir: Option<PathBuf>) -> Self {
        Self::with_pack(data_dir, None)
    }

    pub(crate) fn with_pack(data_dir: Option<PathBuf>, pack: Option<Vec<u8>>) -> Self {
        // Exported game: boot straight into Play, no editor storage.
        if let Some(bytes) = &pack {
            let game = EditorState::from_pack(bytes, data_dir)
                .unwrap_or_else(|error| EditorState::broken_game(&error));
            return Self::build(game);
        }
        let mut editor = EditorState::default();
        match data_dir {
            Some(dir) => editor.open_storage(dir),
            None => log::warn!("no writable folder; nothing can be saved"),
        }
        Self::build(editor)
    }

    fn build(editor: EditorState) -> Self {
        Self {
            window: None,
            gpu: None,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            fps: FpsCounter::new(),
            last_frame: Instant::now(),
            camera: OrbitCamera::starter(),
            editor,
            touches: HashMap::new(),
            touch_start: HashMap::new(),
            gizmo_drag: None,
            free_drag: None,
            pinch_distance: None,
            mouse_drag: None,
            cursor: (0.0, 0.0),
            object_ids: Vec::new(),
            viewport_px: (0.0, 0.0, 1.0, 1.0),
        }
    }
}

impl App {
    /// True when the mouse is over a panel, popup or floating bar.
    fn over_ui(&self) -> bool {
        let ppp = self.egui_ctx.pixels_per_point();
        let point = egui::pos2(self.cursor.0 as f32 / ppp, self.cursor.1 as f32 / ppp);
        let (vx, vy, vw, vh) = self.viewport_px;
        let (x, y) = (self.cursor.0 as f32, self.cursor.1 as f32);
        x < vx
            || y < vy
            || x > vx + vw
            || y > vy + vh
            || self
                .egui_ctx
                .layer_id_at(point)
                .is_some_and(|layer| layer.order != egui::Order::Background)
            || self.editor.ui_rects.iter().any(|r| r.contains(point))
    }

    fn render(&mut self) {
        let (Some(window), Some(gpu), Some(egui_state)) = (
            self.window.clone(),
            self.gpu.as_mut(),
            self.egui_state.as_mut(),
        ) else {
            return;
        };

        let now = Instant::now();
        let frame_dt = now.duration_since(self.last_frame);
        self.fps.tick(frame_dt);
        self.last_frame = now;

        let window_size = window.inner_size();
        if window_size.width > 0
            && window_size.height > 0
            && (window_size.width != gpu.config.width || window_size.height != gpu.config.height)
        {
            gpu.resize(window_size.width, window_size.height);
        }

        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated => {
                let size = window.inner_size();
                gpu.resize(size.width, size.height);
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                gpu.recreate_surface(window);
                return;
            }
            // Timeout/Occluded/Validation: skip this frame,
            // the loop will ask for another redraw.
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Transparent diagnostics text, bottom-right (Step 6).
        let raw_input = egui_state.take_egui_input(&window);
        let info = CheckerInfo {
            fps: self.fps.fps(),
            frame_ms: self.fps.frame_ms(),
            backend_name: gpu.backend_name.clone(),
            adapter_name: gpu.adapter_name.clone(),
            surface_width: gpu.config.width,
            surface_height: gpu.config.height,
        };
        let frame_info = FrameInfo {
            fps: self.fps.fps(),
            frame_ms: self.fps.frame_ms(),
            backend_name: &gpu.backend_name,
            adapter_name: &gpu.adapter_name,
            surface_px: [gpu.config.width, gpu.config.height],
            native_ppp: window.scale_factor() as f32,
        };
        if let Some((yaw, pitch)) = self.editor.view_request.take() {
            self.camera.yaw = yaw;
            self.camera.pitch = pitch;
        }
        if let Some((center, radius)) = self.editor.focus_request.take() {
            self.camera.focus(center, radius);
        }
        // Capped so a stalled frame cannot throw the camera far away.
        let step = self.editor.fly_input * 6.0 * frame_dt.as_secs_f32().min(0.1);
        self.camera.fly(step);
        self.editor.camera_yaw = self.camera.yaw;
        self.editor.camera_pitch = self.camera.pitch;
        self.editor.gizmo_held = self.gizmo_drag.is_some();
        let editor = &mut self.editor;
        let full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
            let size = editor.viewport_rect.size();
            if size.x > 0.0 && size.y > 0.0 {
                editor.view_proj = self.camera.view_projection(size.x / size.y);
            }
            editor::show(ctx, editor, &frame_info);
            if editor.show_diagnostics && !editor.game {
                checker::show(ctx, &info);
            }
        });
        // Physics runs after the UI pass so a Play press this frame already
        // counts; only `Playing` feeds time in (Pause adds none).
        self.editor.advance_physics(frame_dt.as_secs_f32());
        if !self.editor.viewport_active() {
            // Fingers on the 3D view before the tab changed stop here.
            self.touches.clear();
            self.touch_start.clear();
            self.gizmo_drag = None;
            self.mouse_drag = None;
        }
        if !self.editor.is_editing() {
            // A drag that began before Play must not keep editing.
            self.gizmo_drag = None;
        }
        if std::mem::take(&mut self.editor.save_requested) {
            self.editor.save();
        }
        let srgb_surface = gpu.config.format.is_srgb();
        // Dynamic objects: every visible non-ground node is a
        // renderer object; shape from its stored kind, not its name.
        let mut objects = Vec::new();
        let mut ids = Vec::new();
        for node in self.editor.scene.nodes() {
            if !node.visible
                || matches!(
                    node.kind,
                    ainsoft_core::NodeKind::Ground | ainsoft_core::NodeKind::Group
                )
            {
                continue;
            }
            let kind = match node.kind {
                ainsoft_core::NodeKind::Sphere => ObjectKind::Sphere,
                ainsoft_core::NodeKind::Cylinder => ObjectKind::Cylinder,
                ainsoft_core::NodeKind::Plane => ObjectKind::Plane,
                ainsoft_core::NodeKind::Cone => ObjectKind::Cone,
                ainsoft_core::NodeKind::Capsule => ObjectKind::Capsule,
                ainsoft_core::NodeKind::Torus => ObjectKind::Torus,
                _ => ObjectKind::Cube,
            };
            let half = editor::base_half(node.kind);
            let transform = self.editor.display_transform(node);
            objects.push(SceneObject {
                kind,
                center: transform.position,
                half,
                rotation: transform.rotation,
                scale: transform.scale,
                tint: tint(node.material.base_color, 1.0, srgb_surface),
                surface: [
                    1.0 - node.material.roughness,
                    node.material.metallic,
                    node.material.emission,
                ],
            });
            ids.push(node.id);
        }
        // A game shows no selection outline or gizmo.
        let game = self.editor.game;
        let selected_index = self
            .editor
            .selected
            .filter(|_| !game)
            .and_then(|id| ids.iter().position(|n| *n == id));
        gpu.scene.set_objects(objects);
        gpu.scene.select_index(selected_index);
        let group = if game {
            Vec::new()
        } else {
            self.editor.targets()
        };
        gpu.scene.set_group(
            ids.iter()
                .enumerate()
                .filter(|(i, id)| Some(*i) != selected_index && group.contains(id))
                .map(|(i, _)| i)
                .collect(),
        );
        // Select only selects: no arrows to show or grab.
        gpu.scene.set_gizmo_visible(
            !game && self.editor.tool != editor::Tool::Select && !self.editor.primary_locked(),
        );
        gpu.scene
            .set_pivot(self.editor.group_pivot().filter(|_| !game));
        gpu.scene.set_gizmo_mode(match self.editor.tool {
            editor::Tool::Rotate => GizmoMode::Rotate,
            editor::Tool::Scale => GizmoMode::Scale,
            _ => GizmoMode::Move,
        });
        self.object_ids = ids;
        // Viewport rect: egui points -> physical pixels.
        let rect = self.editor.viewport_rect;
        let ppp = full_output.pixels_per_point;
        self.viewport_px = (
            rect.min.x * ppp,
            rect.min.y * ppp,
            (rect.width() * ppp).max(1.0),
            (rect.height() * ppp).max(1.0),
        );
        egui_state.handle_platform_output(&window, full_output.platform_output);

        let paint_jobs = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [gpu.config.width, gpu.config.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                gpu.egui_renderer
                    .update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ainsoft frame"),
            });
        let user_buffers = gpu.egui_renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &paint_jobs,
            &screen,
        );
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ainsoft clear + overlay"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(CLEAR_COLOR),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &gpu.depth_view,
                        // Depth is never read after this pass, so
                        // discard it: tile-based mobile GPUs then skip
                        // writing it back to memory.
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            // Step 4: cube under the orbit camera, full-screen
            // viewport; egui overlay draws after it.
            let (vx, vy, vw, vh) = self.viewport_px;
            let (sw, sh) = (gpu.config.width as f32, gpu.config.height as f32);
            let vx = vx.clamp(0.0, (sw - 1.0).max(0.0));
            let vy = vy.clamp(0.0, (sh - 1.0).max(0.0));
            let vw = vw.clamp(1.0, (sw - vx).max(1.0));
            let vh = vh.clamp(1.0, (sh - vy).max(1.0));
            pass.set_viewport(vx, vy, vw, vh, 0.0, 1.0);
            pass.set_scissor_rect(vx.max(0.0) as u32, vy.max(0.0) as u32, vw as u32, vh as u32);
            gpu.scene.update(&gpu.queue, &self.camera, vw / vh);
            gpu.scene.draw(&mut pass);
            // egui draws full-screen again.
            pass.set_viewport(
                0.0,
                0.0,
                gpu.config.width as f32,
                gpu.config.height as f32,
                0.0,
                1.0,
            );
            pass.set_scissor_rect(0, 0, gpu.config.width, gpu.config.height);
            gpu.egui_renderer.render(&mut pass, &paint_jobs, &screen);
        }
        gpu.queue.submit(
            user_buffers
                .into_iter()
                .chain(std::iter::once(encoder.finish())),
        );
        gpu.queue.present(frame);

        for id in &full_output.textures_delta.free {
            gpu.egui_renderer.free_texture(id);
        }
    }
}

/// The script name of a key: `a`, `1`, `space`, `up`, `enter`, ...
fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Character(text) => Some(text.to_lowercase()),
        Key::Named(NamedKey::Space) => Some("space".into()),
        Key::Named(NamedKey::Enter) => Some("enter".into()),
        Key::Named(NamedKey::ArrowUp) => Some("up".into()),
        Key::Named(NamedKey::ArrowDown) => Some("down".into()),
        Key::Named(NamedKey::ArrowLeft) => Some("left".into()),
        Key::Named(NamedKey::ArrowRight) => Some("right".into()),
        _ => None,
    }
}

/// Vertex color for a linear material color. An sRGB surface encodes on
/// write; any other surface needs the value encoded here, or the object
/// comes out much darker than its Inspector swatch.
fn tint(base: [f32; 4], shine: f32, srgb_surface: bool) -> [f32; 3] {
    [base[0], base[1], base[2]].map(|channel| {
        let linear = (channel * shine).clamp(0.0, 1.0);
        if srgb_surface {
            linear
        } else if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    })
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attributes = Window::default_attributes().with_title("Ainsoft Studio");
            match event_loop.create_window(attributes) {
                Ok(window) => self.window = Some(Arc::new(window)),
                Err(error) => {
                    log::error!("window creation failed: {error}");
                    event_loop.exit();
                    return;
                }
            }
        }
        if let Some(window) = self.window.clone() {
            if self.egui_state.is_none() {
                self.egui_state = Some(egui_winit::State::new(
                    self.egui_ctx.clone(),
                    egui::ViewportId::ROOT,
                    &window,
                    Some(window.scale_factor() as f32),
                    None,
                    None,
                ));
            }
            if self.gpu.is_none() {
                self.gpu = Gpu::new(window.clone());
                if self.gpu.is_none() {
                    log::error!("GPU initialization failed");
                }
                // Time spent suspended must not count as one huge frame.
                self.last_frame = Instant::now();
            }
            window.request_redraw();
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        crate::audio::stop();
        // A backgrounded app can be killed at any time.
        self.editor.autosave();
        // Android is taking the window; drop the GPU surface so the
        // next resume recreates it cleanly instead of crashing.
        self.gpu = None;
        // egui uploads its font atlas once and never resends it. The
        // next GPU gets a fresh egui renderer with no textures, so the
        // egui context must start over too or the UI renders blank.
        self.egui_ctx = egui::Context::default();
        self.egui_state = None;
        // Fingers lifted while suspended never send Ended; stale
        // touches would make one finger look like a pinch.
        self.touches.clear();
        self.touch_start.clear();
        self.gizmo_drag = None;
        self.pinch_distance = None;
        self.mouse_drag = None;
        self.free_drag = None;
        self.editor.fly_input = ainsoft_core::glam::Vec3::ZERO;
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let (Some(window), Some(state)) = (self.window.clone(), self.egui_state.as_mut()) {
            let _ = state.on_window_event(&window, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                self.editor.autosave();
                event_loop.exit();
            }
            // Hardware keyboard: `on key <name>:` blocks during Play.
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && !self.egui_ctx.egui_wants_keyboard_input() =>
            {
                if let Some(name) = key_name(&event.logical_key) {
                    self.editor.key_object(&name);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::Touch(touch) => {
                let pos = (touch.location.x, touch.location.y);
                let size = self
                    .window
                    .as_ref()
                    .map(|window| window.inner_size())
                    .unwrap_or_default();
                let _ = size;
                let (vx, vy, width, height) = self.viewport_px;
                let pos = (pos.0 - vx as f64, pos.1 - vy as f64);
                match touch.phase {
                    TouchPhase::Started => {
                        // Outside the 3D viewport = panel/bar UI.
                        // egui_wants_pointer_input lags one event, so
                        // test the rect directly or tool taps deselect.
                        if !self.editor.viewport_active()
                            || pos.0 < 0.0
                            || pos.1 < 0.0
                            || pos.0 > width as f64
                            || pos.1 > height as f64
                        {
                            return;
                        }
                        // Floating toolbars sit inside the viewport. Without this,
                        // tapping Delete/Duplicate also deselects the object.
                        let ppp = self.egui_ctx.pixels_per_point();
                        let point = egui::pos2(
                            touch.location.x as f32 / ppp,
                            touch.location.y as f32 / ppp,
                        );
                        // Popups (color picker, menus) float over the view too.
                        let on_popup = self
                            .egui_ctx
                            .layer_id_at(point)
                            .is_some_and(|layer| layer.order != egui::Order::Background);
                        if on_popup || self.editor.ui_rects.iter().any(|r| r.contains(point)) {
                            return;
                        }
                        // The panel resize grab zone reaches into the viewport;
                        // dragging a panel must not also orbit the camera.
                        let edge = f64::from(12.0 * ppp);
                        if (self.editor.show_explorer && pos.0 < edge)
                            || (self.editor.show_inspector && pos.0 > width as f64 - edge)
                        {
                            return;
                        }
                        self.touches.insert(touch.id, pos);
                        self.touch_start.insert(touch.id, (pos, Instant::now()));
                        self.pinch_distance = None;
                        // A pinch must not end as a tap that changes selection.
                        if self.touches.len() > 1 {
                            self.touch_start.clear();
                        }
                        // Grab a gizmo arrow before orbiting.
                        if self.touches.len() == 1 && self.editor.is_editing() {
                            if let Some(gpu) = self.gpu.as_ref() {
                                if let Some(axis) = gpu.scene.gizmo_grab(
                                    &self.camera,
                                    pos.0 as f32,
                                    pos.1 as f32,
                                    width,
                                    height,
                                ) {
                                    self.gizmo_drag = Some((touch.id, axis));
                                    self.editor.begin_drag();
                                }
                                if self.gizmo_drag.is_none()
                                    && !self.editor.fly_mode
                                    && self.editor.tool == editor::Tool::Rotate
                                    && !self.editor.primary_locked()
                                    && gpu.scene.selected_hit(
                                        &self.camera,
                                        pos.0 as f32,
                                        pos.1 as f32,
                                        width,
                                        height,
                                    )
                                {
                                    self.free_drag = Some(touch.id);
                                }
                            }
                        }
                    }
                    TouchPhase::Moved => {
                        // Fingers that began on a panel are never tracked.
                        if !self.touches.contains_key(&touch.id) {
                            return;
                        }
                        if let Some(previous) = self.touches.insert(touch.id, pos) {
                            if let Some((drag_id, axis)) = self.gizmo_drag {
                                if drag_id == touch.id && self.touches.len() == 1 {
                                    let center = self
                                        .gpu
                                        .as_ref()
                                        .and_then(|gpu| {
                                            gpu.scene.pivot().or_else(|| {
                                                gpu.scene
                                                    .selected()
                                                    .and_then(|i| gpu.scene.object_center(i))
                                            })
                                        })
                                        .unwrap_or_default();
                                    let axis_dir = {
                                        let rotation = self
                                            .gpu
                                            .as_ref()
                                            .and_then(|gpu| gpu.scene.selected_transform())
                                            .map(|(_, rotation, _)| rotation)
                                            .unwrap_or(ainsoft_core::glam::Quat::IDENTITY);
                                        let local = ainsoft_core::glam::Vec3::AXES[axis];
                                        if self.editor.tool == editor::Tool::Scale
                                            && self.editor.group_pivot().is_none()
                                        {
                                            rotation * local
                                        } else {
                                            local
                                        }
                                    };
                                    let amount = if self.editor.tool == editor::Tool::Rotate {
                                        ainsoft_renderer::picking::rotate_drag(
                                            &self.camera,
                                            center,
                                            axis,
                                            ainsoft_renderer::scene_renderer::GIZMO_LENGTH,
                                            (pos.0 as f32, pos.1 as f32),
                                            (
                                                (pos.0 - previous.0) as f32,
                                                (pos.1 - previous.1) as f32,
                                            ),
                                            (width, height),
                                        )
                                    } else {
                                        ainsoft_renderer::picking::axis_drag_amount_dir(
                                            &self.camera,
                                            center,
                                            axis_dir,
                                            (
                                                (pos.0 - previous.0) as f32,
                                                (pos.1 - previous.1) as f32,
                                            ),
                                            width,
                                            height,
                                        )
                                    };
                                    let amount = self.editor.snap_amount(axis, amount);
                                    if amount == 0.0 {
                                        return;
                                    }
                                    if self.editor.group_pivot().is_some() {
                                        self.editor.transform_group(axis, amount);
                                        if axis != 1
                                            && matches!(
                                                self.editor.tool,
                                                editor::Tool::Move | editor::Tool::Select
                                            )
                                        {
                                            self.editor.settle_on_surface();
                                        }
                                    } else if let Some(gpu) = self.gpu.as_mut() {
                                        match self.editor.tool {
                                            editor::Tool::Rotate => {
                                                gpu.scene.rotate_selected(axis, amount)
                                            }
                                            editor::Tool::Scale => {
                                                gpu.scene.scale_selected(axis, amount)
                                            }
                                            _ => gpu.scene.move_selected(axis, amount),
                                        }
                                        if let Some((center, rotation, scale)) =
                                            gpu.scene.selected_transform()
                                        {
                                            self.editor.transform_primary(
                                                ainsoft_core::Transform {
                                                    position: ainsoft_core::clamp_position(center),
                                                    rotation,
                                                    scale,
                                                },
                                            );
                                            if axis != 1
                                                && matches!(
                                                    self.editor.tool,
                                                    editor::Tool::Move | editor::Tool::Select
                                                )
                                            {
                                                self.editor.settle_on_surface();
                                            }
                                        }
                                    }
                                }
                            } else if self.free_drag == Some(touch.id) {
                                if let Some(gpu) = self.gpu.as_mut() {
                                    gpu.scene.rotate_selected_free(
                                        &self.camera,
                                        (pos.0 - previous.0) as f32,
                                        (pos.1 - previous.1) as f32,
                                    );
                                    if let Some((center, rotation, scale)) =
                                        gpu.scene.selected_transform()
                                    {
                                        self.editor.transform_primary(ainsoft_core::Transform {
                                            position: center,
                                            rotation,
                                            scale,
                                        });
                                    }
                                }
                            } else if self.touches.len() == 1 {
                                // Deadzone: a tap must not shift the
                                // layout/grid lines before it registers.
                                let moved = self
                                    .touch_start
                                    .get(&touch.id)
                                    .map(|(start, _)| {
                                        ((pos.0 - start.0).powi(2) + (pos.1 - start.1).powi(2))
                                            .sqrt()
                                    })
                                    .unwrap_or(0.0);
                                if moved > 10.0 {
                                    let dx = (pos.0 - previous.0) as f32;
                                    let dy = (pos.1 - previous.1) as f32;
                                    if self.editor.fly_mode {
                                        self.camera.look(dx, dy);
                                    } else {
                                        self.camera.orbit(dx, dy);
                                    }
                                }
                            } else if self.touches.len() == 2 {
                                self.camera.pan(
                                    (pos.0 - previous.0) as f32 * 0.5,
                                    (pos.1 - previous.1) as f32 * 0.5,
                                );
                                let points: Vec<_> = self.touches.values().collect();
                                let distance = ((points[0].0 - points[1].0).powi(2)
                                    + (points[0].1 - points[1].1).powi(2))
                                .sqrt();
                                if let Some(previous_distance) = self.pinch_distance {
                                    if previous_distance > 0.0 {
                                        self.camera.zoom((distance / previous_distance) as f32);
                                    }
                                }
                                self.pinch_distance = Some(distance);
                            }
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        if self.free_drag == Some(touch.id) {
                            self.free_drag = None;
                        }
                        self.touches.remove(&touch.id);
                        self.pinch_distance = None;
                        let was_gizmo = self
                            .gizmo_drag
                            .is_some_and(|(drag_id, _)| drag_id == touch.id);
                        if was_gizmo {
                            self.gizmo_drag = None;
                        }
                        // Short, still touch = tap select.
                        if !was_gizmo && touch.phase == TouchPhase::Ended {
                            if let Some((start, when)) = self.touch_start.remove(&touch.id) {
                                let moved =
                                    ((pos.0 - start.0).powi(2) + (pos.1 - start.1).powi(2)).sqrt();
                                if moved < 24.0 && when.elapsed().as_millis() < 350 {
                                    if let Some(gpu) = self.gpu.as_mut() {
                                        let previous = gpu.scene.selected();
                                        gpu.scene.tap(
                                            &self.camera,
                                            pos.0 as f32,
                                            pos.1 as f32,
                                            width,
                                            height,
                                        );
                                        let tapped = gpu
                                            .scene
                                            .selected()
                                            .and_then(|i| self.object_ids.get(i).copied());
                                        if self.editor.is_editing() {
                                            self.editor.pick(tapped);
                                        } else {
                                            // Play tap = script event, not a
                                            // selection change.
                                            gpu.scene.select_index(previous);
                                            if let Some(name) = tapped
                                                .and_then(|id| self.editor.scene.node(id))
                                                .map(|node| node.name.clone())
                                            {
                                                self.editor.tap_object(&name);
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            self.touch_start.remove(&touch.id);
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_drag = match state {
                    ElementState::Pressed => {
                        let (vx, vy, vw, vh) = self.viewport_px;
                        let (cx, cy) = self.cursor;
                        let inside = cx >= vx as f64
                            && cy >= vy as f64
                            && cx <= (vx + vw) as f64
                            && cy <= (vy + vh) as f64;
                        (inside && self.editor.viewport_active() && !self.over_ui())
                            .then_some(self.cursor)
                    }
                    ElementState::Released => None,
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                if let Some(previous) = self.mouse_drag {
                    let dx = (position.x - previous.0) as f32;
                    let dy = (position.y - previous.1) as f32;
                    if self.editor.fly_mode {
                        self.camera.look(dx, dy);
                    } else {
                        self.camera.orbit(dx, dy);
                    }
                }
                if self.mouse_drag.is_some() {
                    self.mouse_drag = Some((position.x, position.y));
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.editor.viewport_active() && !self.over_ui() =>
            {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32 * 0.01,
                };
                self.camera.zoom(1.0 + lines * 0.1);
            }
            // No GPU means suspended (or init failed): stop the loop
            // instead of spinning the CPU. `resumed` restarts it.
            WindowEvent::RedrawRequested if self.gpu.is_some() => {
                self.render();
                // Continuous redraw: this is the frame loop. Vsync
                // in present() paces it to the display refresh.
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}
