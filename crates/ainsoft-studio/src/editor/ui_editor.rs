//! UI workspace: game HUD canvas editor.

use egui::{vec2, Align2, Color32, FontId, RichText, ScrollArea, Stroke};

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

fn pane() -> egui::Frame {
    egui::Frame::new().fill(theme::PANEL).inner_margin(10.0)
}

fn heading(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(14.0).strong());
    ui.separator();
}

fn hierarchy(ui: &mut egui::Ui, st: &mut EditorState, sel: &mut usize) {
    heading(ui, "Hierarchy");
    let add = RichText::new("+ Add element").color(Color32::WHITE);
    let width = ui.available_width();
    if ui
        .add_sized(
            vec2(width, 36.0),
            egui::Button::new(add).fill(theme::ACCENT),
        )
        .clicked()
    {
        st.show_ui_add = true;
    }
    ScrollArea::vertical().id_salt("ui_tree").show(ui, |ui| {
        for (i, e) in st.scene.ui_elements.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut e.6, "");
                if ui.selectable_label(*sel == i, e.0.as_str()).clicked() {
                    *sel = i;
                }
            });
        }
    });
}

fn details(ui: &mut egui::Ui, st: &mut EditorState, sel: &mut usize) {
    heading(ui, "Details");
    let list = &mut st.scene.ui_elements;
    let Some(e) = list.get_mut(*sel) else {
        ui.label(RichText::new("Add an element to edit it.").color(theme::MUTED));
        return;
    };
    let mut action = 0;
    ScrollArea::vertical().id_salt("ui_details").show(ui, |ui| {
        ui.label(RichText::new(e.0.as_str()).color(theme::ACCENT));
        ui.text_edit_singleline(&mut e.1);
        ui.add_space(6.0);
        ui.label("Anchor");
        ui.horizontal_wrapped(|ui| {
            for (name, x, y) in [
                ("TL", 3.0, 5.0),
                ("TR", 82.0, 5.0),
                ("C", 42.0, 45.0),
                ("BL", 3.0, 82.0),
                ("BR", 82.0, 82.0),
            ] {
                if ui.button(name).clicked() {
                    (e.2, e.3) = (x, y);
                }
            }
        });
        egui::Grid::new("ui_transform")
            .num_columns(2)
            .show(ui, |ui| {
                for (name, value, min, max, step) in [
                    ("X %", &mut e.2, 0.0, 100.0, 0.25),
                    ("Y %", &mut e.3, 0.0, 100.0, 0.25),
                    ("Scale", &mut e.4, 0.4, 3.0, 0.01),
                    ("Opacity", &mut e.5, 0.0, 1.0, 0.01),
                ] {
                    ui.label(name);
                    let drag = egui::DragValue::new(value)
                        .range(min..=max)
                        .speed(step)
                        .max_decimals(2);
                    ui.add_sized(vec2(120.0, 32.0), drag);
                    ui.end_row();
                }
            });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (name, code) in [("Move up", 1), ("Duplicate", 2), ("Delete", 3)] {
                if ui.button(name).clicked() {
                    action = code;
                }
            }
        });
    });
    match action {
        1 if *sel > 0 => {
            list.swap(*sel, *sel - 1);
            *sel -= 1;
        }
        2 => {
            let copy = list[*sel].clone();
            *sel += 1;
            list.insert(*sel, copy);
        }
        3 => {
            list.remove(*sel);
            *sel = sel.saturating_sub(1);
        }
        _ => {}
    }
}

fn canvas(ui: &mut egui::Ui, st: &mut EditorState, sel: &mut usize) {
    ui.label(RichText::new("Canvas  1604 x 720").color(theme::MUTED));
    let (area, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let k = (area.width() / 1604.0).min(area.height() / 720.0);
    let screen = egui::Rect::from_center_size(area.center(), vec2(1604.0, 720.0) * k);
    let p = ui.painter_at(area);
    p.rect_filled(screen, 0.0, theme::FIELD_BG);
    for i in 1..16 {
        let x = screen.left() + screen.width() * i as f32 / 16.0;
        p.vline(x, screen.y_range(), Stroke::new(1.0, theme::PANEL_2));
    }
    for i in 1..8 {
        let y = screen.top() + screen.height() * i as f32 / 8.0;
        p.hline(screen.x_range(), y, Stroke::new(1.0, theme::PANEL_2));
    }
    let safe = screen.shrink(screen.height() * 0.05);
    p.rect_stroke(
        safe,
        0.0,
        Stroke::new(1.0, theme::LINE_2),
        egui::StrokeKind::Inside,
    );
    for (i, e) in st.scene.ui_elements.iter_mut().enumerate() {
        let (kind, text, x, y, scale, opacity, visible) = e;
        let pos = screen.min + vec2(screen.width() * *x, screen.height() * *y) / 100.0;
        // Same anchoring as the in-game HUD: round controls are centered.
        let centered = kind.contains("Button") || kind == "Joystick" || kind == "Crosshair";
        let size = *scale
            * match kind.as_str() {
                "Joystick" => vec2(104.0, 104.0),
                "Crosshair" => vec2(36.0, 36.0),
                _ => vec2(150.0, 36.0),
            };
        let rect = if centered {
            egui::Rect::from_center_size(pos, size)
        } else {
            egui::Rect::from_min_size(pos, size)
        };
        let resp = ui.interact(
            rect,
            egui::Id::unique(("ui_item", i)),
            egui::Sense::click_and_drag(),
        );
        if resp.clicked() || resp.drag_started() {
            *sel = i;
        }
        if resp.dragged() {
            let d = resp.drag_delta();
            *x = (*x + d.x / screen.width() * 100.0).clamp(0.0, 100.0);
            *y = (*y + d.y / screen.height() * 100.0).clamp(0.0, 100.0);
        }
        let alpha = if *visible { (*opacity).max(0.15) } else { 0.15 };
        let round = if centered { rect.height() / 2.0 } else { 4.0 };
        p.rect_filled(rect, round, theme::PANEL_2.gamma_multiply(alpha));
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text.as_str(),
            FontId::proportional(14.0),
            theme::TEXT.gamma_multiply(alpha),
        );
        if *sel == i {
            p.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.5, theme::ACCENT),
                egui::StrokeKind::Outside,
            );
            let handle = egui::Rect::from_center_size(rect.right_bottom(), vec2(14.0, 14.0));
            p.rect_filled(handle, 2.0, theme::ACCENT);
            let grab = ui.interact(
                handle.expand(12.0),
                egui::Id::unique(("ui_size", i)),
                egui::Sense::drag(),
            );
            if grab.dragged() {
                *scale = (*scale + grab.drag_delta().x / 150.0).clamp(0.4, 3.0);
            }
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let key = egui::Id::unique("ui_selected");
    let mut sel: usize = ui.data_mut(|d| d.get_temp(key)).unwrap_or(0);
    sel = sel.min(st.scene.ui_elements.len().saturating_sub(1));
    if ui.available_width() > ui.available_height() {
        egui::Panel::left("ui_left")
            .exact_size(230.0)
            .resizable(false)
            .frame(pane())
            .show(ui, |ui| hierarchy(ui, st, &mut sel));
        egui::Panel::right("ui_right")
            .exact_size(270.0)
            .resizable(false)
            .frame(pane())
            .show(ui, |ui| details(ui, st, &mut sel));
    } else {
        egui::Panel::bottom("ui_bottom")
            .exact_size(340.0)
            .resizable(false)
            .frame(pane())
            .show(ui, |ui| {
                ui.columns(2, |c| {
                    hierarchy(&mut c[0], st, &mut sel);
                    details(&mut c[1], st, &mut sel);
                });
            });
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(12.0))
        .show(ui, |ui| canvas(ui, st, &mut sel));
    if st.show_ui_add {
        let before = st.scene.ui_elements.len();
        add_dialog(ui, st);
        if st.scene.ui_elements.len() > before {
            sel = before;
        }
    }
    ui.data_mut(|d| d.insert_temp(key, sel));
}
