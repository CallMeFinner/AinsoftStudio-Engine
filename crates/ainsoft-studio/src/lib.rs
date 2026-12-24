//! Ainsoft Studio application (currently Step 6: tap select and gizmo).
//!
//! A 3D viewport (grid and primitives, touch orbit) with an
//! egui overlay pass reserved for the Step 7 editor panels:
//! Android entry point, frame loop, GPU surface, depth buffer.
//!
//! Modules: `app` owns state and the frame loop, `gpu` owns the
//! wgpu surface, `android_log` routes
//! logs and panics to logcat, `frame_rate` requests the
//! panel's high refresh rate on Android.

#[cfg(target_os = "android")]
mod android_log;
#[cfg(target_os = "android")]
mod android_save;
mod app;
mod audio;
mod checker;
mod clipboard;
mod editor;
pub mod export;
mod export_job;
mod frame_rate;
mod game_save;
mod gpu;
mod hud;
pub mod icon;
mod physics;

use winit::event_loop::{ControlFlow, EventLoop};

use app::App;

fn run_with_event_loop(event_loop: EventLoop<()>, data_dir: Option<std::path::PathBuf>) {
    run_with_pack(event_loop, data_dir, None)
}

fn run_with_pack(
    event_loop: EventLoop<()>,
    data_dir: Option<std::path::PathBuf>,
    pack: Option<Vec<u8>>,
) {
    let mut app = App::with_pack(data_dir, pack);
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
    android_log::init();
    // Full screen: hide status/navigation bars, draw edge to edge.
    app.set_window_flags(
        winit::platform::android::activity::WindowManagerFlags::FULLSCREEN
            | winit::platform::android::activity::WindowManagerFlags::LAYOUT_IN_SCREEN,
        winit::platform::android::activity::WindowManagerFlags::empty(),
    );
    // Needed to save exported APKs into the phone's Downloads.
    android_save::init(app.vm_as_ptr() as usize, app.activity_as_ptr() as usize);
    let data_dir = app.internal_data_path();
    // Exported game template carries assets/game.pack; editor does not.
    let pack = {
        use std::io::Read;
        let name = std::ffi::CString::new("game.pack").unwrap();
        app.asset_manager()
            .open(&name)
            .and_then(|mut asset| {
                let mut bytes = Vec::new();
                asset.read_to_end(&mut bytes).ok().map(|_| bytes)
            })
            .filter(|bytes| !bytes.is_empty())
    };
    match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => run_with_pack(event_loop, data_dir, pack),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}
