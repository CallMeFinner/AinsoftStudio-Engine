//! GPU surface for the editor and player windows.
//!
//! Owns the wgpu device, queue, and surface configuration. The
//! surface is recreated on Android resume and dropped on suspend,
//! because Android can take the window away at any time.

use std::sync::Arc;

use ainsoft_renderer::camera::OrbitCamera;
use winit::window::Window;

/// Dark blue-grey clear color, so a working frame is obvious and
/// different from a black crash screen.
pub const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.08,
    g: 0.11,
    b: 0.16,
    a: 1.0,
};

pub struct Gpu {
    instance: wgpu::Instance,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub egui_renderer: egui_wgpu::Renderer,
    pub scene: ainsoft_renderer::SceneRenderer,
    pub depth_view: wgpu::TextureView,
    pub backend_name: String,
    pub adapter_name: String,
}

impl Gpu {
    pub fn new(window: Arc<Window>) -> Option<Self> {
        // Vulkan and GLES both enabled; wgpu picks and the choice
        // is logged. The backend-choice policy in ainsoft-renderer
        // gets wired in once device-class detection lands.
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(window.clone()).ok()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .ok()?;
        let info = adapter.get_info();
        let backend_name = format!("{:?}", info.backend);
        let adapter_name = if info.name.is_empty() {
            "unknown GPU".to_string()
        } else {
            info.name.clone()
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;

        let size = window.inner_size();
        let mut config =
            surface.get_default_config(&adapter, size.width.max(1), size.height.max(1))?;
        // Fifo = vsync: FPS follows the display refresh (60-144 Hz),
        // never capped below it.
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);
        // Vsync paces to the surface rate; ask Android for the
        // panel's high mode or a 90 Hz phone still runs at 60.
        crate::frame_rate::request_high_refresh_rate(&window);

        let scene = ainsoft_renderer::SceneRenderer::new(&device, config.format);
        let depth_view = create_depth_view(&device, config.width, config.height);
        // The frame's render pass carries a depth attachment, so egui's
        // pipeline must declare the same depth format or wgpu rejects
        // the draw with a validation error.
        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            config.format,
            egui_wgpu::RendererOptions {
                depth_stencil_format: Some(ainsoft_renderer::DEPTH_FORMAT),
                ..Default::default()
            },
        );

        Some(Self {
            instance,
            surface,
            device,
            queue,
            config,
            egui_renderer,
            scene,
            depth_view,
            backend_name,
            adapter_name,
        })
    }

    /// The next surface texture, sized to the window. `None` means skip
    /// this frame; the loop will ask for another redraw.
    pub fn next_frame(&mut self, window: &Arc<Window>) -> Option<wgpu::SurfaceTexture> {
        let size = window.inner_size();
        if size.width > 0
            && size.height > 0
            && (size.width != self.config.width || size.height != self.config.height)
        {
            self.resize(size.width, size.height);
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            wgpu::CurrentSurfaceTexture::Outdated => {
                let size = window.inner_size();
                self.resize(size.width, size.height);
                None
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.recreate_surface(window.clone());
                None
            }
            // Timeout/Occluded/Validation.
            _ => None,
        }
    }

    /// Draws the 3D scene into `viewport` (physical pixels: x, y, w, h),
    /// egui over the whole surface, and presents.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        frame: wgpu::SurfaceTexture,
        egui_ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        mut textures: egui::TexturesDelta,
        pixels_per_point: f32,
        viewport: (f32, f32, f32, f32),
        camera: &OrbitCamera,
    ) {
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let paint_jobs = egui_ctx.tessellate(shapes, pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point,
        };

        for (id, deltas) in &textures.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ainsoft frame"),
            });
        let user_buffers = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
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
                        view: &self.depth_view,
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
            let (vx, vy, vw, vh) = viewport;
            let (sw, sh) = (self.config.width as f32, self.config.height as f32);
            let vx = vx.clamp(0.0, (sw - 1.0).max(0.0));
            let vy = vy.clamp(0.0, (sh - 1.0).max(0.0));
            let vw = vw.clamp(1.0, (sw - vx).max(1.0));
            let vh = vh.clamp(1.0, (sh - vy).max(1.0));
            pass.set_viewport(vx, vy, vw, vh, 0.0, 1.0);
            pass.set_scissor_rect(vx.max(0.0) as u32, vy.max(0.0) as u32, vw as u32, vh as u32);
            self.scene.update(&self.queue, camera, vw / vh);
            self.scene.draw(&mut pass);
            // egui draws full-screen again.
            pass.set_viewport(
                0.0,
                0.0,
                self.config.width as f32,
                self.config.height as f32,
                0.0,
                1.0,
            );
            pass.set_scissor_rect(0, 0, self.config.width, self.config.height);
            self.egui_renderer.render(&mut pass, &paint_jobs, &screen);
        }
        self.queue.submit(
            user_buffers
                .into_iter()
                .chain(std::iter::once(encoder.finish())),
        );
        self.queue.present(frame);

        for id in &textures.free {
            self.egui_renderer.free_texture(id);
        }
        // Debug builds of egui panic on a delta dropped uncleared.
        textures.clear();
    }

    /// Replaces a lost surface, keeping the device and its textures.
    pub fn recreate_surface(&mut self, window: Arc<Window>) {
        match self.instance.create_surface(window) {
            Ok(surface) => {
                // Drop the lost surface before configuring its successor:
                // a window takes only one swapchain at a time.
                self.surface = surface;
                self.surface.configure(&self.device, &self.config);
            }
            Err(error) => log::error!("surface could not be recreated: {error}"),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = create_depth_view(&self.device, width, height);
    }
}

/// Depth buffer matching the surface size; recreated on resize
/// so nearer cube faces correctly cover farther ones.
fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ainsoft depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ainsoft_renderer::DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
