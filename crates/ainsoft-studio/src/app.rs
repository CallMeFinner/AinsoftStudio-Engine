//! Application state and frame loop.
//!
//! winit owns the window and lifecycle; each redraw request renders
//! one frame (3D viewport + egui overlay) and asks for the next,
//! paced by vsync in `present`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

use ainsoft_renderer::camera::OrbitCamera;
use ainsoft_renderer::scene_renderer::GizmoMode;
use ainsoft_renderer::FpsCounter;
use ainsoft_runtime::controls::{Controls, Press};
use ainsoft_runtime::gpu::Gpu;
use ainsoft_runtime::view::{key_name, scene_objects};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::checker::{self, CheckerInfo};
use crate::editor::{self, EditorState, FrameInfo};

/// The mouse's touch id in the canvas controls.
const MOUSE: u64 = u64::MAX;

pub(crate) struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    /// Modifier keys held on a hardware keyboard (Android only).
    modifiers: ModifiersState,
    fps: FpsCounter,
    last_frame: Instant,
    camera: OrbitCamera,
    editor: EditorState,
    touches: HashMap<u64, (f64, f64)>,
    touch_start: HashMap<u64, ((f64, f64), Instant)>,
    gizmo_drag: Option<(u64, usize)>,
    /// Canvas joystick and buttons during Play.
    controls: Controls,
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
        let mut editor = EditorState::default();
        match data_dir {
            Some(dir) => editor.open_storage(dir),
            None => log::warn!("no writable folder; nothing can be saved"),
        }
        Self {
            window: None,
            gpu: None,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            modifiers: ModifiersState::empty(),
            fps: FpsCounter::new(),
            last_frame: Instant::now(),
            camera: OrbitCamera::starter(),
            editor,
            touches: HashMap::new(),
            touch_start: HashMap::new(),
            gizmo_drag: None,
            controls: Controls::default(),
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

    /// Gives a press to the game's canvas controls. True if they took it.
    fn press_control(&mut self, touch: u64, pos: (f64, f64)) -> bool {
        if self.editor.is_editing() {
            return false;
        }
        let (_, _, width, height) = self.viewport_px;
        let pos = (pos.0 as f32, pos.1 as f32);
        match self
            .controls
            .press(&self.editor.scene, touch, pos, (width, height))
        {
            Press::None => false,
            Press::Button(id) => {
                self.editor.press_button(&id);
                true
            }
            Press::Stick => true,
        }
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

        let Some(frame) = gpu.next_frame(&window) else {
            return;
        };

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
            if editor.show_diagnostics {
                checker::show(ctx, &info);
            }
        });
        if self.editor.is_editing() || !self.editor.viewport_active() {
            self.controls.clear();
        }
        let dt = frame_dt.as_secs_f32().min(0.1);
        for key in self.controls.tick(dt, self.viewport_px.3) {
            self.editor.key_object(key);
        }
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
        let (objects, ids) = scene_objects(&self.editor.scene, self.editor.session(), srgb_surface);
        let selected_index = self
            .editor
            .selected
            .and_then(|id| ids.iter().position(|n| *n == id));
        gpu.scene.set_objects(objects);
        gpu.scene.select_index(selected_index);
        let group = self.editor.targets();
        gpu.scene.set_group(
            ids.iter()
                .enumerate()
                .filter(|(i, id)| Some(*i) != selected_index && group.contains(id))
                .map(|(i, _)| i)
                .collect(),
        );
        // Select only selects: no arrows to show or grab.
        gpu.scene.set_gizmo_visible(
            self.editor.tool != editor::Tool::Select && !self.editor.primary_locked(),
        );
        gpu.scene.set_pivot(self.editor.group_pivot());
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
        // egui-winit's Android clipboard stays inside the app, so hand
        // copied text to the system as well.
        if cfg!(target_os = "android") {
            for command in &full_output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    crate::clipboard::set(&self.egui_ctx, text);
                }
            }
        }
        egui_state.handle_platform_output(&window, full_output.platform_output);

        gpu.draw(
            frame,
            &self.egui_ctx,
            full_output.shapes,
            full_output.textures_delta,
            full_output.pixels_per_point,
            self.viewport_px,
            &self.camera,
        );
    }
}

/// Updates `held` for a modifier key. False for every other key.
fn track_modifier(held: &mut ModifiersState, key: PhysicalKey, pressed: bool) -> bool {
    let PhysicalKey::Code(code) = key else {
        return false;
    };
    let modifier = match code {
        KeyCode::ControlLeft | KeyCode::ControlRight => ModifiersState::CONTROL,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => ModifiersState::SHIFT,
        KeyCode::AltLeft | KeyCode::AltRight => ModifiersState::ALT,
        _ => return false,
    };
    held.set(modifier, pressed);
    true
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
        ainsoft_runtime::audio::stop();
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
        self.modifiers = ModifiersState::empty();
        // Fingers lifted while suspended never send Ended; stale
        // touches would make one finger look like a pinch.
        self.touches.clear();
        self.touch_start.clear();
        self.gizmo_drag = None;
        self.controls.clear();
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
            // winit's Android backend never reports Ctrl or Shift, which
            // leaves a hardware keyboard without any shortcuts.
            if cfg!(target_os = "android") {
                match &event {
                    WindowEvent::KeyboardInput { event: key, .. } => {
                        let pressed = key.state == ElementState::Pressed;
                        if track_modifier(&mut self.modifiers, key.physical_key, pressed) {
                            let changed = WindowEvent::ModifiersChanged(self.modifiers.into());
                            let _ = state.on_window_event(&window, &changed);
                        } else if pressed
                            && self.modifiers.control_key()
                            && key.physical_key == PhysicalKey::Code(KeyCode::KeyV)
                        {
                            state.set_clipboard_text(crate::clipboard::get(&self.egui_ctx));
                        }
                    }
                    // A key released elsewhere must not stay held.
                    WindowEvent::Focused(false) => {
                        self.modifiers = ModifiersState::empty();
                        let changed = WindowEvent::ModifiersChanged(self.modifiers.into());
                        let _ = state.on_window_event(&window, &changed);
                    }
                    _ => {}
                }
            }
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
                        if self.press_control(touch.id, pos) {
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
                        if self.controls.moved(touch.id, (pos.0 as f32, pos.1 as f32)) {
                            return;
                        }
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
                        self.controls.release(touch.id);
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
                        let pos = (cx - f64::from(vx), cy - f64::from(vy));
                        let free = inside
                            && self.editor.viewport_active()
                            && !self.over_ui()
                            && !self.press_control(MOUSE, pos);
                        free.then_some(self.cursor)
                    }
                    ElementState::Released => {
                        self.controls.release(MOUSE);
                        None
                    }
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                let (vx, vy, ..) = self.viewport_px;
                self.controls
                    .moved(MOUSE, (position.x as f32 - vx, position.y as f32 - vy));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_is_held_between_press_and_release() {
        let mut held = ModifiersState::empty();
        let ctrl = PhysicalKey::Code(KeyCode::ControlLeft);
        assert!(track_modifier(&mut held, ctrl, true));
        assert!(held.control_key());
        let v = PhysicalKey::Code(KeyCode::KeyV);
        assert!(!track_modifier(&mut held, v, true));
        assert!(track_modifier(&mut held, ctrl, false));
        assert!(held.is_empty());
    }
}
