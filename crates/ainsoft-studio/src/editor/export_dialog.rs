//! The Export APK window.

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Frame, Layout, RichText, Sense, Stroke, StrokeKind,
};

use super::icons::Icon;
use super::key_backup::{self, KeyPage};
use super::{theme, widgets, EditorState};
use crate::export::{Options, Orientation};
use crate::export_job::{self, Update};
use crate::icon::{Icon as GameIcon, COLORS, SIZE};

#[derive(Default)]
pub(crate) struct ExportForm {
    loaded: bool,
    name: String,
    package: String,
    version: String,
    code: u32,
    orientation: Orientation,
    /// Use the uploaded image instead of the editor's icon.
    custom: bool,
    background: bool,
    color: usize,
    /// The uploaded image and when its file was written.
    picked: Option<(SystemTime, Arc<[u8]>)>,
    picking: bool,
    preview: Option<(GameIcon, egui::TextureHandle)>,
    status: String,
    stage: usize,
    failed: bool,
    saved: bool,
    job: Option<Receiver<Update>>,
    /// Set while the signing key page replaces the export form.
    key_page: Option<KeyPage>,
}

/// `com.ainsoft.game.<letters of the name>`.
fn suggest_package(name: &str) -> String {
    let slug: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .skip_while(char::is_ascii_digit)
        .take(40)
        .collect();
    let slug = if slug.is_empty() { "mygame" } else { &slug };
    format!("com.ainsoft.game.{slug}")
}

impl ExportForm {
    fn options(&self) -> Options {
        Options {
            name: self.name.trim().to_string(),
            package_id: self.package.trim().to_string(),
            version_name: self.version.trim().to_string(),
            version_code: self.code,
            orientation: self.orientation,
            icon: self.game_icon(),
        }
    }

    fn game_icon(&self) -> Option<GameIcon> {
        let (_, pixels) = self.picked.as_ref().filter(|_| self.custom)?;
        Some(GameIcon {
            pixels: pixels.clone(),
            background: self.background.then_some(self.color),
        })
    }

    /// Load the uploaded image when its file is new or has changed.
    fn refresh_icon(&mut self, path: &Path) {
        let Ok(time) = std::fs::metadata(path).and_then(|m| m.modified()) else {
            return;
        };
        if self.picked.as_ref().is_some_and(|(seen, _)| *seen == time) {
            return;
        }
        if let Some(pixels) = crate::icon::load(path) {
            self.picked = Some((time, pixels));
            if self.picking {
                self.picking = false;
                self.custom = true;
            }
        }
    }

    /// One value per line, in the order `store` writes them.
    fn restore(&mut self, text: &str) {
        let mut lines = text.lines();
        let mut next = || lines.next().unwrap_or_default().to_string();
        self.name = next();
        self.package = next();
        self.version = next();
        self.code = next().parse().unwrap_or(1).max(1);
        self.orientation = match next().as_str() {
            "Portrait" => Orientation::Portrait,
            "Auto" => Orientation::Auto,
            _ => Orientation::Landscape,
        };
        // Missing in settings from before uploads: keep the default.
        self.custom = next() == "Custom";
        self.color = next().parse().unwrap_or(0).min(COLORS.len() - 1);
        self.background = next() == "true";
    }

    fn store(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n{:?}\n{}\n{}\n{}\n",
            self.name,
            self.package,
            self.version,
            self.code,
            self.orientation,
            if self.custom { "Custom" } else { "Default" },
            self.color,
            self.background
        )
    }

    fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };
        let mut succeeded = false;
        loop {
            match job.try_recv() {
                Ok(Update::Step(stage, step)) => {
                    self.stage = stage;
                    self.status = format!("{step}...");
                }
                Ok(Update::Done { location, bytes }) => {
                    let size = bytes as f64 / (1024.0 * 1024.0);
                    self.status = format!("Saved {location} ({size:.1} MB)");
                    self.stage = 5;
                    succeeded = true;
                }
                Ok(Update::Failed(error)) => {
                    self.status = error;
                    self.failed = true;
                }
                Err(TryRecvError::Empty) => return succeeded,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        self.job = None;
        succeeded
    }
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let settings = st.data_dir.as_ref().map(|d| d.join("export-settings.txt"));
    let form = &mut st.export;
    // Poll even when closed, so a running build is never lost.
    if form.poll() {
        // The next build must have a higher code to install as an update.
        form.saved = true;
        form.code = form.code.saturating_add(1);
        if let Some(path) = &settings {
            if let Err(error) = std::fs::write(path, form.store()) {
                log::warn!("export settings not saved: {error}");
            }
        }
    }
    if form.job.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    if !st.export_open {
        return;
    }
    if !form.loaded {
        form.loaded = true;
        let text = settings
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok());
        match text {
            Some(text) => form.restore(&text),
            None => {
                form.name = "My Game".into();
                form.package = suggest_package(&form.name);
                form.version = "1.0".into();
                form.code = 1;
            }
        }
    }
    if let Some(dir) = &st.data_dir {
        form.refresh_icon(&dir.join("export").join("picked_icon.rgba"));
    }
    if form.picking {
        ui.ctx().request_repaint_after(Duration::from_millis(300));
    }

    let mut close = false;
    let id = egui::Id::unique("ainsoft_export_dialog");
    let frame = Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE_2))
        .corner_radius(16.0)
        .inner_margin(20.0)
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(140),
        });
    // Pinned near the top so the phone keyboard covers less of it.
    egui::Modal::new(id)
        .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, 76.0)))
        .backdrop_color(Color32::from_black_alpha(120))
        .frame(frame)
        .show(ui.ctx(), |ui| {
            ui.set_width(DIALOG_W);
            ui.spacing_mut().item_spacing = vec2(10.0, 6.0);
            export_header(ui, &mut close);
            ui.add_space(10.0);
            if let Some(page) = &mut form.key_page {
                if key_backup::show(ui, page, st.data_dir.as_deref()) {
                    form.key_page = None;
                }
                return;
            }
            let busy = form.job.is_some();
            // The fields scroll on short screens, so the warning and
            // the Build button below them stay reachable.
            let room = (ui.ctx().content_rect().height() - FIXED_H).max(MIN_FORM_H);
            egui::ScrollArea::vertical()
                .max_height(room)
                .show(ui, |ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        let followed = form.package == suggest_package(&form.name);
                        let before = form.name.clone();
                        export_field(ui, "Game name", &mut form.name, "My Game", DIALOG_W, false);
                        if followed && form.name != before {
                            form.package = suggest_package(&form.name);
                        }
                        ui.add_space(4.0);
                        ui.horizontal_top(|ui| {
                            let version_w = 110.0;
                            let package_w = DIALOG_W - version_w - ui.spacing().item_spacing.x;
                            export_field(
                                ui,
                                "Package",
                                &mut form.package,
                                "com.studio.game",
                                package_w,
                                false,
                            );
                            export_field(ui, "Version", &mut form.version, "1.0", version_w, false);
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Screen").size(13.0).color(theme::MUTED));
                            for (value, text) in [
                                (Orientation::Landscape, "Landscape"),
                                (Orientation::Portrait, "Portrait"),
                                (Orientation::Auto, "Auto"),
                            ] {
                                ui.selectable_value(&mut form.orientation, value, text);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add(
                                    egui::DragValue::new(&mut form.code).range(1..=2_100_000_000),
                                );
                                ui.label(
                                    RichText::new("Version code").size(13.0).color(theme::MUTED),
                                );
                            });
                        });
                        ui.add_space(4.0);
                        export_icon(ui, form);
                        if ui.button("Signing key: back up or restore").clicked() {
                            form.key_page = Some(KeyPage::default());
                        }
                    });
                });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Players can read your scripts. Keep passwords and API keys out.")
                    .size(13.0)
                    .color(theme::MUTED),
            );
            ui.add_space(6.0);
            export_steps(ui, form.stage, form.failed);
            let problem = form.options().validate().err();
            if let Some(problem) = &problem {
                export_notice(ui, problem, true);
            } else if !form.status.is_empty() {
                export_notice(ui, &form.status, form.failed);
            }
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                let gap = ui.spacing().item_spacing.x;
                let downloads = cfg!(target_os = "android") && form.saved;
                let close_w = 110.0;
                let extra_w = if downloads { 150.0 + gap } else { 0.0 };
                let build_w = DIALOG_W - close_w - gap - extra_w;
                if export_button(ui, "Close", close_w, false) {
                    close = true;
                }
                #[cfg(target_os = "android")]
                if downloads && export_button(ui, "Open Downloads", 150.0, false) {
                    if let Err(error) = crate::android_save::open_downloads() {
                        form.status = error;
                        form.failed = true;
                    }
                }
                let ready = !busy && problem.is_none();
                let label = if busy { "Building..." } else { "Build APK" };
                ui.add_enabled_ui(ready, |ui| {
                    if export_button(ui, label, build_w, true) {
                        form.failed = false;
                        form.saved = false;
                        form.stage = 0;
                        match &st.data_dir {
                            Some(dir) => {
                                form.status = "Starting...".into();
                                form.job = Some(export_job::spawn(
                                    st.scene.clone(),
                                    form.options(),
                                    dir.clone(),
                                ));
                            }
                            None => {
                                form.status = "No writable folder".into();
                                form.failed = true;
                            }
                        }
                    }
                });
            });
        });
    if close {
        st.export_open = false;
    }
}

pub(super) const DIALOG_W: f32 = 440.0;
/// Height of everything around the scrolling fields.
const FIXED_H: f32 = 280.0;
const MIN_FORM_H: f32 = 80.0;

fn export_header(ui: &mut egui::Ui, close: &mut bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 11.0, theme::ACTIVE_BG);
        p.rect_stroke(
            r,
            11.0,
            Stroke::new(1.0, theme::ACCENT_EDGE),
            StrokeKind::Inside,
        );
        Icon::Cube.paint(p, r.center(), 22.0, Color32::WHITE);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new("Export APK").size(20.0).strong());
            ui.label(
                RichText::new("Package this world for Android")
                    .size(13.0)
                    .color(theme::MUTED),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::close_button(ui) {
                *close = true;
            }
        });
    });
}

pub(super) fn export_field(
    ui: &mut egui::Ui,
    label: &str,
    text: &mut String,
    hint: &str,
    width: f32,
    secret: bool,
) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.label(RichText::new(label).size(13.0).color(theme::MUTED));
        let (rect, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
        ui.painter().rect_filled(rect, 10.0, theme::FIELD_BG);
        let edit_rect = rect.shrink2(vec2(12.0, 1.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(edit_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().interact_size = edit_rect.size();
        let response = child.add_sized(
            edit_rect.size(),
            egui::TextEdit::singleline(text)
                .password(secret)
                .hint_text(RichText::new(hint).color(theme::MUTED))
                .font(FontId::proportional(15.0))
                .margin(egui::Margin::ZERO)
                .align(Align2::LEFT_CENTER)
                .frame(Frame::NONE),
        );
        let edge = if response.has_focus() {
            theme::ACCENT
        } else {
            theme::LINE
        };
        ui.painter()
            .rect_stroke(rect, 10.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    });
}

/// Icon row: preview, upload, and optional background.
fn export_icon(ui: &mut egui::Ui, form: &mut ExportForm) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        ui.painter().rect_filled(rect, 12.0, theme::FIELD_BG);
        match form.game_icon() {
            Some(icon) => {
                if form
                    .preview
                    .as_ref()
                    .is_none_or(|(drawn, _)| *drawn != icon)
                {
                    let image =
                        egui::ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &icon.rgba());
                    let texture =
                        ui.ctx()
                            .load_texture("export_icon", image, egui::TextureOptions::LINEAR);
                    form.preview = Some((icon, texture));
                }
                if let Some((_, texture)) = &form.preview {
                    egui::Image::new(texture).paint_at(ui, rect);
                }
            }
            None => {
                Icon::Cube.paint(ui.painter(), rect.center(), 28.0, Color32::WHITE);
            }
        }
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut form.custom, false, "Default");
                if form.picked.is_some() {
                    ui.selectable_value(&mut form.custom, true, "My icon");
                }
                if ui.button("Upload image").clicked() {
                    #[cfg(target_os = "android")]
                    let opened = crate::android_save::pick_icon();
                    #[cfg(not(target_os = "android"))]
                    let opened: Result<(), String> = Err("Upload works on Android only".into());
                    match opened {
                        Ok(()) => form.picking = true,
                        Err(error) => {
                            form.status = error;
                            form.failed = true;
                        }
                    }
                }
            });
            ui.add_enabled_ui(form.game_icon().is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut form.background, "Background");
                    if !form.background {
                        return;
                    }
                    for (index, [r, g, b]) in COLORS.into_iter().enumerate() {
                        let (dot, response) =
                            ui.allocate_exact_size(vec2(30.0, 26.0), Sense::click());
                        ui.painter()
                            .circle_filled(dot.center(), 10.0, Color32::from_rgb(r, g, b));
                        if form.color == index {
                            ui.painter().circle_stroke(
                                dot.center(),
                                12.0,
                                Stroke::new(2.0, theme::ACCENT),
                            );
                        }
                        if response.clicked() {
                            form.color = index;
                        }
                    }
                });
            });
        });
    });
}

/// Build pipeline: `done` stages are green, a failure marks the next.
fn export_steps(ui: &mut egui::Ui, done: usize, failed: bool) {
    const STEPS: [&str; 5] = ["Check", "Compile", "Package", "Align", "Sign"];
    let (rect, _) = ui.allocate_exact_size(vec2(DIALOG_W, 42.0), Sense::hover());
    let p = ui.painter();
    let step_w = rect.width() / STEPS.len() as f32;
    let y = rect.top() + 9.0;
    for (i, label) in STEPS.iter().enumerate() {
        let x = rect.left() + step_w * (i as f32 + 0.5);
        let color = if i < done {
            theme::GREEN
        } else if failed && i == done {
            theme::RED
        } else {
            theme::LINE_2
        };
        if i + 1 < STEPS.len() {
            let line = if i + 1 < done {
                theme::GREEN
            } else {
                theme::LINE
            };
            p.line_segment(
                [pos2(x + 11.0, y), pos2(x + step_w - 11.0, y)],
                Stroke::new(2.0, line),
            );
        }
        p.circle_filled(pos2(x, y), 6.0, color);
        p.text(
            pos2(x, y + 22.0),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.0),
            theme::MUTED,
        );
    }
}

pub(super) fn export_notice(ui: &mut egui::Ui, status: &str, failed: bool) {
    let (fill, edge) = if !failed {
        (theme::GREEN_BG, theme::GREEN_EDGE)
    } else {
        (theme::RED_BG, theme::RED_EDGE)
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(10.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(DIALOG_W - 22.0);
            ui.label(RichText::new(status).size(13.0).color(theme::TEXT));
        });
}

pub(super) fn export_button(ui: &mut egui::Ui, label: &str, width: f32, primary: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let (mut fill, edge) = if primary {
        (theme::TAB_BLUE, theme::ACCENT)
    } else {
        (theme::PANEL_2, theme::LINE)
    };
    if response.hovered() {
        fill = theme::lift(fill);
    }
    let rect = if response.is_pointer_button_down_on() {
        rect.shrink(1.5)
    } else {
        rect
    };
    let p = ui.painter();
    p.rect_filled(rect, 10.0, fill);
    p.rect_stroke(rect, 10.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(15.0),
        theme::TEXT,
    );
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_package_is_valid() {
        for name in ["Coin Rush", "123", "", "Laro ni Juan 2"] {
            let mut form = ExportForm {
                name: "x".into(),
                package: suggest_package(name),
                version: "1".into(),
                code: 1,
                ..Default::default()
            };
            assert!(form.options().validate().is_ok(), "{name}");
            let text = form.store();
            form.restore(&text);
            assert_eq!(form.package, suggest_package(name));
        }
    }
}
