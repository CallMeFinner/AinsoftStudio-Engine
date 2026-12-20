//! Application state and frame loop.
//!
//! winit owns the window and lifecycle; each redraw request renders
//! one frame (3D cube + checker overlay) and asks for the next,
//! paced by vsync in `present`.

use std::sync::Arc;
use std::time::Instant;

use ainsoft_renderer::FpsCounter;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::checker::{self, CheckerInfo};
use crate::gpu::{Gpu, CLEAR_COLOR};

pub(crate) struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    fps: FpsCounter,
    last_frame: Instant,
    started: Instant,
    scene_name: String,
}

impl Default for App {
    fn default() -> Self {
        Self {
            window: None,
            gpu: None,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            fps: FpsCounter::new(),
            last_frame: Instant::now(),
            started: Instant::now(),
            // Starter scene data exists from day one, even though
            // Step 1 does not draw it yet.
            scene_name: ainsoft_core::Scene::starter().name,
        }
    }
}

impl App {
    fn render(&mut self) {
        let (Some(window), Some(gpu), Some(egui_state)) = (
            self.window.clone(),
            self.gpu.as_mut(),
            self.egui_state.as_mut(),
        ) else {
            return;
        };

        let now = Instant::now();
        self.fps.tick(now.duration_since(self.last_frame));
        self.last_frame = now;

        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated => {
                gpu.resize(gpu.config.width, gpu.config.height);
                return;
            }
            // Timeout/Occluded/Lost/Validation: skip this frame,
            // the loop will ask for another redraw.
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Build the egui overlay for this frame.
        let raw_input = egui_state.take_egui_input(&window);
        let info = CheckerInfo {
            scene_name: self.scene_name.clone(),
            fps: self.fps.fps(),
            frame_ms: self.fps.frame_ms(),
            backend_name: gpu.backend_name.clone(),
            adapter_name: gpu.adapter_name.clone(),
            device_type: gpu.device_type.clone(),
            surface_width: gpu.config.width,
            surface_height: gpu.config.height,
        };
        // Bigger text: the checker panel must be readable in a
        // phone screenshot, which is how the user reports results.
        self.egui_ctx.set_zoom_factor(1.6);
        let full_output = self
            .egui_ctx
            .run_pass(raw_input, |ctx| checker::show(ctx, &info));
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
            // Step 3 cube, full-screen viewport; the checker
            // overlay draws after it in the same pass.
            let aspect = gpu.config.width as f32 / gpu.config.height.max(1) as f32;
            gpu.cube
                .update(&gpu.queue, aspect, self.started.elapsed().as_secs_f32());
            gpu.cube.draw(&mut pass);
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
        // Android is taking the window; drop the GPU surface so the
        // next resume recreates it cleanly instead of crashing.
        self.gpu = None;
        // egui uploads its font atlas once and never resends it. The
        // next GPU gets a fresh egui renderer with no textures, so the
        // egui context must start over too or the UI renders blank.
        self.egui_ctx = egui::Context::default();
        self.egui_state = None;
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
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                // No GPU means suspended (or init failed): stop the loop
                // instead of spinning the CPU. `resumed` restarts it.
                if self.gpu.is_some() {
                    self.render();
                    // Continuous redraw: this is the frame loop. Vsync
                    // in present() paces it to the display refresh.
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }
}
