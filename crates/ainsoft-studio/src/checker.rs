//! Diagnostics (checker) panel, kept since Step 1.
//!
//! A small egui window the user can screenshot to prove the
//! foundation works on their phone: frame loop, backend, GPU,
//! resolution, build ABI, and Android API level.

pub(crate) struct CheckerInfo {
    pub(crate) scene_name: String,
    pub(crate) fps: f32,
    pub(crate) frame_ms: f32,
    pub(crate) backend_name: String,
    pub(crate) adapter_name: String,
    pub(crate) device_type: String,
    pub(crate) surface_width: u32,
    pub(crate) surface_height: u32,
}

pub(crate) fn show(ctx: &egui::Context, info: &CheckerInfo) {
    egui::Window::new("Ainsoft Studio — Android Checker")
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!(
                "Engine: AinsoftStudio {} (Step 5)",
                env!("CARGO_PKG_VERSION")
            ));
            ui.label(format!("Scene: {}", info.scene_name));
            ui.label(format!(
                "FPS: {:.0}  ({:.1} ms/frame)",
                info.fps, info.frame_ms
            ));
            ui.label(format!("Backend: {}", info.backend_name));
            ui.label(format!("GPU: {} ({})", info.adapter_name, info.device_type));
            ui.label(format!(
                "Resolution: {} x {}",
                info.surface_width, info.surface_height
            ));
            ui.label(format!("Build ABI: {}", build_abi()));
            ui.label(format!("Android: {}", android_api_level()));
            ui.label("Status: frame loop running");
        });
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
