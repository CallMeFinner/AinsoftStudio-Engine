//! UI workspace: game HUD canvas editor (labels and buttons).

use egui::{vec2, RichText};

use super::{theme, EditorState};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("UI Canvas").size(20.0).strong());
                    ui.label(
                        RichText::new("Design your game HUD")
                            .size(13.0)
                            .color(theme::MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("+ Add Element").clicked() {
                        st.show_ui_add = !st.show_ui_add;
                    }
                });
            });
            if st.show_ui_add {
                egui::Window::new("Add Element")
                    .collapsible(false)
                    .resizable(false)
                    .default_pos(egui::pos2(520.0, 120.0))
                    .fixed_size(vec2(560.0, 380.0))
                    .show(ui.ctx(), |ui| {
                        ui.label(
                            RichText::new("ADD ELEMENT")
                                .size(12.0)
                                .color(theme::MUTED)
                                .strong(),
                        );
                        ui.add_space(8.0);
                        for (section, items) in [
                            ("BASIC", ["Label", "Button", "Image"]),
                            ("HUD", ["Score", "Health Bar", "Timer"]),
                            ("CONTROLS", ["Joystick", "Jump Button", "Pause Button"]),
                        ] {
                            ui.label(
                                RichText::new(section)
                                    .size(11.0)
                                    .color(theme::ACCENT)
                                    .strong(),
                            );
                            ui.horizontal_wrapped(|ui| {
                                for item in items {
                                    let preview = match item {
                                        "Label" => "Text",
                                        "Button" => "[ Button ]",
                                        "Image" => "[ Image ]",
                                        "Score" => "Score: 0",
                                        "Health Bar" => "HP ██████░░",
                                        "Timer" => "00:00",
                                        "Joystick" => "◯ Joystick",
                                        "Jump Button" => "( Jump )",
                                        _ => "II Pause",
                                    };
                                    if ui
                                        .add_sized(
                                            vec2(160.0, 56.0),
                                            egui::Button::new(format!("{preview}\n{item}")),
                                        )
                                        .clicked()
                                    {
                                        let text = match item {
                                            "Score" => "Score: 0".into(),
                                            "Health Bar" => "HP 100/100".into(),
                                            "Timer" => "00:00".into(),
                                            "Joystick" => "◯".into(),
                                            "Jump Button" => "Jump".into(),
                                            "Pause Button" => "II".into(),
                                            other => {
                                                format!("{other} {}", st.ui_elements.len() + 1)
                                            }
                                        };
                                        st.ui_elements.push((item.into(), text));
                                        st.show_ui_add = false;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                        }
                    });
            }
            ui.add_space(12.0);
            let height = ui.available_height() - 8.0;
            ui.horizontal(|ui| {
                // Elements list.
                ui.allocate_ui(vec2(300.0, height), |ui| {
                    egui::Frame::new()
                        .fill(theme::PANEL)
                        .stroke(egui::Stroke::new(1.0, theme::LINE))
                        .corner_radius(12.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("ELEMENTS")
                                    .size(12.0)
                                    .color(theme::MUTED)
                                    .strong(),
                            );
                            ui.add_space(10.0);
                            if st.ui_elements.is_empty() {
                                ui.label(RichText::new("No elements yet.").color(theme::MUTED));
                            }
                            let mut remove = None;
                            for (i, (kind, text)) in st.ui_elements.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(kind.as_str())
                                            .size(12.0)
                                            .color(theme::ACCENT)
                                            .strong(),
                                    );
                                    if ui.button("x").clicked() {
                                        remove = Some(i);
                                    }
                                });
                                ui.text_edit_singleline(text);
                                ui.add_space(12.0);
                            }
                            if let Some(i) = remove {
                                st.ui_elements.remove(i);
                            }
                        });
                });
                ui.add_space(12.0);
                // Canvas preview.
                ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                    egui::Frame::new()
                        .fill(theme::PANEL)
                        .stroke(egui::Stroke::new(1.0, theme::LINE))
                        .corner_radius(12.0)
                        .inner_margin(20.0)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("PREVIEW")
                                    .size(12.0)
                                    .color(theme::MUTED)
                                    .strong(),
                            );
                            ui.add_space(16.0);
                            if st.ui_elements.is_empty() {
                                ui.label(
                                    RichText::new("Add a Label, Button, or Score.")
                                        .color(theme::MUTED),
                                );
                            }
                            for (kind, text) in &st.ui_elements {
                                if kind.contains("Button") {
                                    let _ = ui.add_sized(
                                        vec2(220.0, 48.0),
                                        egui::Button::new(text.as_str()),
                                    );
                                } else {
                                    ui.label(RichText::new(text.as_str()).size(24.0).strong());
                                }
                                ui.add_space(14.0);
                            }
                        });
                });
            });
        });
}
