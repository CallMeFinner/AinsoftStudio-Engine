//! Ainsoft Studio — Step 1: Android checker app.
//!
//! Empty app, clear color, and a checker panel (FPS, backend, GPU,
//! resolution, ABI, Android API) the user can screenshot to prove
//! the foundation works on their phone: Android entry point, frame
//! loop, GPU surface, egui UI in the same pass. No 3D yet, on purpose.

use std::sync::Arc;
use std::time::Instant;

use ainsoft_renderer::{choose_backend, Backend, BackendRequest, DeviceClass, FpsCounter};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// Dark blue-grey clear color, so a working frame is obvious and
/// different from a black crash screen.
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.08,
    g: 0.11,
    b: 0.16,
    a: 1.0,
};

/// GPU state tied to one window surface. Recreated on Android
/// resume, dropped on suspend, because Android can take the
/// window away at any time.
struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    egui_renderer: egui_wgpu::Renderer,
    backend_name: String,
    adapter_name: String,
    device_type: String,
}

impl Gpu {
    fn new(window: Arc<Window>) -> Option<Self> {
        // Auto backend: Vulkan on modern devices, GLES where Vulkan
        // drivers are fragile. Device class detection is a later
        // step; Step 1 asks wgpu for both and reports what it got.
        let _preferred = choose_backend(BackendRequest::Auto, DeviceClass::Modern);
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
        let device_type = format!("{:?}", info.device_type);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;

        let size = window.inner_size();
        let mut config =
            surface.get_default_config(&adapter, size.width.max(1), size.height.max(1))?;
        // Fifo = vsync: FPS follows the display refresh (60-144 Hz),
        // never capped below it.
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);

        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            config.format,
            egui_wgpu::RendererOptions::default(),
        );

        Some(Self {
            surface,
            device,
            queue,
            config,
            egui_renderer,
            backend_name,
            adapter_name,
            device_type,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }
}

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    fps: FpsCounter,
    last_frame: Instant,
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
        let fps = self.fps.fps();
        let frame_ms = self.fps.frame_ms();
        let backend_name = gpu.backend_name.clone();
        let adapter_name = gpu.adapter_name.clone();
        let device_type = gpu.device_type.clone();
        let (surface_w, surface_h) = (gpu.config.width, gpu.config.height);
        let scene_name = self.scene_name.clone();
        // Bigger text: the checker panel must be readable in a
        // phone screenshot, which is how the user reports results.
        self.egui_ctx.set_zoom_factor(1.6);
        let full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
            egui::Window::new("Ainsoft Studio — Android Checker")
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Engine: AinsoftStudio {} (Step 1)",
                        env!("CARGO_PKG_VERSION")
                    ));
                    ui.label(format!("Scene: {scene_name}"));
                    ui.label(format!("FPS: {fps:.0}  ({frame_ms:.1} ms/frame)"));
                    ui.label(format!("Backend: {backend_name}"));
                    ui.label(format!("GPU: {adapter_name} ({device_type})"));
                    ui.label(format!("Resolution: {surface_w} x {surface_h}"));
                    ui.label(format!("Build ABI: {}", build_abi()));
                    ui.label(format!("Android: {}", android_api_level()));
                    ui.label("Status: frame loop running");
                });
        });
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
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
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
            }
            window.request_redraw();
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android is taking the window; drop the GPU surface so the
        // next resume recreates it cleanly instead of crashing.
        self.gpu = None;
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

/// Which phone CPU family this build was compiled for. Shown in
/// the checker so a screenshot proves which APK variant is running.
fn build_abi() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64-v8a (64-bit)"
    } else if cfg!(target_arch = "arm") {
        "armeabi-v7a (32-bit)"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64 (desktop dev)"
    } else {
        "unknown"
    }
}

/// Android API level of the phone, read from the system property
/// `ro.build.version.sdk` through bionic libc. Pure Rust, no
/// Kotlin helper needed. Desktop builds say so honestly.
#[cfg(target_os = "android")]
fn android_api_level() -> String {
    use std::ffi::CString;
    extern "C" {
        fn __system_property_get(
            name: *const std::ffi::c_char,
            value: *mut std::ffi::c_char,
        ) -> i32;
    }
    let Ok(name) = CString::new("ro.build.version.sdk") else {
        return "NativeActivity".to_string();
    };
    // PROP_VALUE_MAX is 92 in bionic.
    let mut buffer = [0u8; 92];
    let len = unsafe {
        __system_property_get(name.as_ptr(), buffer.as_mut_ptr() as *mut std::ffi::c_char)
    };
    if len <= 0 {
        return "NativeActivity".to_string();
    }
    let text = String::from_utf8_lossy(&buffer[..len as usize]).into_owned();
    format!("API {text} (NativeActivity)")
}

#[cfg(not(target_os = "android"))]
fn android_api_level() -> String {
    "desktop dev build".to_string()
}

fn run_with_event_loop(event_loop: EventLoop<()>) {
    let mut app = App::default();
    event_loop.set_control_flow(ControlFlow::Poll);
    if let Err(error) = event_loop.run_app(&mut app) {
        log::error!("event loop error: {error}");
    }
}

/// Desktop entry (development). Android uses `android_main` below.
pub fn run() {
    match EventLoop::new() {
        Ok(event_loop) => run_with_event_loop(event_loop),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}

/// Android entry point, called by NativeActivity. The `AndroidApp`
/// handle must be handed to winit so it can drive lifecycle/input.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => run_with_event_loop(event_loop),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}

// Referenced so the backend-choice API is exercised by the app even
// before device-class detection lands; keeps the policy honest.
#[allow(dead_code)]
fn preferred_backend() -> Backend {
    choose_backend(BackendRequest::Auto, DeviceClass::Modern)
}
