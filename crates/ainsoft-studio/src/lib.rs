//! Ainsoft Studio — Step 1: Android checker app.
//!
//! Empty app, clear color, and a checker panel (FPS, backend, GPU,
//! resolution, ABI, Android API) the user can screenshot to prove
//! the foundation works on their phone: Android entry point, frame
//! loop, GPU surface, egui UI in the same pass. No 3D yet, on purpose.
//!
//! Modules: `app` owns state and the frame loop, `gpu` owns the
//! wgpu surface, `checker` draws the panel.

mod app;
mod checker;
mod gpu;

use winit::event_loop::{ControlFlow, EventLoop};

use app::App;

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
