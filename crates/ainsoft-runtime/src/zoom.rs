//! Scales the 1600 x 720 point layout to the screen.

/// Layout is designed at 1600 x 720 points (landscape phone).
const DESIGN_W: f32 = 1600.0;
const DESIGN_H: f32 = 720.0;

/// The zoom in use, held so small surface wobbles (system bars, tool
/// switches) never rescale the layout.
#[derive(Default)]
pub struct ZoomLock {
    locked: Option<f32>,
    /// Surface size the locked zoom was computed for.
    surface: [u32; 2],
}

impl ZoomLock {
    /// Call once per frame. Two rules make the lock safe:
    /// - never lock from an invalid first frame (surface not ready yet),
    ///   or the UI stays at native size forever;
    /// - re-fit when the screen really changes (rotation, split screen):
    ///   more than 12% away from the wanted zoom.
    pub fn fit(&mut self, ctx: &egui::Context, surface_px: [u32; 2], native_ppp: f32) {
        let [w, h] = surface_px;
        if w > h && h > 0 && native_ppp > 0.0 {
            let target = (w as f32 / DESIGN_W)
                .min(h as f32 / DESIGN_H)
                .clamp(0.5, 4.0);
            let wanted = target / native_ppp;
            let refit = self.locked.is_none_or(|locked| {
                self.surface != surface_px && (wanted / locked - 1.0).abs() > 0.12
            });
            if refit {
                self.locked = Some(wanted);
                self.surface = surface_px;
            }
        }
        if let Some(zoom) = self.locked {
            if (ctx.zoom_factor() - zoom).abs() > 0.001 {
                ctx.set_zoom_factor(zoom);
            }
        }
    }

    /// Back to native size.
    pub fn release(&mut self, ctx: &egui::Context) {
        if self.locked.take().is_some() {
            ctx.set_zoom_factor(1.0);
        }
    }
}
