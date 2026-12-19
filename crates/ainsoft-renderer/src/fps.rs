use std::time::Duration;

/// Smoothed frames-per-second counter for the overlay.
///
/// A raw `1 / frame_time` jumps wildly, so we average frame times
/// over a short window and report that instead.
#[derive(Clone, Debug)]
pub struct FpsCounter {
    window: Duration,
    accumulated: Duration,
    frames: u32,
    fps: f32,
    frame_ms: f32,
}

impl Default for FpsCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl FpsCounter {
    pub fn new() -> Self {
        Self {
            window: Duration::from_millis(500),
            accumulated: Duration::ZERO,
            frames: 0,
            fps: 0.0,
            frame_ms: 0.0,
        }
    }

    /// Call once per rendered frame with the time since the last frame.
    pub fn tick(&mut self, delta: Duration) {
        self.accumulated += delta;
        self.frames += 1;
        if self.accumulated >= self.window {
            let seconds = self.accumulated.as_secs_f32();
            self.fps = self.frames as f32 / seconds;
            self.frame_ms = seconds * 1000.0 / self.frames as f32;
            self.accumulated = Duration::ZERO;
            self.frames = 0;
        }
    }

    pub fn fps(&self) -> f32 {
        self.fps
    }

    pub fn frame_ms(&self) -> f32 {
        self.frame_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_60fps_reports_about_60() {
        let mut counter = FpsCounter::new();
        // 60 frames of 16.67 ms = about one second.
        for _ in 0..60 {
            counter.tick(Duration::from_secs_f32(1.0 / 60.0));
        }
        assert!((counter.fps() - 60.0).abs() < 1.0, "fps {}", counter.fps());
        assert!((counter.frame_ms() - 16.67).abs() < 0.5);
    }

    #[test]
    fn reports_zero_before_first_window() {
        let mut counter = FpsCounter::new();
        counter.tick(Duration::from_millis(16));
        assert_eq!(counter.fps(), 0.0);
    }
}
