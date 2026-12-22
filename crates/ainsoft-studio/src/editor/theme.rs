//! Colors and the global egui style (dark navy editor theme).

use egui::{vec2, Color32, CornerRadius, Stroke};

pub(crate) const BG: Color32 = Color32::from_rgb(0x06, 0x0a, 0x13);
pub(crate) const TOP_BAR: Color32 = Color32::from_rgb(0x09, 0x0e, 0x1a);
pub(crate) const STATUS_BAR: Color32 = Color32::from_rgb(0x07, 0x0c, 0x15);
pub(crate) const PANEL: Color32 = Color32::from_rgb(0x0b, 0x11, 0x1e);
pub(crate) const PANEL_2: Color32 = Color32::from_rgb(0x0f, 0x17, 0x28);
pub(crate) const BAR_BG: Color32 = Color32::from_rgb(0x08, 0x0d, 0x18);
pub(crate) const FIELD_BG: Color32 = Color32::from_rgb(0x08, 0x0d, 0x17);
pub(crate) const LINE: Color32 = Color32::from_rgb(0x1b, 0x27, 0x42);
pub(crate) const LINE_2: Color32 = Color32::from_rgb(0x26, 0x36, 0x5a);
pub(crate) const TRACK: Color32 = Color32::from_rgb(0x1e, 0x2a, 0x45);

pub(crate) const TEXT: Color32 = Color32::from_rgb(0xe8, 0xee, 0xfc);
pub(crate) const TEXT_SOFT: Color32 = Color32::from_rgb(0xc8, 0xd4, 0xf2);
pub(crate) const MUTED: Color32 = Color32::from_rgb(0x8f, 0xa0, 0xc4);

pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7b, 0xff);
pub(crate) const ACCENT_EDGE: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xe0);
pub(crate) const ACTIVE_BG: Color32 = Color32::from_rgb(0x17, 0x31, 0x5e);
pub(crate) const CRUMB_BG: Color32 = Color32::from_rgb(0x10, 0x20, 0x3f);
pub(crate) const TAB_BLUE: Color32 = Color32::from_rgb(0x1d, 0x56, 0xc4);
pub(crate) const HOVER: Color32 = Color32::from_rgb(0x12, 0x20, 0x3c);

pub(crate) const AMBER: Color32 = Color32::from_rgb(0xe0, 0xa8, 0x2e);
pub(crate) const GREEN: Color32 = Color32::from_rgb(0x22, 0xc5, 0x5e);
pub(crate) const GREEN_BG: Color32 = Color32::from_rgb(0x0f, 0x3a, 0x22);
pub(crate) const GREEN_EDGE: Color32 = Color32::from_rgb(0x1f, 0x7a, 0x45);
pub(crate) const RED: Color32 = Color32::from_rgb(0xef, 0x3b, 0x3b);
pub(crate) const RED_BG: Color32 = Color32::from_rgb(0x3a, 0x12, 0x16);
pub(crate) const RED_EDGE: Color32 = Color32::from_rgb(0x8a, 0x2a, 0x30);

/// X, Y, Z axis colors (Y-up, right-handed).
pub(crate) const AXIS: [Color32; 3] = [
    Color32::from_rgb(0xff, 0x4d, 0x4d),
    Color32::from_rgb(0x35, 0xd0, 0x63),
    Color32::from_rgb(0x3b, 0x8b, 0xff),
];

/// Slightly lighter version of a fill, for hover states.
pub(crate) fn lift(c: Color32) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(12),
        c.g().saturating_add(12),
        c.b().saturating_add(14),
    )
}

/// Applies the theme once per egui context. The app recreates its
/// context when Android suspends, so the flag lives in the context's
/// own memory and the theme is re-applied automatically after resume.
pub(crate) fn apply_once(ctx: &egui::Context) {
    let flag = egui::Id::unique("ainsoft_theme_applied");
    if ctx.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(flag, true));

    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = FIELD_BG;
    v.faint_bg_color = PANEL_2;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    let radius = CornerRadius::same(8);
    let w = &mut v.widgets;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.corner_radius = radius;
        state.fg_stroke = Stroke::new(1.0, TEXT);
    }
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.inactive.bg_fill = PANEL_2;
    w.inactive.weak_bg_fill = PANEL_2;
    w.inactive.bg_stroke = Stroke::new(1.0, LINE);
    w.hovered.bg_fill = HOVER;
    w.hovered.weak_bg_fill = HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, LINE_2);
    w.active.bg_fill = ACTIVE_BG;
    w.active.weak_bg_fill = ACTIVE_BG;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT_EDGE);
    ctx.set_visuals(v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 8.0);
        s.spacing.interact_size = vec2(40.0, 34.0);
        // Wide invisible grab zone so panel edges are easy to drag
        // with a finger, even though the visible pill is thin.
        s.interaction.resize_grab_radius_side = 18.0;
    });
}
