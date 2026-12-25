//! The exported game's app: it loads `game.pack` and plays it. There is
//! no editor in here; everything that runs a game is in
//! `ainsoft-runtime`, shared with the editor's Play mode.

mod app;
mod game;
mod game_save;

use std::path::PathBuf;

use winit::event_loop::{ControlFlow, EventLoop};

use game::Game;

fn run_game(event_loop: EventLoop<()>, game: Game) {
    let mut app = app::App::new(game);
    // Redraw requests drive the frame loop.
    event_loop.set_control_flow(ControlFlow::Wait);
    if let Err(error) = event_loop.run_app(&mut app) {
        log::error!("event loop error: {error}");
    }
}

/// Desktop entry, for development: plays the `game.pack` named by the
/// first argument, or the one in the current folder.
pub fn run() {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("game.pack"), PathBuf::from);
    let pack = std::fs::read(&path).ok();
    let game = Game::open(pack.as_deref(), std::env::current_dir().ok());
    match EventLoop::new() {
        Ok(event_loop) => run_game(event_loop, game),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}

/// Android entry point, called by NativeActivity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use std::io::Read;
    use winit::platform::android::activity::WindowManagerFlags;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    ainsoft_runtime::android_log::init(c"AinsoftPlayer");
    app.set_window_flags(
        WindowManagerFlags::FULLSCREEN | WindowManagerFlags::LAYOUT_IN_SCREEN,
        WindowManagerFlags::empty(),
    );
    let pack = app
        .asset_manager()
        .open(c"game.pack")
        .and_then(|mut asset| {
            let mut bytes = Vec::new();
            asset.read_to_end(&mut bytes).ok().map(|_| bytes)
        });
    let game = Game::open(pack.as_deref(), app.internal_data_path());
    match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => run_game(event_loop, game),
        Err(error) => log::error!("event loop creation failed: {error}"),
    }
}
