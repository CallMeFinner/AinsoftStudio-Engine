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
        ui.spacing_mut().interact_size.y = 44.0;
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
        ui.spacing_mut().interact_size.y = 44.0;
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
        ui.label("Nudge");
        ui.horizontal_wrapped(|ui| {
            for (name, dx, dy) in [
                ("Left", -0.5, 0.0),
                ("Right", 0.5, 0.0),
                ("Up", 0.0, -0.5),
                ("Down", 0.0, 0.5),
            ] {
                if ui.button(name).clicked() {
                    e.2 = (e.2 + dx).clamp(0.0, 100.0);
                    e.3 = (e.3 + dy).clamp(0.0, 100.0);
                }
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

/// Draws one HUD element and returns its bounds. The canvas and Play mode
/// both use this, so what is edited is what the player sees.
/// `k` is pixels per unit of the 1604x720 design screen, times the scale.
pub(crate) fn draw_element(
    p: &egui::Painter,
    kind: &str,
    text: &str,
    pos: egui::Pos2,
    k: f32,
    alpha: f32,
) -> egui::Rect {
    let fade = |c: Color32| c.gamma_multiply(alpha);
    let font = |size: f32| FontId::proportional((size * k).max(1.0));
    let edge = Stroke::new((1.5 * k).max(1.0), fade(theme::LINE_2));
    let boxed = |r: egui::Rect, round: f32| {
        p.rect_filled(r, round * k, fade(theme::PANEL_2));
        p.rect_stroke(r, round * k, edge, egui::StrokeKind::Inside);
    };
    let label = |at: egui::Pos2, align: Align2, size: f32| {
        p.text(at, align, text, font(size), fade(theme::TEXT_SOFT))
    };
    let corner = |w: f32, h: f32| egui::Rect::from_min_size(pos, vec2(w, h) * k);
    match kind {
        "Joystick" => {
            p.circle_filled(pos, 52.0 * k, fade(theme::PANEL_2.gamma_multiply(0.7)));
            p.circle_stroke(pos, 52.0 * k, Stroke::new(2.0 * k, fade(theme::TEXT_SOFT)));
            p.circle_filled(pos, 22.0 * k, fade(theme::TEXT_SOFT));
            egui::Rect::from_center_size(pos, vec2(104.0, 104.0) * k)
        }
        "Crosshair" => {
            for d in [
                vec2(18.0, 0.0),
                vec2(-18.0, 0.0),
                vec2(0.0, 18.0),
                vec2(0.0, -18.0),
            ] {
                p.line_segment(
                    [pos + d * 0.4 * k, pos + d * k],
                    Stroke::new(2.0 * k, fade(theme::TEXT_SOFT)),
                );
            }
            egui::Rect::from_center_size(pos, vec2(36.0, 36.0) * k)
        }
        k2 if k2.contains("Button") => {
            let r = egui::Rect::from_center_size(pos, vec2(120.0, 52.0) * k);
            boxed(r, 26.0);
            label(pos, Align2::CENTER_CENTER, 17.0);
            r
        }
        "Health Bar" | "Mana Bar" | "Slider" => {
            let fill = match kind {
                "Health Bar" => Color32::from_rgb(214, 62, 80),
                "Mana Bar" => Color32::from_rgb(58, 120, 220),
                _ => theme::ACCENT,
            };
            let r = corner(220.0, 24.0);
            p.rect_filled(r, 12.0 * k, fade(fill));
            label(r.center(), Align2::CENTER_CENTER, 14.0);
            r
        }
        "Minimap" => {
            let r = corner(146.0, 110.0);
            boxed(r, 12.0);
            p.circle_filled(r.center(), 5.0 * k, fade(theme::ACCENT));
            r
        }
        "Panel" => {
            let r = corner(260.0, 120.0);
            boxed(r, 12.0);
            label(pos + vec2(14.0, 12.0) * k, Align2::LEFT_TOP, 16.0);
            r
        }
        "Checkbox" => {
            p.rect_stroke(
                corner(24.0, 24.0),
                6.0 * k,
                Stroke::new(2.0 * k, fade(theme::ACCENT)),
                egui::StrokeKind::Inside,
            );
            label(pos + vec2(34.0, 0.0) * k, Align2::LEFT_TOP, 18.0).union(corner(24.0, 24.0))
        }
        _ => label(pos, Align2::LEFT_TOP, 24.0),
    }
}

fn canvas(ui: &mut egui::Ui, st: &mut EditorState, sel: &mut usize) {
    ui.label(RichText::new("Drag to move. Pinch or pull a corner to resize.").color(theme::MUTED));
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
    let (pinch, fingers) = ui.input(|i| (i.zoom_delta(), i.multi_touch().is_some()));
    let mut selected = None;
    let joystick = st.scene.ui_elements.get(*sel).filter(|e| e.0 == "Joystick");
    let zone = joystick.map(|e| {
        let around = [e.2 * 16.04 - 153.0, e.3 * 7.2 - 123.0, 306.0, 246.0];
        st.scene.joystick_zone.unwrap_or(around)
    });
    let zone_rect = |z: [f32; 4]| {
        egui::Rect::from_min_size(screen.min + vec2(z[0], z[1]) * k, vec2(z[2], z[3]) * k)
    };
    if let Some(mut z) = zone {
        let r = zone_rect(z);
        let body = ui.interact(r, egui::Id::unique("ui_zone"), egui::Sense::drag());
        if body.dragged() {
            z[0] += body.drag_delta().x / k;
            z[1] += body.drag_delta().y / k;
            z[0] = z[0].clamp(0.0, (1604.0 - z[2]).max(0.0));
            z[1] = z[1].clamp(0.0, (720.0 - z[3]).max(0.0));
            st.scene.joystick_zone = Some(z);
        }
        p.rect_filled(r, 0.0, theme::GREEN.gamma_multiply(0.08));
        p.rect_stroke(
            r,
            0.0,
            Stroke::new(1.5, theme::GREEN),
            egui::StrokeKind::Inside,
        );
    }
    for (i, (kind, text, x, y, scale, opacity, visible)) in
        st.scene.ui_elements.iter_mut().enumerate()
    {
        let pos = screen.min + vec2(screen.width() * *x, screen.height() * *y) / 100.0;
        // Hidden elements stay faintly visible so they can be picked.
        let alpha = if *visible { (*opacity).max(0.15) } else { 0.15 };
        let rect = draw_element(&p, kind, text, pos, k * *scale, alpha);
        // Small elements still get a finger-sized touch target.
        let touch = egui::Rect::from_center_size(rect.center(), rect.size().max(vec2(48.0, 48.0)));
        let resp = ui.interact(
            touch,
            egui::Id::unique(("ui_item", i)),
            egui::Sense::click_and_drag(),
        );
        if resp.clicked() || resp.drag_started() {
            *sel = i;
        }
        if resp.dragged() && !fingers {
            let d = resp.drag_delta();
            *x = (*x + d.x / screen.width() * 100.0).clamp(0.0, 100.0);
            *y = (*y + d.y / screen.height() * 100.0).clamp(0.0, 100.0);
        }
        if *sel == i {
            if fingers {
                *scale = (*scale * pinch).clamp(0.4, 3.0);
            }
            selected = Some(rect.expand(4.0));
        }
    }
    // Handles are drawn last so nothing can cover them.
    if let Some(mut z) = zone.map(|z| st.scene.joystick_zone.unwrap_or(z)) {
        for (n, (sx, sy)) in HANDLES.into_iter().enumerate() {
            let r = zone_rect(z);
            let at = r.center() + vec2(r.width() * sx, r.height() * sy) / 2.0;
            let d = handle(ui, &p, at, ("ui_zone_handle", n), (sx, sy), theme::GREEN) / k;
            if d == egui::Vec2::ZERO {
                continue;
            }
            // Dragging a left or top handle moves that edge only.
            for (axis, side, delta) in [(0, sx, d.x), (1, sy, d.y)] {
                if side != 0.0 {
                    let size = (z[axis + 2] + delta * side).clamp(120.0, [1604.0, 720.0][axis]);
                    if side < 0.0 {
                        z[axis] += z[axis + 2] - size;
                    }
                    z[axis + 2] = size;
                }
            }
            st.scene.joystick_zone = Some(z);
        }
        let text = format!("Joystick zone {:.0} x {:.0}", z[2], z[3]);
        p.text(
            zone_rect(z).left_bottom() + vec2(12.0, -9.0),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(13.0),
            theme::GREEN,
        );
    }
    if let (Some(rect), Some(e)) = (selected, st.scene.ui_elements.get_mut(*sel)) {
        p.rect_stroke(
            rect,
            8.0,
            Stroke::new(2.0, theme::ACCENT),
            egui::StrokeKind::Outside,
        );
        let text = format!("{}  {:.0}%", e.0, e.4 * 100.0);
        p.text(
            rect.center_top() - vec2(0.0, 12.0),
            Align2::CENTER_BOTTOM,
            text,
            FontId::proportional(13.0),
            theme::ACCENT,
        );
        for (n, (sx, sy)) in HANDLES.into_iter().enumerate() {
            // Elements keep their shape, so only the corners resize them.
            if sx == 0.0 || sy == 0.0 {
                continue;
            }
            let at = rect.center() + vec2(rect.width() * sx, rect.height() * sy) / 2.0;
            let d = handle(ui, &p, at, ("ui_size", n), (sx, sy), theme::ACCENT);
            e.4 = (e.4 + (d.x * sx + d.y * sy) / 150.0).clamp(0.4, 3.0);
        }
    }
}

const HANDLES: [(f32, f32); 8] = [
    (-1.0, -1.0),
    (0.0, -1.0),
    (1.0, -1.0),
    (1.0, 0.0),
    (1.0, 1.0),
    (0.0, 1.0),
    (-1.0, 1.0),
    (-1.0, 0.0),
];

/// A round corner or pill-shaped edge handle. Returns how far it was dragged.
fn handle(
    ui: &mut egui::Ui,
    p: &egui::Painter,
    at: egui::Pos2,
    id: (&str, usize),
    side: (f32, f32),
    color: Color32,
) -> egui::Vec2 {
    let hit = egui::Rect::from_center_size(at, vec2(36.0, 36.0));
    let resp = ui.interact(hit, egui::Id::unique(id), egui::Sense::drag());
    let grow = if resp.dragged() { 1.35 } else { 1.0 };
    let size = match side {
        (0.0, _) => vec2(28.0, 10.0),
        (_, 0.0) => vec2(10.0, 28.0),
        _ => vec2(18.0, 18.0),
    } * grow;
    let r = egui::Rect::from_center_size(at, size);
    let round = size.min_elem() / 2.0;
    p.rect_filled(r, round, color);
    p.rect_stroke(
        r,
        round,
        Stroke::new(2.0, Color32::WHITE),
        egui::StrokeKind::Inside,
    );
    resp.drag_delta()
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
