//! Small custom widgets. They are painted by hand so the look matches
//! the mockup exactly and does not depend on egui's default widget
//! styling.

use std::ops::RangeInclusive;

use egui::{
    pos2, vec2, Align2, Color32, FontId, Frame, Response, RichText, Sense, Stroke, StrokeKind, Ui,
};

use super::icons::Icon;
use super::theme;

pub(crate) fn panel_frame() -> Frame {
    Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(12.0)
}

pub(crate) fn float_frame() -> Frame {
    Frame::new()
        .fill(theme::BAR_BG)
        .stroke(Stroke::new(1.0, theme::LINE_2))
        .corner_radius(12.0)
        .inner_margin(4.0)
}

pub(crate) fn field_frame() -> Frame {
    Frame::new()
        .fill(theme::FIELD_BG)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(8.0)
        .inner_margin(4.0)
}

/// Opaque gutter around side panels (also hides the 3D scene behind them).
pub(crate) fn gutter_frame() -> Frame {
    Frame::new().fill(theme::BG).inner_margin(6.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PillStyle {
    /// Flat, highlighted when selected (viewport tools, bars).
    Tool,
    /// Blue workspace tab.
    Tab,
    /// Bordered button (Save, Persp).
    Outlined,
}

pub(crate) struct Pill<'a> {
    icon: Option<Icon>,
    label: &'a str,
    style: PillStyle,
    selected: bool,
    height: f32,
    chevron: bool,
}

impl<'a> Pill<'a> {
    pub(crate) fn new(label: &'a str) -> Self {
        Self {
            icon: None,
            label,
            style: PillStyle::Tool,
            selected: false,
            height: 34.0,
            chevron: false,
        }
    }
    pub(crate) fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub(crate) fn style(mut self, style: PillStyle) -> Self {
        self.style = style;
        self
    }
    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub(crate) fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub(crate) fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let color = if self.selected {
            Color32::WHITE
        } else {
            theme::TEXT_SOFT
        };
        let galley =
            ui.painter()
                .layout_no_wrap(self.label.to_owned(), FontId::proportional(15.0), color);
        let text_size = galley.size();
        let mut width = 28.0 + text_size.x;
        if self.icon.is_some() {
            width += 26.0;
        }
        if self.chevron {
            width += 22.0;
        }
        let (rect, resp) = ui.allocate_exact_size(vec2(width, self.height), Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let (fill, edge) = match (self.style, self.selected) {
                (PillStyle::Tab, true) => (theme::TAB_BLUE, Some(theme::ACCENT)),
                (_, true) => (theme::ACTIVE_BG, Some(theme::ACCENT_EDGE)),
                (PillStyle::Outlined, false) => (
                    if resp.hovered() {
                        theme::HOVER
                    } else {
                        theme::PANEL_2
                    },
                    Some(theme::LINE),
                ),
                (_, false) => (
                    if resp.hovered() {
                        theme::HOVER
                    } else {
                        Color32::TRANSPARENT
                    },
                    None,
                ),
            };
            p.rect_filled(rect, 9.0, fill);
            if let Some(edge) = edge {
                p.rect_stroke(rect, 9.0, Stroke::new(1.0, edge), StrokeKind::Inside);
            }
            let mut x = rect.left() + 14.0;
            if let Some(icon) = self.icon {
                icon.paint(p, pos2(x + 9.0, rect.center().y), 18.0, color);
                x += 26.0;
            }
            p.galley(pos2(x, rect.center().y - text_size.y / 2.0), galley, color);
            if self.chevron {
                Icon::ChevDown.paint(p, pos2(rect.right() - 20.0, rect.center().y), 14.0, color);
            }
        }
        resp
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Plain,
    Green,
    Red,
}

/// Square-ish icon button (undo, play, menu...).
pub(crate) fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: egui::Vec2,
    tone: Tone,
    active: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (mut fill, edge, fg) = match tone {
        Tone::Plain => (theme::PANEL_2, theme::LINE, theme::TEXT),
        Tone::Green => (theme::GREEN_BG, theme::GREEN_EDGE, theme::GREEN),
        Tone::Red => (theme::RED_BG, theme::RED_EDGE, theme::RED),
    };
    if enabled && resp.hovered() {
        fill = theme::lift(fill);
    }
    let fg = if enabled { fg } else { fg.linear_multiply(0.4) };
    // Active state fades/scales in instead of snapping on.
    let t = ui
        .ctx()
        .animate_value_with_time(
            egui::Id::unique(("icon_button_active", resp.id)),
            if active { 1.0 } else { 0.0 },
            0.18,
        )
        .clamp(0.0, 1.0);
    // Press feedback: shrink while held, spring back on release.
    let press = ui
        .ctx()
        .animate_value_with_time(
            egui::Id::unique(("icon_button_press", resp.id)),
            if resp.is_pointer_button_down_on() {
                1.0
            } else {
                0.0
            },
            0.08,
        )
        .clamp(0.0, 1.0);
    let rect = rect.shrink(2.5 * press);
    let p = ui.painter();
    p.rect_filled(rect, 11.0, fill);
    p.rect_stroke(rect, 11.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    if t > 0.01 {
        p.rect_stroke(
            rect.expand(2.0 * t),
            12.0,
            Stroke::new(1.5, fg.linear_multiply(0.4 * t)),
            StrokeKind::Outside,
        );
    }
    icon.paint(
        p,
        rect.center(),
        size.x * 0.55 * (1.0 + 0.12 * t - 0.1 * press),
        fg,
    );
    resp
}

/// Rounded text field with a leading icon. Fills the available width and
/// is exactly `height` tall.
///
/// Everything is laid out from one fixed rectangle. egui's `TextEdit`
/// enforces the theme's `interact_size` as a minimum height, so letting it
/// size itself inside a smaller frame made the text overflow and sit off
/// centre. Here the edit area is pinned to the field's inner height and its
/// text is centered vertically inside it.
pub(crate) fn search_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    icon: Icon,
    height: f32,
) -> Response {
    let width = ui.available_width().max(60.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, theme::FIELD_BG);
    p.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    icon.paint(
        p,
        pos2(rect.left() + 20.0, rect.center().y),
        18.0,
        theme::MUTED,
    );

    let edit_rect = egui::Rect::from_min_max(
        pos2(rect.left() + 36.0, rect.top() + 1.0),
        pos2(rect.right() - 8.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().interact_size = edit_rect.size();
    child.add_sized(
        edit_rect.size(),
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).color(theme::MUTED))
            .font(FontId::proportional(14.0))
            .margin(egui::Margin::ZERO)
            .align(Align2::LEFT_CENTER)
            .frame(egui::Frame::NONE),
    )
}

/// Tab with an accent underline when selected (Explorer / Files).
pub(crate) fn underline_tab(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let color = if selected { theme::TEXT } else { theme::MUTED };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(16.0), color);
    let gs = galley.size();
    let (rect, resp) = ui.allocate_exact_size(vec2(gs.x + 36.0, 50.0), Sense::click());
    let p = ui.painter();
    p.galley(
        pos2(rect.left() + 18.0, rect.center().y - gs.y / 2.0),
        galley,
        color,
    );
    if selected {
        p.hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(2.0, theme::ACCENT),
        );
    }
    resp
}

/// One X/Y/Z number field with its colored axis badge.
pub(crate) fn axis_field(
    ui: &mut Ui,
    axis: usize,
    value: &mut f32,
    width: f32,
    speed: f32,
    range: Option<RangeInclusive<f32>>,
) -> bool {
    let color = theme::AXIS[axis];
    let letter = ["X", "Y", "Z"][axis];
    let mut changed = false;
    // Frame = 4 px margin + 1 px stroke per side, so the field is exactly `width`.
    let inner = (width - 10.0).max(36.0);
    field_frame().inner_margin(4.0).show(ui, |ui| {
        ui.set_width(inner);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 24.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 5.0, color.linear_multiply(0.18));
            p.rect_stroke(
                r,
                5.0,
                Stroke::new(1.0, color.linear_multiply(0.6)),
                StrokeKind::Inside,
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                letter,
                FontId::proportional(12.0),
                color,
            );

            let v = ui.visuals_mut();
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
            ] {
                w.bg_fill = Color32::TRANSPARENT;
                w.weak_bg_fill = Color32::TRANSPARENT;
                w.bg_stroke = Stroke::NONE;
            }
            let mut drag = egui::DragValue::new(value)
                .speed(speed)
                .fixed_decimals(1)
                .custom_formatter(|n, _| {
                    let text = format!("{n:.1}");
                    if text == "-0.0" {
                        "0.0".to_owned()
                    } else {
                        text
                    }
                });
            if let Some(range) = range {
                drag = drag.range(range);
            }
            let drag_width = (inner - 20.0 - 4.0).max(16.0);
            // The theme's 40 px minimum and 12 px padding made the
            // DragValue wider than its slot, pushing rows off the panel.
            ui.spacing_mut().interact_size = vec2(drag_width, 24.0);
            ui.spacing_mut().button_padding.x = 2.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            changed = ui.add_sized([drag_width, 24.0], drag).changed();
        });
    });
    changed
}

/// Label plus three axis fields. Returns true when any value changed.
pub(crate) fn vec3_row(
    ui: &mut Ui,
    label: &str,
    v: &mut [f32; 3],
    speed: f32,
    range: Option<RangeInclusive<f32>>,
) -> bool {
    let mut changed = false;
    let total = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let inline = ((total - 70.0 - 3.0 * gap) / 3.0).floor();
    // Narrow panel: put the label above so the fields stay readable.
    let stacked = inline < 72.0;
    let width = if stacked {
        ((total - 2.0 * gap) / 3.0).floor()
    } else {
        inline
    };
    if stacked {
        ui.label(RichText::new(label).size(15.0));
    }
    ui.horizontal(|ui| {
        if !stacked {
            ui.add_sized(
                [70.0, 38.0],
                egui::Label::new(RichText::new(label).size(15.0)),
            );
        }
        for (i, value) in v.iter_mut().enumerate() {
            changed |= axis_field(ui, i, value, width, speed, range.clone());
        }
    });
    changed
}

/// Hand-painted 0..=1 slider (accent fill, white handle).
pub(crate) fn slider(ui: &mut Ui, value: &mut f32, width: f32, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 24.0), sense);
    let track =
        egui::Rect::from_center_size(rect.center(), vec2((rect.width() - 18.0).max(1.0), 5.0));
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            if (t - *value).abs() > f32::EPSILON {
                *value = t;
                resp.mark_changed();
            }
        }
    }
    let t = value.clamp(0.0, 1.0);
    let dim = if enabled { 1.0 } else { 0.4 };
    let p = ui.painter();
    p.rect_filled(track, 3.0, theme::TRACK);
    let filled = egui::Rect::from_min_max(
        track.min,
        pos2(track.left() + t * track.width(), track.bottom()),
    );
    p.rect_filled(filled, 3.0, theme::ACCENT.linear_multiply(dim));
    let center = pos2(track.left() + t * track.width(), rect.center().y);
    p.circle_filled(center, 11.0, theme::ACCENT.linear_multiply(0.25 * dim));
    p.circle_filled(center, 9.0, Color32::WHITE.linear_multiply(dim));
    resp.changed()
}

/// Label, slider and a numeric read-out box.
pub(crate) fn slider_row(ui: &mut Ui, label: &str, value: &mut f32, enabled: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized(
            [84.0, 32.0],
            egui::Label::new(RichText::new(label).size(14.0)),
        );
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - 52.0 - gap * 2.0).max(40.0);
        changed = slider(ui, value, width, enabled);
        let (r, _) = ui.allocate_exact_size(vec2(52.0, 32.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 7.0, theme::FIELD_BG);
        p.rect_stroke(r, 7.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{:.2}", *value),
            FontId::proportional(14.0),
            if enabled { theme::TEXT } else { theme::MUTED },
        );
    });
    changed
}

/// Collapsible inspector section with a 54 px header.
pub(crate) fn section(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    open: &mut bool,
    body: impl FnOnce(&mut Ui),
) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    {
        let p = ui.painter();
        p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme::LINE));
        icon.paint(
            p,
            pos2(rect.left() + 26.0, rect.center().y),
            18.0,
            theme::TEXT_SOFT,
        );
        p.text(
            pos2(rect.left() + 48.0, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(16.0),
            theme::TEXT,
        );
        let chev = if *open {
            Icon::ChevDown
        } else {
            Icon::ChevRight
        };
        chev.paint(
            p,
            pos2(rect.right() - 26.0, rect.center().y),
            16.0,
            theme::TEXT_SOFT,
        );
    }
    if resp.clicked() {
        *open = !*open;
    }
    if *open {
        Frame::new().inner_margin(12.0).show(ui, body);
    }
}

pub(crate) fn separator(ui: &mut Ui, height: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::LINE);
}

/// Small pill on a panel edge showing it can be dragged to resize.
pub(crate) fn drag_handle(ui: &Ui, x: f32) {
    let rect = ui.max_rect();
    let bar = egui::Rect::from_min_max(
        egui::pos2(x - 1.0, rect.top()),
        egui::pos2(x + 1.0, rect.bottom()),
    );
    ui.painter().rect_filled(bar, 0.0, theme::LINE);
    let pill = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), vec2(5.0, 44.0));
    ui.painter().rect_filled(pill, 3.0, theme::LINE_2);
}

/// Thin vertical strip with rotated panel name; click reopens.
pub(crate) fn vertical_tab(ui: &mut Ui, name: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 150.0), egui::Sense::click());
    ui.painter().rect_filled(rect, 8.0, theme::PANEL_2);
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(14.0),
        theme::TEXT,
    );
    let size = galley.size();
    let pos = rect.center() - vec2(size.y / 2.0, -size.x / 2.0);
    let mut shape = egui::epaint::TextShape::new(pos, galley, theme::TEXT);
    shape.angle = -std::f32::consts::FRAC_PI_2;
    ui.painter().add(shape);
    response.clicked()
}

/// Drawn X close button (font has no ✕ glyph, it showed as tofu).
pub(crate) fn close_button(ui: &mut Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, theme::PANEL_2);
    }
    let c = rect.center();
    let s = 6.0;
    let stroke = Stroke::new(1.8, theme::TEXT);
    ui.painter()
        .line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
    ui.painter()
        .line_segment([c + vec2(s, -s), c + vec2(-s, s)], stroke);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text area must stay inside the field and be centered on it,
    /// whatever the theme's minimum interactive height is.
    #[test]
    fn search_field_text_area_is_centered() {
        let ctx = egui::Context::default();
        theme::apply_once(&ctx);
        for height in [34.0_f32, 38.0] {
            let mut text = String::new();
            let mut checked = false;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let top = ui.cursor().min.y;
                    let resp = search_field(ui, &mut text, "Search...", Icon::Search, height);
                    let center = top + height / 2.0;
                    assert!(
                        (resp.rect.center().y - center).abs() < 0.5,
                        "text area center {} != field center {center}",
                        resp.rect.center().y
                    );
                    assert!(resp.rect.height() <= height, "text area taller than field");
                    checked = true;
                });
            });
            out.textures_delta.clear();
            assert!(checked);
        }
    }
}
