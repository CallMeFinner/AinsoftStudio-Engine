//! Ainsoft Studio editor: a 3D viewport with an egui editor over it.
//!
//! `app` owns state and the frame loop. Play mode, the GPU surface and
//! logging come from `ainsoft-runtime`, which the exported player uses
//! too.

#[cfg(target_os = "android")]
mod android_save;
mod app;
mod checker;
mod clipboard;
mod editor;
pub mod export;
mod export_job;
pub mod icon;

use winit::event_loop::{ControlFlow, EventLoop};

use app::App;

fn run_with_event_loop(event_loop: EventLoop<()>, data_dir: Option<std::path::PathBuf>) {
    let mut app = App::new(data_dir);
    // Redraw requests drive the frame loop. `Poll` would also spin a CPU
    // core while the app is in the background.
    event_loop.set_control_flow(ControlFlow::Wait);
    if let Err(error) = event_loop.run_app(&mut app) {
        log::error!("event loop error: {error}");
    }
}

/// Desktop entry (development). Android uses `android_main` below.
pub fn run() {
    match EventLoop::new() {
        Ok(event_loop) => run_with_event_loop(event_loop, std::env::current_dir().ok()),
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
    ainsoft_runtime::android_log::init(c"AinsoftStudio");
    // Full screen: hide status/navigation bars, draw edge to edge.
    app.set_window_flags(
        winit::platform::android::activity::WindowManagerFlags::FULLSCREEN
            | winit::platform::android::activity::WindowManagerFlags::LAYOUT_IN_SCREEN,
        winit::platform::android::activity::WindowManagerFlags::empty(),
    );
    // Needed to save exported APKs into the phone's Downloads.
    android_save::init(app.vm_as_ptr() as usize, app.activity_as_ptr() as usize);
    let data_dir = app.internal_data_path();
    match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => run_with_event_loop(event_loop, data_dir),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}
