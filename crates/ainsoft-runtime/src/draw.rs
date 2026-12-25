//! The game HUD: canvas elements, and the particles, text, bars and
//! buttons made by the running script.

use ainsoft_core::glam::Mat4;
use ainsoft_core::Scene;
use ainsoft_script::Effect;
use egui::{vec2, Align2, Color32, FontId, Id, Order, Stroke};

use crate::play::Play;

pub const PANEL_2: Color32 = Color32::from_rgb(0x0f, 0x17, 0x28);
pub const LINE_2: Color32 = Color32::from_rgb(0x26, 0x36, 0x5a);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xc8, 0xd4, 0xf2);
pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7b, 0xff);

/// The elements placed on the UI canvas.
pub fn canvas_elements(ctx: &egui::Context, scene: &Scene, rect: egui::Rect) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("ainsoft_hud"),
    ));
    let k = (rect.width() / 1604.0).min(rect.height() / 720.0);
    for (kind, text, x, y, scale, opacity, visible) in &scene.ui_elements {
        if *visible {
            let pos = rect.min + vec2(rect.width() * x, rect.height() * y) / 100.0;
            draw_element(&painter, kind, text, pos, k * scale, *opacity);
        }
    }
}

/// Draws what the script made and returns the id of a tapped button.
/// Button areas are added to `ui_rects`, so the 3D view ignores them.
pub fn script_hud(
    ctx: &egui::Context,
    play: &Play,
    view_proj: Mat4,
    rect: egui::Rect,
    ui_rects: &mut Vec<egui::Rect>,
) -> Option<String> {
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::unique("ainsoft_script_hud"),
        ))
        .with_clip_rect(rect);
    let at = |x: f32, y: f32| rect.min + vec2(rect.width() * x, rect.height() * y) / 100.0;
    for p in &play.hud().particles {
        let clip = view_proj * p.position.extend(1.0);
        if clip.w <= 0.0 {
            continue;
        }
        let (x, y) = (clip.x / clip.w, clip.y / clip.w);
        let pos = at((x + 1.0) * 50.0, (1.0 - y) * 50.0);
        let [r, g, b] = p.color;
        let color = egui::Color32::from_rgb(r, g, b).gamma_multiply(p.life);
        painter.circle_filled(pos, 2.0 + 3.0 * p.life, color);
    }
    let font = egui::FontId::proportional(16.0);
    let mut pressed = None;
    for widget in &play.hud().widgets {
        match widget {
            Effect::Text { text, x, y, .. } => {
                painter.text(at(*x, *y), Align2::LEFT_TOP, text, font.clone(), TEXT_SOFT);
            }
            Effect::Bar { fraction, x, y, .. } => {
                let mut bar = egui::Rect::from_min_size(at(*x, *y), vec2(160.0, 14.0));
                painter.rect_filled(bar, 7.0, PANEL_2);
                bar.set_width(160.0 * fraction);
                painter.rect_filled(bar, 7.0, ACCENT);
            }
            Effect::Button { id, label, x, y } => {
                let button = egui::Rect::from_center_size(at(*x, *y), vec2(120.0, 48.0));
                painter.rect_filled(button, 24.0, PANEL_2);
                painter.text(
                    button.center(),
                    Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    TEXT_SOFT,
                );
                ui_rects.push(button);
                let hit = ctx.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.interact_pos().is_some_and(|p| button.contains(p))
                });
                if hit {
                    pressed = Some(id.clone());
                }
            }
            _ => {}
        }
    }
    pressed
}

/// Draws one HUD element and returns its bounds. The canvas and Play mode
/// both use this, so what is edited is what the player sees.
/// `k` is pixels per unit of the 1604x720 design screen, times the scale.
pub fn draw_element(
    p: &egui::Painter,
    kind: &str,
    text: &str,
    pos: egui::Pos2,
    k: f32,
    alpha: f32,
) -> egui::Rect {
    let fade = |c: Color32| c.gamma_multiply(alpha);
    let font = |size: f32| FontId::proportional((size * k).max(1.0));
    let edge = Stroke::new((1.5 * k).max(1.0), fade(LINE_2));
    let boxed = |r: egui::Rect, round: f32| {
        p.rect_filled(r, round * k, fade(PANEL_2));
        p.rect_stroke(r, round * k, edge, egui::StrokeKind::Inside);
    };
    let label = |at: egui::Pos2, align: Align2, size: f32| {
        p.text(at, align, text, font(size), fade(TEXT_SOFT))
    };
    let corner = |w: f32, h: f32| egui::Rect::from_min_size(pos, vec2(w, h) * k);
    match kind {
        "Joystick" => {
            p.circle_filled(pos, 52.0 * k, fade(PANEL_2.gamma_multiply(0.7)));
            p.circle_stroke(pos, 52.0 * k, Stroke::new(2.0 * k, fade(TEXT_SOFT)));
            p.circle_filled(pos, 22.0 * k, fade(TEXT_SOFT));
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
                    Stroke::new(2.0 * k, fade(TEXT_SOFT)),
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
                _ => ACCENT,
            };
            let r = corner(220.0, 24.0);
            p.rect_filled(r, 12.0 * k, fade(fill));
            label(r.center(), Align2::CENTER_CENTER, 14.0);
            r
        }
        "Minimap" => {
            let r = corner(146.0, 110.0);
            boxed(r, 12.0);
            p.circle_filled(r.center(), 5.0 * k, fade(ACCENT));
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
                Stroke::new(2.0 * k, fade(ACCENT)),
                egui::StrokeKind::Inside,
            );
            label(pos + vec2(34.0, 0.0) * k, Align2::LEFT_TOP, 18.0).union(corner(24.0, 24.0))
        }
        _ => label(pos, Align2::LEFT_TOP, 24.0),
    }
}
