//! View cube and icon-only viewport buttons.

use ainsoft_core::glam::Vec3;
use egui::{pos2, vec2, Align2, Area, Color32, FontId, Id, Order, Pos2, Sense, Shape};
use egui::{Stroke, StrokeKind, Ui};

use super::super::icons::Icon;
use super::super::{theme, EditorState};

type Lines = &'static [&'static [(f32, f32)]];

#[derive(Clone, Copy)]
pub(super) enum Glyph {
    Icon(Icon),
    Lines(Lines),
}

pub(super) fn icon(i: Icon) -> Glyph {
    Glyph::Icon(i)
}

pub(super) const GRID: Glyph = Glyph::Icon(Icon::Grid);
pub(super) const SEARCH: Glyph = Glyph::Icon(Icon::Search);
pub(super) const DELETE: Glyph = Glyph::Icon(Icon::Trash);
pub(super) const ADD: Glyph = Glyph::Icon(Icon::Plus);
pub(super) const DUPLICATE: Glyph = Glyph::Icon(Icon::Duplicate);
pub(super) const ANGLE: Glyph = Glyph::Lines(&[
    &[(0.40, 0.33), (-0.38, 0.33), (0.17, -0.34)],
    &[(0.0, 0.33), (-0.03, 0.18), (-0.11, 0.07)],
]);
pub(super) const SURFACE: Glyph = Glyph::Lines(&[
    &[(-0.36, -0.38), (-0.36, 0.06), (-0.31, 0.23), (-0.18, 0.36), (0.0, 0.42), (0.18, 0.36),
      (0.31, 0.23), (0.36, 0.06), (0.36, -0.38), (0.13, -0.38), (0.13, 0.06), (0.09, 0.15),
      (0.0, 0.19), (-0.09, 0.15), (-0.13, 0.06), (-0.13, -0.38), (-0.36, -0.38)],
    &[(-0.36, -0.16), (-0.13, -0.16)],
    &[(0.13, -0.16), (0.36, -0.16)],
]);
pub(super) const DROP: Glyph = Glyph::Lines(&[
    &[(0.0, -0.40), (0.0, 0.18)],
    &[(-0.24, -0.06), (0.0, 0.18), (0.24, -0.06)],
    &[(-0.32, 0.40), (0.32, 0.40)],
]);
pub(super) const FOCUS: Glyph = Glyph::Lines(&[
    &[(-0.40, -0.18), (-0.40, -0.40), (-0.18, -0.40)],
    &[(0.18, -0.40), (0.40, -0.40), (0.40, -0.18)],
    &[(0.40, 0.18), (0.40, 0.40), (0.18, 0.40)],
    &[(-0.18, 0.40), (-0.40, 0.40), (-0.40, 0.18)],
    &[(0.0, -0.13), (0.13, 0.0), (0.0, 0.13), (-0.13, 0.0), (0.0, -0.13)],
]);
pub(super) const FLY: Glyph = Glyph::Lines(&[
    &[(0.42, -0.42), (0.08, 0.42), (-0.08, 0.08), (-0.42, -0.08), (0.42, -0.42), (-0.08, 0.08)],
]);

/// Icon-only button. `name` shows on hover or long press.
pub(super) fn button(ui: &mut Ui, glyph: Glyph, selected: bool, name: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 36.0), Sense::click());
    let color = if selected { Color32::WHITE } else { theme::TEXT_SOFT };
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 9.0, theme::ACTIVE_BG);
        p.rect_stroke(rect, 9.0, Stroke::new(1.0, theme::ACCENT_EDGE), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, 9.0, theme::HOVER);
    }
    let c = rect.center();
    match glyph {
        Glyph::Icon(i) => i.paint(p, c, 19.0, color),
        Glyph::Lines(lines) => {
            for line in lines {
                let pts = line.iter().map(|&(x, y)| c + vec2(x, y) * 21.0).collect();
                p.add(Shape::line(pts, Stroke::new(1.6, color)));
            }
        }
    }
    resp.on_hover_text(name).clicked()
}

/// Thin line between buttons in a vertical bar.
pub(super) fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(40.0, 1.0), Sense::hover());
    ui.painter().hline(r.shrink2(vec2(8.0, 0.0)).x_range(), r.center().y, Stroke::new(1.0, theme::LINE));
}

/// Letters on a 4 x 6 grid, drawn as strokes so they can lie flat on a face.
fn letter(ch: char) -> Lines {
    match ch {
        'A' => &[&[(0.0, 6.0), (2.0, 0.0), (4.0, 6.0)], &[(0.7, 4.0), (3.3, 4.0)]],
        'B' => &[&[(0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (3.0, 3.0), (4.0, 4.5), (3.0, 6.0), (0.0, 6.0), (0.0, 0.0)], &[(0.0, 3.0), (3.0, 3.0)]],
        'C' => &[&[(4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 5.0), (1.0, 6.0), (3.0, 6.0), (4.0, 5.0)]],
        'E' => &[&[(4.0, 0.0), (0.0, 0.0), (0.0, 6.0), (4.0, 6.0)], &[(0.0, 3.0), (3.0, 3.0)]],
        'F' => &[&[(4.0, 0.0), (0.0, 0.0), (0.0, 6.0)], &[(0.0, 3.0), (3.0, 3.0)]],
        'G' => &[&[(4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 5.0), (1.0, 6.0), (3.0, 6.0), (4.0, 5.0), (4.0, 3.0), (2.0, 3.0)]],
        'H' => &[&[(0.0, 0.0), (0.0, 6.0)], &[(4.0, 0.0), (4.0, 6.0)], &[(0.0, 3.0), (4.0, 3.0)]],
        'I' => &[&[(2.0, 0.0), (2.0, 6.0)], &[(1.0, 0.0), (3.0, 0.0)], &[(1.0, 6.0), (3.0, 6.0)]],
        'K' => &[&[(0.0, 0.0), (0.0, 6.0)], &[(4.0, 0.0), (0.0, 3.5), (4.0, 6.0)]],
        'L' => &[&[(0.0, 0.0), (0.0, 6.0), (4.0, 6.0)]],
        'M' => &[&[(0.0, 6.0), (0.0, 0.0), (2.0, 3.0), (4.0, 0.0), (4.0, 6.0)]],
        'N' => &[&[(0.0, 6.0), (0.0, 0.0), (4.0, 6.0), (4.0, 0.0)]],
        'O' => &[&[(1.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 5.0), (3.0, 6.0), (1.0, 6.0), (0.0, 5.0), (0.0, 1.0), (1.0, 0.0)]],
        'P' => &[&[(0.0, 6.0), (0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 2.0), (3.0, 3.0), (0.0, 3.0)]],
        'R' => &[&[(0.0, 6.0), (0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 2.0), (3.0, 3.0), (0.0, 3.0)], &[(2.0, 3.0), (4.0, 6.0)]],
        'T' => &[&[(0.0, 0.0), (4.0, 0.0)], &[(2.0, 0.0), (2.0, 6.0)]],
        _ => &[],
    }
}

/// Name, outward normal, text right, text down, camera (yaw, pitch).
type Face = (&'static str, Vec3, Vec3, Vec3, (f32, f32));

fn faces() -> [Face; 6] {
    use std::f32::consts::{FRAC_PI_2, PI};
    [
        ("FRONT", Vec3::Z, Vec3::X, Vec3::NEG_Y, (0.0, 0.0)),
        ("BACK", Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y, (PI, 0.0)),
        ("RIGHT", Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y, (FRAC_PI_2, 0.0)),
        ("LEFT", Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y, (-FRAC_PI_2, 0.0)),
        ("TOP", Vec3::Y, Vec3::X, Vec3::Z, (0.0, 1.45)),
        ("BOTTOM", Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z, (0.0, -1.45)),
    ]
}

/// True when `p` is inside a convex polygon.
fn inside(poly: &[Pos2], p: Pos2) -> bool {
    let mut sign = 0.0;
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cross * sign < 0.0 {
            return false;
        }
        if cross != 0.0 {
            sign = cross;
        }
    }
    true
}

/// Chamfered cube that turns with the camera. Tap a face for that view,
/// tap an edge or corner for the perspective view.
pub(super) fn view_cube(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_cube"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(140.0, 140.0), Sense::click());
            let origin = rect.center() + vec2(8.0, -4.0);
            let (sy, cy) = st.camera_yaw.sin_cos();
            let (sp, cp) = st.camera_pitch.sin_cos();
            let right = Vec3::new(cy, 0.0, -sy);
            let up = Vec3::new(-sy * sp, cp, -cy * sp);
            let toward = Vec3::new(sy * cp, sp, cy * cp);
            let project = |v: Vec3| pos2(origin.x + v.dot(right) * 28.0, origin.y - v.dot(up) * 28.0);
            let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
            let p = ui.painter();

            let axes = |p: &egui::Painter| {
                let o = Vec3::new(-1.12, -1.12, 1.12);
                let list = [(Vec3::X, 2.45, "X"), (Vec3::Y, 2.45, "Y"), (Vec3::Z, 0.9, "Z")];
                for ((axis, len, name), color) in list.into_iter().zip(theme::AXIS) {
                    p.line_segment([project(o), project(o + axis * len)], Stroke::new(2.0, color));
                    let at = project(o + axis * (len + 0.3));
                    p.text(at, Align2::CENTER_CENTER, name, FontId::proportional(13.0), color);
                }
            };
            let axes_behind = Vec3::new(-1.0, -1.0, 1.0).dot(toward) < 0.0;
            if axes_behind {
                axes(p);
            }

            // One convex, back-face culled, lit polygon.
            let light = Vec3::new(-0.25, 0.85, 0.45).normalize();
            let polygon = |verts: &[Vec3], normal: Vec3, blue: bool| {
                if normal.dot(toward) <= 0.01 {
                    return None;
                }
                let mut pts: Vec<Pos2> = verts.iter().map(|&v| project(v)).collect();
                let n = pts.len() as f32;
                let mid = pts.iter().fold(vec2(0.0, 0.0), |a, q| a + q.to_vec2()) / n;
                pts.sort_by(|a, b| {
                    let angle = |q: &Pos2| (q.y - mid.y).atan2(q.x - mid.x);
                    angle(a).total_cmp(&angle(b))
                });
                let view = Vec3::new(normal.dot(right), normal.dot(up), normal.dot(toward));
                let t = view.dot(light).clamp(0.0, 1.0);
                let mix = |a: f32, b: f32| (a + (b - a) * t) as u8;
                let fill = if blue {
                    theme::ACCENT
                } else {
                    Color32::from_rgb(mix(140.0, 238.0), mix(156.0, 243.0), mix(184.0, 252.0))
                };
                p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::new(0.6, fill)));
                Some(pts)
            };

            const A: f32 = 0.78;
            let signs = [-1.0_f32, 1.0];
            // Twelve chamfered edges.
            let dirs = [Vec3::X, Vec3::Y, Vec3::Z];
            for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
                for s in signs {
                    for r in signs {
                        let (a, b, t) = (dirs[i] * s, dirs[j] * r, dirs[k] * A);
                        let quad = [a + b * A + t, a + b * A - t, b + a * A - t, b + a * A + t];
                        polygon(&quad, (a + b).normalize(), false);
                    }
                }
            }
            // Eight corners.
            for x in signs {
                for y in signs {
                    for z in signs {
                        let tri = [
                            Vec3::new(x, y * A, z * A),
                            Vec3::new(x * A, y, z * A),
                            Vec3::new(x * A, y * A, z),
                        ];
                        polygon(&tri, Vec3::new(x, y, z).normalize(), false);
                    }
                }
            }
            // Six faces with their names.
            let mut tapped = (0.61, 0.42);
            for (name, n, u, v, view) in faces() {
                let quad = [n - u * A - v * A, n + u * A - v * A, n + u * A + v * A, n - u * A + v * A];
                let screen: Vec<Pos2> = quad.iter().map(|&q| project(q)).collect();
                let over = n.dot(toward) > 0.01 && pointer.is_some_and(|at| inside(&screen, at));
                if polygon(&quad, n, over).is_none() {
                    continue;
                }
                if over {
                    tapped = view;
                }
                let ink = if over { Color32::WHITE } else { theme::ACTIVE_BG };
                let width = name.len() as f32 * 0.26 - 0.07;
                for (i, ch) in name.chars().enumerate() {
                    let left = i as f32 * 0.26 - width / 2.0;
                    for line in letter(ch) {
                        let pts = line
                            .iter()
                            .map(|&(x, y)| project(n + u * (left + x * 0.0475) + v * (y * 0.06 - 0.18)))
                            .collect();
                        p.add(Shape::line(pts, Stroke::new(1.3, ink)));
                    }
                }
            }
            if !axes_behind {
                axes(p);
            }
            if resp.clicked() {
                st.view_request = Some(tapped);
            }
        });
    st.ui_rects.push(shown.response.rect);
}
