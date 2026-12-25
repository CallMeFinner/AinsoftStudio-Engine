//! Logcat bridge for Android, with no extra crates.
//!
//! On Android, stdout/stderr go nowhere, so `log::error!` and panic
//! messages are invisible unless they are written to logcat. The
//! release profile uses `panic = "abort"`, so without this a crash
//! (for example a wgpu validation error) leaves no message at all.
//! View with: `adb logcat -s AinsoftStudio` (or `AinsoftPlayer`).

use std::ffi::{c_char, c_int, CStr, CString};
use std::sync::OnceLock;

#[link(name = "log")]
extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

static TAG: OnceLock<&CStr> = OnceLock::new();

// android/log.h priorities.
const PRIORITY_TRACE: c_int = 2;
const PRIORITY_DEBUG: c_int = 3;
const PRIORITY_INFO: c_int = 4;
const PRIORITY_WARN: c_int = 5;
const PRIORITY_ERROR: c_int = 6;

fn write(priority: c_int, message: &str) {
    // An interior NUL would make CString fail and drop the message.
    let Ok(text) = CString::new(message.replace('\0', " ")) else {
        return;
    };
    // SAFETY: both pointers come from live, NUL-terminated CStr/CString
    // values that outlive the call.
    unsafe {
        let tag = TAG.get().copied().unwrap_or(c"Ainsoft");
        __android_log_write(priority, tag.as_ptr(), text.as_ptr());
    }
}

struct AndroidLogger;

impl log::Log for AndroidLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        // Our own crates log at info; dependencies only warn/error,
        // so wgpu and winit chatter does not flood logcat.
        let limit = if metadata.target().starts_with("ainsoft") {
            log::Level::Info
        } else {
            log::Level::Warn
        };
        metadata.level() <= limit
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let priority = match record.level() {
            log::Level::Error => PRIORITY_ERROR,
            log::Level::Warn => PRIORITY_WARN,
            log::Level::Info => PRIORITY_INFO,
            log::Level::Debug => PRIORITY_DEBUG,
            log::Level::Trace => PRIORITY_TRACE,
        };
        write(priority, &format!("{}: {}", record.target(), record.args()));
    }

    fn flush(&self) {}
}

static LOGGER: AndroidLogger = AndroidLogger;

/// Install the logcat logger and a panic hook. Safe to call once at
/// startup; a second call is ignored.
pub fn init(tag: &'static CStr) {
    let _ = TAG.set(tag);
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| {
        write(PRIORITY_ERROR, &format!("panic: {info}"));
    }));
}
