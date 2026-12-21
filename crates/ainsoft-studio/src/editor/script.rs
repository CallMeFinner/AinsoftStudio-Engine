//! Script workspace: Aino code editor with line numbers, snippet
//! buttons for touch, and a console.

use egui::{vec2, Color32, FontId, RichText, ScrollArea, TextEdit};

use super::{theme, EditorState};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Script · main.aino").size(17.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("▶ Run").clicked() {
                        run_check(st);
                    }
                });
            });
            ui.add_space(8.0);

            let editing = st.is_editing();
            let lines = st.scene.script.lines().count().max(1);
            let height = (ui.available_height() - 120.0).max(160.0);
            ui.horizontal(|ui| {
                let numbers: String = (1..=lines).map(|n| format!("{n}\n")).collect();
                ui.add_sized(
                    [36.0, height],
                    egui::Label::new(
                        RichText::new(numbers)
                            .font(FontId::monospace(15.0))
                            .color(theme::MUTED),
                    ),
                );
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
                                .desired_width(f32::INFINITY)
                                .interactive(editing),
                        );
                    });
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (label, snippet) in [
                    ("+ move", "    cube move up 1\n"),
                    ("+ spin", "    cube spin y 90\n"),
                    ("+ wait", "    wait 1\n"),
                    ("+ say", "    say hello\n"),
                    ("+ jump", "    cube jump 5\n"),
                    ("+ push", "    cube push right 3\n"),
                ] {
                    if ui.button(label).clicked() {
                        if !st.scene.script.ends_with('\n') {
                            st.scene.script.push('\n');
                        }
                        st.scene.script.push_str(snippet);
                    }
                }
            });

            ui.add_space(8.0);
            let color = if st.script_error {
                Color32::from_rgb(240, 82, 107)
            } else {
                theme::MUTED
            };
            ui.label(
                RichText::new(format!("Console: {}", st.script_console))
                    .size(14.0)
                    .color(color),
            );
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
