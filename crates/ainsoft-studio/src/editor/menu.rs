//! Desktop-style context menu rows: icon, label, full-width highlight.

use egui::{pos2, vec2, Align2, FontId, Sense, Stroke, Ui};

use super::icons::Icon;
use super::theme;

pub(crate) const WIDTH: f32 = 188.0;

/// One menu row. Returns true when tapped; the menu then closes.
pub(crate) fn item(ui: &mut Ui, icon: Icon, label: &str, danger: bool) -> bool {
    ui.set_min_width(WIDTH);
    let (rect, resp) = ui.allocate_exact_size(vec2(WIDTH, 32.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() || resp.is_pointer_button_down_on() {
        p.rect_filled(rect, 6.0, theme::HOVER);
    }
    let color = if danger { theme::RED } else { theme::TEXT };
    icon.paint(p, pos2(rect.left() + 16.0, rect.center().y), 15.0, color);
    p.text(
        pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
    let tapped = resp.clicked();
    if tapped {
        ui.close();
    }
    tapped
}

pub(crate) fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, 7.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, theme::LINE),
    );
}

/// "Move <name>" following the pointer while dragging.
pub(crate) fn drag_ghost(ui: &Ui, name: &str) {
    let Some(at) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("drag_ghost"));
    let p = ui.ctx().layer_painter(layer);
    let galley = p.layout_no_wrap(
        format!("Move {name}"),
        FontId::proportional(14.0),
        theme::TEXT,
    );
    let rect = egui::Rect::from_min_size(at + vec2(14.0, -34.0), galley.size() + vec2(20.0, 12.0));
    p.rect_filled(rect, 8.0, theme::ACTIVE_BG);
    p.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.5, theme::ACCENT),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.min + vec2(10.0, 6.0), galley, theme::TEXT);
}
