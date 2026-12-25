//! What a running game needs, with no editor UI: physics, scripts,
//! sound, the HUD, and the GPU frame. The editor's Play mode and the
//! exported player both run on this, so they cannot drift apart.

#[cfg(target_os = "android")]
pub mod android_log;
pub mod audio;
pub mod controls;
pub mod draw;
mod frame_rate;
pub mod gpu;
pub mod hud;
pub mod physics;
pub mod play;
pub mod view;
pub mod zoom;
