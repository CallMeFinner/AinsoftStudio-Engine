//! Diagnostics overlay: small transparent text, bottom-right.
//!
//! No panel background (user design call, 2026-12-20): FPS and
//! device facts float over the viewport with a text shadow so
//! screenshots still prove backend, GPU, and frame rate.

pub(crate) struct CheckerInfo {
    pub(crate) fps: f32,
    pub(crate) frame_ms: f32,
    pub(crate) backend_name: String,
    pub(crate) adapter_name: String,
    pub(crate) surface_width: u32,
    pub(crate) surface_height: u32,
}

pub(crate) fn show(ctx: &egui::Context, info: &CheckerInfo) {
    egui::Area::new(egui::Id::unique("ainsoft_checker"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -12.0))
        .show(ctx, |ui| {
            ui.style_mut().visuals.override_text_color = Some(egui::Color32::WHITE);
            ui.label(
                egui::RichText::new(format!("{:.0} FPS  {:.1} ms", info.fps, info.frame_ms))
                    .size(11.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(format!("{} · {}", info.backend_name, info.adapter_name))
                    .size(9.0),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{} × {} · Step 5 · running",
                    info.surface_width, info.surface_height
                ))
                .size(9.0),
            );
        });
}
