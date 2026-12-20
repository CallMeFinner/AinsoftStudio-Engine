//! Ask Android for the display's high refresh rate.
//!
//! Without this hint the compositor may keep the surface at
//! 60 Hz even on a 90/120 Hz panel set to high refresh: vsync
//! then paces the whole frame loop to 60 FPS. The call is
//! `ANativeWindow_setFrameRateWithChangeStrategy` (API 31+), resolved at runtime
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
    type SetFrameRate = unsafe extern "C" fn(*mut c_void, c_float, i8, i8) -> c_int;
    unsafe {
        let lib_name = CString::new("libandroid.so").expect("static string");
        let lib = libc_dlopen(lib_name.as_ptr(), 2); // RTLD_NOW
        if lib.is_null() {
            return;
        }
        let symbol_name =
            CString::new("ANativeWindow_setFrameRateWithChangeStrategy").expect("static string");
        let symbol = libc_dlsym(lib, symbol_name.as_ptr());
        if symbol.is_null() {
            return;
        }
        let set_frame_rate: SetFrameRate = std::mem::transmute(symbol);
        // Request 90 Hz with AT_LEAST compatibility (2) and
        // CHANGE_FRAME_RATE_ALWAYS (1): the plain API 30 call
        // only switches when seamless and landed on 75 Hz on the
        // reference OPPO A3x. Panels without 90 Hz keep their
        // closest mode; vsync still paces to whatever is chosen.
        let result = set_frame_rate(native_window, 90.0, 2, 1);
        log::info!("ANativeWindow_setFrameRateWithChangeStrategy(90) -> {result}");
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
