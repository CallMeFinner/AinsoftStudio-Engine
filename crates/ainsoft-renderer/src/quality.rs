use serde::{Deserialize, Serialize};

/// Graphics quality tier. We scale quality for weak phones instead of
/// removing graphics features, so every tier shows the same scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualityTier {
    /// Pick from measured frame time at runtime.
    #[default]
    Auto,
    High,
    Balanced,
    Performance,
}

impl QualityTier {
    /// Render-resolution scale. Lower scale = fewer pixels for the GPU
    /// to shade, which is the main cost on low-end Android GPUs.
    pub fn resolution_scale(self) -> f32 {
        match self {
            Self::Auto | Self::Balanced => 0.85,
            Self::High => 1.0,
            Self::Performance => 0.65,
        }
    }

    /// Concrete tier for a measured average frame time. Auto aims to
    /// hold the display refresh: at 90 Hz the budget is ~11.1 ms.
    pub fn resolve_auto(avg_frame_ms: f32, refresh_hz: f32) -> Self {
        let budget_ms = 1000.0 / refresh_hz.max(1.0);
        if avg_frame_ms <= budget_ms * 0.75 {
            Self::High
        } else if avg_frame_ms <= budget_ms * 1.15 {
            Self::Balanced
        } else {
            Self::Performance
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_ordered() {
        assert!(QualityTier::High.resolution_scale() > QualityTier::Balanced.resolution_scale());
        assert!(
            QualityTier::Balanced.resolution_scale() > QualityTier::Performance.resolution_scale()
        );
    }

    #[test]
    fn auto_picks_high_when_fast_enough_for_90hz() {
        // 8 ms average fits the 11.1 ms budget with room to spare.
        assert_eq!(QualityTier::resolve_auto(8.0, 90.0), QualityTier::High);
    }

    #[test]
    fn auto_drops_to_performance_when_slow() {
        // 25 ms average is far over a 90 Hz budget.
        assert_eq!(
            QualityTier::resolve_auto(25.0, 90.0),
            QualityTier::Performance
        );
    }
}
