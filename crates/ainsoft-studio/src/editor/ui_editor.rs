//! UI workspace: game HUD canvas editor.

use egui::{vec2, Align2, Color32, FontId, RichText, ScrollArea, Stroke};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState};

const PALETTE: [(&str, &[&str]); 3] = [
    (
        "Basic",
        &[
            "Label",
            "Button",
            "Image",
            "Panel",
            "Checkbox",
            "Slider",
            "Text Input",
        ],
    ),
    (
        "HUD",
        &[
            "Score",
            "Health Bar",
            "Timer",
            "Mana Bar",
            "Ammo",
            "Minimap",
            "Crosshair",
        ],
    ),
    (
        "Controls",
        &[
            "Joystick",
            "Jump Button",
            "Pause Button",
            "Attack Button",
            "Interact Button",
        ],
    ),
];

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(12.0)
        .inner_margin(14.0)
}

fn default_text(kind: &str, number: usize) -> String {
    match kind {
        "Score" => "Score: 0".into(),
        "Health Bar" => "HP 100/100".into(),
        "Mana Bar" => "MP 100/100".into(),
        "Timer" => "00:00".into(),
        "Ammo" => "30 / 90".into(),
        "Crosshair" => "+".into(),
        "Joystick" => "Joystick".into(),
        "Jump Button" => "Jump".into(),
        "Pause Button" => "II".into(),
        "Attack Button" => "Attack".into(),
        "Interact Button" => "Use".into(),
        other => format!("{other} {number}"),
    }
}

/// Palette card: painted icon tile on the left, name on the right.
fn item_card(ui: &mut egui::Ui, name: &str) -> bool {
    let size = vec2(ui.available_width(), 58.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    let (fill, edge) = if resp.hovered() {
        (theme::HOVER, theme::ACCENT)
    } else {
        (theme::PANEL_2, theme::LINE)
    };
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let tile = egui::Rect::from_min_size(rect.min + vec2(9.0, 9.0), vec2(52.0, 40.0));
    painter.rect_filled(tile, 6.0, theme::BG);
    let m = tile.center();
    let blue = theme::ACCENT;
    let line = Stroke::new(1.5, blue);
    let text = |s: &str| {
        painter.text(
            m,
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(14.0),
            blue,
        );
    };
    match name {
        "Label" => text("Aa"),
        "Score" => text("100"),
        "Timer" => text("00:00"),
        "Ammo" => text("30"),
        "Checkbox" => {
            let b = egui::Rect::from_center_size(m, vec2(22.0, 22.0));
            painter.rect_stroke(b, 4.0, line, egui::StrokeKind::Inside);
            painter.line_segment([m + vec2(-6.0, 0.0), m + vec2(-2.0, 5.0)], line);
            painter.line_segment([m + vec2(-2.0, 5.0), m + vec2(7.0, -5.0)], line);
        }
        "Text Input" => text("ab|"),
        "Crosshair" => text("+"),
        "Health Bar" | "Mana Bar" | "Slider" => {
            let bar = egui::Rect::from_center_size(m, vec2(36.0, 8.0));
            painter.rect_stroke(bar, 4.0, line, egui::StrokeKind::Outside);
            let filled = egui::Rect::from_min_size(bar.min, vec2(24.0, 8.0));
            painter.rect_filled(filled, 4.0, blue);
        }
        "Image" | "Panel" | "Minimap" => {
            let frame = egui::Rect::from_center_size(m, vec2(32.0, 26.0));
            painter.rect_stroke(frame, 3.0, line, egui::StrokeKind::Inside);
            if name != "Panel" {
                painter.circle_filled(m + vec2(7.0, -5.0), 2.5, blue);
            }
        }
        "Button" => {
            let pill = egui::Rect::from_center_size(m, vec2(36.0, 18.0));
            painter.rect_stroke(pill, 9.0, line, egui::StrokeKind::Inside);
            painter.line_segment([m - vec2(8.0, 0.0), m + vec2(8.0, 0.0)], line);
        }
        _ => {
            painter.circle_stroke(m, 15.0, line);
            match name {
                "Joystick" => {
                    painter.circle_filled(m, 6.0, blue);
                }
                "Jump Button" => text("^"),
                "Pause Button" => text("II"),
                "Attack Button" => text("A"),
                _ => text("E"),
            }
        }
    }
    painter.text(
        egui::pos2(tile.right() + 12.0, m.y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        theme::TEXT,
    );
    resp.clicked()
}

fn add_dialog(ui: &mut egui::Ui, st: &mut EditorState) {
    let search_id = egui::Id::unique("ui_palette_search");
    let mut search: String = ui.data_mut(|d| d.get_temp(search_id)).unwrap_or_default();
    let modal = egui::Modal::new(egui::Id::unique("add_element")).show(ui.ctx(), |ui| {
        ui.set_width(640.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Add element").size(18.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::close_button(ui) {
                    st.show_ui_add = false;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .hint_text("Search elements")
                        .desired_width(200.0),
                );
            });
        });
        ui.add_space(10.0);
        ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
            ui.columns(3, |columns| {
                for (ui, (section, items)) in columns.iter_mut().zip(PALETTE) {
                    ui.label(RichText::new(section).size(13.0).color(theme::MUTED));
                    let needle = search.to_lowercase();
                    for name in items.iter().filter(|n| n.to_lowercase().contains(&needle)) {
                        if item_card(ui, name) {
                            let text = default_text(name, st.scene.ui_elements.len() + 1);
                            st.scene.ui_elements.push((
                                (*name).into(),
                                text,
                                50.0,
                                50.0,
                                1.0,
                                1.0,
                                true,
                            ));
                            st.show_ui_add = false;
                        }
                    }
                }
            });
        });
    });
    if modal.should_close() {
        st.show_ui_add = false;
    }
    ui.data_mut(|d| d.insert_temp(search_id, search));
}

fn preview(ui: &mut egui::Ui, kind: &str, text: &str) {
    let bar = |color: Color32| {
        egui::ProgressBar::new(1.0)
            .text(text.to_owned())
            .fill(color)
            .desired_width(240.0)
    };
    match kind {
        "Health Bar" => {
            ui.add(bar(Color32::from_rgb(190, 50, 70)));
        }
        "Mana Bar" => {
            ui.add(bar(Color32::from_rgb(45, 100, 200)));
        }
        "Checkbox" => {
            ui.checkbox(&mut false, text);
        }
        "Slider" => {
            ui.add(egui::Slider::new(&mut 0.5_f32, 0.0..=1.0).text(text));
        }
        "Image" | "Panel" | "Minimap" | "Text Input" => {
            card().show(ui, |ui| {
                let height = if kind == "Text Input" { 18.0 } else { 80.0 };
                ui.set_min_size(vec2(180.0, height));
                ui.label(text);
            });
        }
        k if k.contains("Button") => {
            let _ = ui.add_sized(vec2(220.0, 48.0), egui::Button::new(text));
        }
        _ => {
            ui.label(RichText::new(text).size(24.0).strong());
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("UI Canvas").size(20.0).strong());
                    let hint = RichText::new("Design your game HUD").size(13.0);
                    ui.label(hint.color(theme::MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let add = RichText::new("+ Add element").color(Color32::WHITE);
                    if ui.add(egui::Button::new(add).fill(theme::ACCENT)).clicked() {
                        st.show_ui_add = true;
                    }
                });
            });
            if st.show_ui_add {
                add_dialog(ui, st);
            }
            ui.add_space(12.0);
            let height = ui.available_height() - 8.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(300.0, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card().show(ui, |ui| {
                            ui.label(RichText::new("Elements").color(theme::MUTED));
                            // Keep the panel full size when the list is empty.
                            ui.set_min_size(vec2(270.0, ui.available_height()));
                            let mut action = None;
                            ScrollArea::vertical().id_salt("elements").show(ui, |ui| {
                                for (i, (kind, text, x, y, scale, opacity, visible)) in
                                    st.scene.ui_elements.iter_mut().enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(kind.as_str()).color(theme::ACCENT));
                                        if ui.small_button("Up").clicked() {
                                            action = Some((i, 0));
                                        }
                                        for (icon, code) in [(Icon::Duplicate, 1), (Icon::Trash, 2)]
                                        {
                                            let size = vec2(28.0, 28.0);
                                            let tone = widgets::Tone::Plain;
                                            if widgets::icon_button(
                                                ui, icon, size, tone, false, true,
                                            )
                                            .clicked()
                                            {
                                                action = Some((i, code));
                                            }
                                        }
                                    });
                                    ui.text_edit_singleline(text);
                                    ui.horizontal(|ui| {
                                        for (label, ax, ay) in [
                                            ("TL", 3.0, 5.0),
                                            ("TR", 82.0, 5.0),
                                            ("C", 42.0, 45.0),
                                            ("BL", 3.0, 82.0),
                                            ("BR", 82.0, 82.0),
                                        ] {
                                            if ui.small_button(label).clicked() {
                                                *x = ax;
                                                *y = ay;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("X");
                                        ui.add(egui::Slider::new(x, 0.0..=100.0).suffix("%"));
                                        ui.label("Y");
                                        ui.add(egui::Slider::new(y, 0.0..=100.0).suffix("%"));
                                        ui.label("S");
                                        ui.add(egui::Slider::new(scale, 0.4..=3.0));
                                        ui.label("O");
                                        ui.add(egui::Slider::new(opacity, 0.0..=1.0));
                                        ui.checkbox(visible, "Show");
                                    });
                                    ui.add_space(8.0);
                                }
                            });
                            let list = &mut st.scene.ui_elements;
                            match action {
                                Some((i, 0)) if i > 0 => list.swap(i, i - 1),
                                Some((i, 1)) => {
                                    let copy = list[i].clone();
                                    list.insert(i + 1, copy);
                                }
                                Some((i, 2)) => {
                                    list.remove(i);
                                }
                                _ => {}
                            }
                        });
                    },
                );
                ui.add_space(12.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card().show(ui, |ui| {
                            ui.label(
                                RichText::new("Preview · Phone 1604x720 · DPI shortest side")
                                    .color(theme::MUTED),
                            );
                            let size = vec2(ui.available_width(), ui.available_height());
                            let (canvas, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            let painter = ui.painter_at(canvas);
                            let safe = canvas.shrink2(vec2(36.0, 24.0));
                            painter.rect_stroke(
                                safe,
                                8.0,
                                Stroke::new(1.0, theme::ACCENT),
                                egui::StrokeKind::Inside,
                            );
                            painter.text(
                                safe.left_top() + vec2(8.0, 4.0),
                                Align2::LEFT_TOP,
                                "Safe zone",
                                FontId::proportional(12.0),
                                theme::ACCENT,
                            );
                            painter.rect_stroke(
                                canvas,
                                8.0,
                                Stroke::new(1.0, theme::LINE),
                                egui::StrokeKind::Inside,
                            );
                            for (kind, text, x, y, scale, _opacity, _visible) in
                                &mut st.scene.ui_elements
                            {
                                let pos = egui::pos2(
                                    canvas.left() + canvas.width() * *x / 100.0,
                                    canvas.top() + canvas.height() * *y / 100.0,
                                );
                                let rect = egui::Rect::from_min_size(
                                    pos,
                                    vec2(170.0 * *scale, 52.0 * *scale),
                                );
                                let resp = ui.interact(
                                    rect,
                                    egui::Id::unique(("ui_gizmo", kind.as_str(), text.as_str())),
                                    egui::Sense::drag(),
                                );
                                if resp.dragged() {
                                    let d = resp.drag_delta();
                                    *x = (*x + d.x / canvas.width() * 100.0).clamp(0.0, 92.0);
                                    *y = (*y + d.y / canvas.height() * 100.0).clamp(0.0, 90.0);
                                }
                                painter.rect_filled(rect, 10.0, theme::PANEL_2);
                                painter.rect_stroke(
                                    rect,
                                    10.0,
                                    Stroke::new(
                                        1.5,
                                        if resp.dragged() || resp.hovered() {
                                            theme::ACCENT
                                        } else {
                                            theme::LINE
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                // Gizmo arrows: X right, Y down.
                                painter.arrow(
                                    rect.left_top(),
                                    vec2(44.0, 0.0),
                                    Stroke::new(2.5, egui::Color32::from_rgb(240, 82, 107)),
                                );
                                painter.arrow(
                                    rect.left_top(),
                                    vec2(0.0, 44.0),
                                    Stroke::new(2.5, egui::Color32::from_rgb(74, 222, 128)),
                                );
                                // Scale handle bottom-right corner.
                                let handle = egui::Rect::from_center_size(
                                    rect.right_bottom(),
                                    vec2(44.0, 44.0),
                                );
                                let hresp = ui.interact(
                                    handle,
                                    egui::Id::unique(("ui_scale", kind.as_str(), text.as_str())),
                                    egui::Sense::drag(),
                                );
                                if hresp.dragged() {
                                    *scale =
                                        (*scale + hresp.drag_delta().x / 170.0).clamp(0.4, 3.0);
                                }
                                painter.rect_filled(handle, 6.0, theme::ACCENT);
                                painter.text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    text.as_str(),
                                    FontId::proportional(16.0),
                                    theme::TEXT_SOFT,
                                );
                            }
                        });
                    },
                );
            });
        });
}
