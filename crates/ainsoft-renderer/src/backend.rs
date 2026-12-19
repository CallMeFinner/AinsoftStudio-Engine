use serde::{Deserialize, Serialize};

/// Graphics backend the renderer will ask wgpu for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Backend {
    Vulkan,
    /// OpenGL ES 3.0 fallback for problem Vulkan drivers.
    Gles,
}

/// What the user (or a saved setting) asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendRequest {
    #[default]
    Auto,
    Vulkan,
    Gles,
}

/// Rough device class, used only for the Auto choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    /// Modern GPU with a healthy Vulkan driver.
    Modern,
    /// Older low-end GPU (Adreno 610 class): Vulkan exists but
    /// drivers are fragile, so Auto starts on the safe path.
    LowEndFragileVulkan,
    /// No usable Vulkan at all.
    NoVulkan,
}

/// Backend choice rules, kept pure so they are unit-testable.
/// An explicit user choice always wins; Auto prefers Vulkan on
/// modern devices and GLES where Vulkan is fragile or absent.
pub fn choose_backend(request: BackendRequest, device: DeviceClass) -> Backend {
    match request {
        BackendRequest::Vulkan => Backend::Vulkan,
        BackendRequest::Gles => Backend::Gles,
        BackendRequest::Auto => match device {
            DeviceClass::Modern => Backend::Vulkan,
            DeviceClass::LowEndFragileVulkan | DeviceClass::NoVulkan => Backend::Gles,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_prefers_vulkan_on_modern_devices() {
        assert_eq!(
            choose_backend(BackendRequest::Auto, DeviceClass::Modern),
            Backend::Vulkan
        );
    }

    #[test]
    fn auto_uses_gles_when_vulkan_is_fragile_or_absent() {
        assert_eq!(
            choose_backend(BackendRequest::Auto, DeviceClass::LowEndFragileVulkan),
            Backend::Gles
        );
        assert_eq!(
            choose_backend(BackendRequest::Auto, DeviceClass::NoVulkan),
            Backend::Gles
        );
    }

    #[test]
    fn explicit_choice_wins_over_device_class() {
        assert_eq!(
            choose_backend(BackendRequest::Vulkan, DeviceClass::LowEndFragileVulkan),
            Backend::Vulkan
        );
        assert_eq!(
            choose_backend(BackendRequest::Gles, DeviceClass::Modern),
            Backend::Gles
        );
    }
}
