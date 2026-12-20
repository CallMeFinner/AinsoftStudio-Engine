//! Ask Android for the display's high refresh rate.
//!
//! Without this hint the compositor may keep the surface at
//! 60 Hz even on a 90/120 Hz panel set to high refresh: vsync
//! then paces the whole frame loop to 60 FPS. The call is
//! `ANativeWindow_setFrameRate` (API 30+), resolved at runtime
//! because the engine supports API 28+.

#[cfg(target_os = "android")]
pub(crate) fn request_high_refresh_rate(window: &winit::window::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::{c_char, c_float, c_int, c_void, CString};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AndroidNdk(handle) = handle.as_raw() else {
        return;
    };
    let native_window = handle.a_native_window.as_ptr();

    // dlsym from libandroid.so; absent on API 28/29, where the
    // compositor simply keeps its default rate.
    type SetFrameRate = unsafe extern "C" fn(*mut c_void, c_float, c_int) -> c_int;
    unsafe {
        let lib_name = CString::new("libandroid.so").expect("static string");
        let lib = libc_dlopen(lib_name.as_ptr(), 2); // RTLD_NOW
        if lib.is_null() {
            return;
        }
        let symbol_name = CString::new("ANativeWindow_setFrameRate").expect("static string");
        let symbol = libc_dlsym(lib, symbol_name.as_ptr());
        if symbol.is_null() {
            return;
        }
        let set_frame_rate: SetFrameRate = std::mem::transmute(symbol);
        // 144 Hz is a request ceiling, not a cap: the compositor
        // picks the closest mode the panel actually has (90 Hz on
        // the reference device). Compatibility 0 = default.
        let result = set_frame_rate(native_window, 144.0, 0);
        log::info!("ANativeWindow_setFrameRate(144) -> {result}");
    }

    // Minimal dlopen/dlsym declarations; linking libdl directly
    // avoids a new dependency for two functions.
    extern "C" {
        #[link_name = "dlopen"]
        fn libc_dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        #[link_name = "dlsym"]
        fn libc_dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
}

#[cfg(not(target_os = "android"))]
pub(crate) fn request_high_refresh_rate(_window: &winit::window::Window) {}
