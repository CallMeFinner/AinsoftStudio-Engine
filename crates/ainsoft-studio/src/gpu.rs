//! GPU surface for the studio window.
//!
//! Owns the wgpu device, queue, and surface configuration. The
//! surface is recreated on Android resume and dropped on suspend,
//! because Android can take the window away at any time.

use std::sync::Arc;

use winit::window::Window;

/// Dark blue-grey clear color, so a working frame is obvious and
/// different from a black crash screen.
pub(crate) const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.08,
    g: 0.11,
    b: 0.16,
    a: 1.0,
};

pub(crate) struct Gpu {
    instance: wgpu::Instance,
    pub(crate) surface: wgpu::Surface<'static>,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) config: wgpu::SurfaceConfiguration,
    pub(crate) egui_renderer: egui_wgpu::Renderer,
    pub(crate) scene: ainsoft_renderer::SceneRenderer,
    pub(crate) depth_view: wgpu::TextureView,
    pub(crate) backend_name: String,
    pub(crate) adapter_name: String,
}

impl Gpu {
    pub(crate) fn new(window: Arc<Window>) -> Option<Self> {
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

    /// Replaces a lost surface, keeping the device and its textures.
    pub(crate) fn recreate_surface(&mut self, window: Arc<Window>) {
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

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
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
