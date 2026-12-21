//! Script workspace: Aino code editor with line numbers, and a console.

use egui::{vec2, Color32, FontId, RichText, ScrollArea, TextEdit};

use super::{theme, EditorState};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .stroke(egui::Stroke::new(1.0, theme::LINE))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new("main.aino").size(15.0).strong());
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Run").clicked() {
                        run_check(st);
                    }
                });
            });
            ui.add_space(8.0);

            let editing = st.is_editing();
            let lines = st.scene.script.lines().count().max(1);
            // Editor fills the space; console is a fixed strip below.
            let height =
                (ui.available_height() - if st.show_console { 138.0 } else { 14.0 }).max(160.0);
            ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(
                                (1..=lines).map(|n| format!("{n}\n")).collect::<String>(),
                            )
                            .font(FontId::monospace(15.0))
                            .color(theme::MUTED),
                        );
                        ui.add_sized(
                            [ui.available_width(), height],
                            TextEdit::multiline(&mut st.scene.script)
                                .font(FontId::monospace(15.0))
                                .layouter(&mut |ui, text, wrap| {
                                    let mut job = highlight(text.as_str());
                                    job.wrap.max_width = wrap;
                                    ui.fonts_mut(|f| f.layout_job(job))
                                })
                                .desired_width(f32::INFINITY)
                                .interactive(editing),
                        );
                    });
                });
            });

            if st.show_console {
                ui.add_space(8.0);
                let color = if st.script_error {
                    Color32::from_rgb(240, 82, 107)
                } else {
                    theme::GREEN
                };
                ui.allocate_ui(vec2(ui.available_width(), 122.0), |ui| {
                    egui::Frame::new()
                        .fill(theme::PANEL)
                        .stroke(egui::Stroke::new(1.0, theme::LINE))
                        .corner_radius(10.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.painter().circle_filled(
                                    ui.cursor().min + vec2(5.0, 8.0),
                                    4.0,
                                    color,
                                );
                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new("CONSOLE")
                                        .size(12.0)
                                        .color(theme::MUTED)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Clear").clicked() {
                                            st.script_console = "ready".into();
                                            st.script_error = false;
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            ScrollArea::vertical().max_height(64.0).show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("> {}", st.script_console))
                                        .font(FontId::monospace(14.0))
                                        .color(if st.script_error {
                                            color
                                        } else {
                                            theme::TEXT_SOFT
                                        }),
                                );
                            });
                        });
                });
            }
            let _ = vec2(0.0, 0.0);
        });
}

fn run_check(st: &mut EditorState) {
    match ainsoft_script::parse(&st.scene.script) {
        Ok(program) => {
            let mut preview = st.scene.clone();
            match ainsoft_script::run(&program, &mut preview) {
                Ok(waited) => {
                    st.script_error = false;
                    st.script_console = format!(
                        "ok, {} play block(s), wait {waited:.1}s",
                        program
                            .blocks
                            .iter()
                            .filter(|b| b.event == ainsoft_script::Event::Play)
                            .count()
                    );
                }
                Err(error) => {
                    st.script_error = true;
                    st.script_console = error.to_string();
                }
            }
        }
        Err(error) => {
            st.script_error = true;
            st.script_console = error.to_string();
        }
    }
}

/// Simple Aino syntax colors: keywords amber, strings green,
/// numbers blue, comments muted.
fn highlight(text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::monospace(15.0);
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            job.append(
                line,
                0.0,
                egui::TextFormat::simple(font.clone(), theme::MUTED),
            );
            continue;
        }
        let mut rest = line;
        while !rest.is_empty() {
            let (word, tail) = match rest.find(|c: char| !(c.is_alphanumeric() || c == '_')) {
                Some(0) => rest.split_at(rest.chars().next().map_or(1, |c| c.len_utf8())),
                Some(i) => rest.split_at(i),
                None => (rest, ""),
            };
            let color = match word {
                "node" | "on" | "every" | "if" | "else" | "repeat" | "when" | "start" | "tap"
                | "collide" | "key" => theme::ACCENT,
                "self" | "ui" | "say" | "jump" | "push" | "move" | "spin" | "wait" => {
                    Color32::from_rgb(96, 165, 250)
                }
                w if w.chars().all(|c| c.is_ascii_digit() || c == '.') && !w.is_empty() => {
                    Color32::from_rgb(74, 222, 128)
                }
                _ => theme::TEXT,
            };
            job.append(word, 0.0, egui::TextFormat::simple(font.clone(), color));
            rest = tail;
        }
    }
    job
}
