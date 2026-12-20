//! Ainsoft Studio application (currently Step 5: grid and primitives).
//!
//! A 3D cube viewport plus a checker panel (FPS, backend, GPU,
//! resolution, ABI, Android API) the user can screenshot to prove
//! the build works on their phone: Android entry point, frame loop,
//! GPU surface, depth buffer, egui overlay in the same pass.
//!
//! Modules: `app` owns state and the frame loop, `gpu` owns the
//! wgpu surface, `checker` draws the panel, `android_log` routes
//! logs and panics to logcat, `frame_rate` requests the
//! panel's high refresh rate on Android.

#[cfg(target_os = "android")]
mod android_log;
mod app;
mod checker;
mod frame_rate;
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

    // First thing: without this, log output and panic messages
    // vanish on Android and a crash leaves no trace.
    android_log::init();
    match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => run_with_event_loop(event_loop),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}
