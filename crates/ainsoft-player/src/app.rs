//! Window, frame loop and input of a running game.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use ainsoft_core::NodeId;
use ainsoft_renderer::camera::OrbitCamera;
use ainsoft_runtime::controls::{Controls, Press};
use ainsoft_runtime::gpu::Gpu;
use ainsoft_runtime::view::{key_name, scene_objects};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::game::Game;

/// The mouse's touch id in the canvas controls.
const MOUSE: u64 = u64::MAX;

pub(crate) struct App {
    game: Game,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    last_frame: Instant,
    camera: OrbitCamera,
    touches: HashMap<u64, (f64, f64)>,
    touch_start: HashMap<u64, ((f64, f64), Instant)>,
    pinch_distance: Option<f64>,
    mouse_drag: Option<(f64, f64)>,
    cursor: (f64, f64),
    /// Node ids in renderer object order (tap mapping).
    object_ids: Vec<NodeId>,
    /// HUD button areas, in egui points.
    ui_rects: Vec<egui::Rect>,
    /// Canvas joystick and buttons.
    controls: Controls,
    /// 3D viewport in physical pixels (x, y, w, h).
    viewport_px: (f32, f32, f32, f32),
}

impl App {
    pub(crate) fn new(game: Game) -> Self {
        Self {
            game,
            window: None,
            gpu: None,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            last_frame: Instant::now(),
            camera: OrbitCamera::starter(),
            touches: HashMap::new(),
            touch_start: HashMap::new(),
            pinch_distance: None,
            mouse_drag: None,
            cursor: (0.0, 0.0),
            object_ids: Vec::new(),
            ui_rects: Vec::new(),
            controls: Controls::default(),
            viewport_px: (0.0, 0.0, 1.0, 1.0),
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
        self.last_frame = now;
        let Some(frame) = gpu.next_frame(&window) else {
            return;
        };

        let raw_input = egui_state.take_egui_input(&window);
        let surface_px = [gpu.config.width, gpu.config.height];
        let native_ppp = window.scale_factor() as f32;
        let (game, camera, ui_rects) = (&mut self.game, &self.camera, &mut self.ui_rects);
        let mut view = egui::Rect::NOTHING;
        let output = self.egui_ctx.run_pass(raw_input, |ctx| {
            view = game.show(
                ctx,
                surface_px,
                native_ppp,
                |aspect| camera.view_projection(aspect),
                ui_rects,
            );
        });
        let dt = frame_dt.as_secs_f32().min(0.1);
        for key in self.controls.tick(dt, self.viewport_px.3) {
            self.game.key(key);
        }
        self.game.advance(frame_dt.as_secs_f32());

        let srgb_surface = gpu.config.format.is_srgb();
        let (objects, ids) = scene_objects(&self.game.scene, self.game.play.as_ref(), srgb_surface);
        self.object_ids = ids;
        // A game shows no selection outline or gizmo.
        gpu.scene.set_objects(objects);
        gpu.scene.select_index(None);
        gpu.scene.set_group(Vec::new());
        gpu.scene.set_gizmo_visible(false);
        gpu.scene.set_pivot(None);

        let ppp = output.pixels_per_point;
        self.viewport_px = (
            view.min.x * ppp,
            view.min.y * ppp,
            (view.width() * ppp).max(1.0),
            (view.height() * ppp).max(1.0),
        );
        egui_state.handle_platform_output(&window, output.platform_output);
        gpu.draw(
            frame,
            &self.egui_ctx,
            output.shapes,
            output.textures_delta,
            ppp,
            self.viewport_px,
            &self.camera,
        );
    }

    /// True when a point (physical pixels) is on a HUD button.
    fn on_button(&self, x: f64, y: f64) -> bool {
        let ppp = self.egui_ctx.pixels_per_point();
        let point = egui::pos2(x as f32 / ppp, y as f32 / ppp);
        self.ui_rects.iter().any(|r| r.contains(point))
    }

    /// Gives a press to the canvas controls. True if they took it.
    fn press_control(&mut self, touch: u64, pos: (f64, f64)) -> bool {
        let (_, _, width, height) = self.viewport_px;
        let pos = (pos.0 as f32, pos.1 as f32);
        match self
            .controls
            .press(&self.game.scene, touch, pos, (width, height))
        {
            Press::None => false,
            Press::Button(id) => {
                self.game.button(&id);
                true
            }
            Press::Stick => true,
        }
    }

    /// Runs `on tap` for the object under a viewport point.
    fn tap(&mut self, x: f64, y: f64) {
        let (_, _, width, height) = self.viewport_px;
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        gpu.scene
            .tap(&self.camera, x as f32, y as f32, width, height);
        let tapped = gpu
            .scene
            .selected()
            .and_then(|i| self.object_ids.get(i).copied());
        gpu.scene.select_index(None);
        if let Some(id) = tapped {
            self.game.tap(id);
        }
    }

    /// One finger orbits, two pan and pinch, a short still touch taps.
    fn touch(&mut self, touch: Touch) {
        let (vx, vy, width, height) = self.viewport_px;
        let pos = (
            touch.location.x - f64::from(vx),
            touch.location.y - f64::from(vy),
        );
        match touch.phase {
            TouchPhase::Started => {
                let outside = pos.0 < 0.0
                    || pos.1 < 0.0
                    || pos.0 > f64::from(width)
                    || pos.1 > f64::from(height);
                if outside
                    || self.on_button(touch.location.x, touch.location.y)
                    || self.press_control(touch.id, pos)
                {
                    return;
                }
                self.touches.insert(touch.id, pos);
                self.touch_start.insert(touch.id, (pos, Instant::now()));
                self.pinch_distance = None;
                // A pinch must not end as a tap.
                if self.touches.len() > 1 {
                    self.touch_start.clear();
                }
            }
            TouchPhase::Moved => {
                if self.controls.moved(touch.id, (pos.0 as f32, pos.1 as f32)) {
                    return;
                }
                if !self.touches.contains_key(&touch.id) {
                    return;
                }
                let Some(previous) = self.touches.insert(touch.id, pos) else {
                    return;
                };
                let (dx, dy) = ((pos.0 - previous.0) as f32, (pos.1 - previous.1) as f32);
                if self.touches.len() == 1 {
                    // Deadzone: a tap must not move the camera.
                    let moved = self
                        .touch_start
                        .get(&touch.id)
                        .map_or(0.0, |(start, _)| (pos.0 - start.0).hypot(pos.1 - start.1));
                    if moved > 10.0 {
                        self.camera.orbit(dx, dy);
                    }
                } else if self.touches.len() == 2 {
                    self.camera.pan(dx * 0.5, dy * 0.5);
                    let points: Vec<_> = self.touches.values().collect();
                    let distance = (points[0].0 - points[1].0).hypot(points[0].1 - points[1].1);
                    if let Some(previous) = self.pinch_distance.filter(|d| *d > 0.0) {
                        self.camera.zoom((distance / previous) as f32);
                    }
                    self.pinch_distance = Some(distance);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.controls.release(touch.id);
                self.touches.remove(&touch.id);
                self.pinch_distance = None;
                let start = self.touch_start.remove(&touch.id);
                if let (TouchPhase::Ended, Some((start, when))) = (touch.phase, start) {
                    let moved = (pos.0 - start.0).hypot(pos.1 - start.1);
                    if moved < 24.0 && when.elapsed().as_millis() < 350 {
                        self.tap(pos.0, pos.1);
                    }
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attributes = Window::default_attributes().with_title("Ainsoft Player");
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
                self.egui_ctx.set_visuals(egui::Visuals::dark());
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
        self.game.flush();
        // Android takes the window; the next resume needs a new surface,
        // and a new egui context so its font atlas is uploaded again.
        self.gpu = None;
        self.egui_ctx = egui::Context::default();
        self.egui_state = None;
        self.touches.clear();
        self.touch_start.clear();
        self.pinch_distance = None;
        self.mouse_drag = None;
        self.controls.clear();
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
                self.game.flush();
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                if let Some(name) = key_name(&event.logical_key) {
                    self.game.key(&name);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::Touch(touch) => self.touch(touch),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let (x, y) = self.cursor;
                let (vx, vy, ..) = self.viewport_px;
                let pos = (x - f64::from(vx), y - f64::from(vy));
                self.controls.release(MOUSE);
                let free = state == ElementState::Pressed
                    && !self.on_button(x, y)
                    && !self.press_control(MOUSE, pos);
                self.mouse_drag = free.then_some(self.cursor);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                let (vx, vy, ..) = self.viewport_px;
                self.controls
                    .moved(MOUSE, (position.x as f32 - vx, position.y as f32 - vy));
                if let Some(previous) = self.mouse_drag {
                    self.camera.orbit(
                        (position.x - previous.0) as f32,
                        (position.y - previous.1) as f32,
                    );
                    self.mouse_drag = Some(self.cursor);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32 * 0.01,
                };
                self.camera.zoom(1.0 + lines * 0.1);
            }
            // No GPU means suspended: stop the loop instead of spinning.
            WindowEvent::RedrawRequested if self.gpu.is_some() => {
                self.render();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}
