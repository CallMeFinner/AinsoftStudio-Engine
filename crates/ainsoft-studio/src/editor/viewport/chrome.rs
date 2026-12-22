//! View cube and icon-only viewport buttons.

use ainsoft_core::glam::Vec3;
use egui::{pos2, vec2, Align2, Area, Color32, Id, Order, Pos2, Sense, Shape};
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

/// Convex outline around screen points (monotone chain).
fn hull(mut pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let cross = |o: Pos2, a: Pos2, b: Pos2| (a - o).x * (b - o).y - (a - o).y * (b - o).x;
    let half = |it: &mut dyn Iterator<Item = &Pos2>| {
        let mut out: Vec<Pos2> = Vec::new();
        for &q in it {
            while out.len() > 1 && cross(out[out.len() - 2], out[out.len() - 1], q) <= 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut lower = half(&mut pts.iter());
    lower.extend(half(&mut pts.iter().rev()));
    lower
}

/// Rounded square on a cube face, as points in world space.
fn rounded_face(n: Vec3, u: Vec3, v: Vec3, half: f32, radius: f32) -> Vec<Vec3> {
    use std::f32::consts::FRAC_PI_2;
    let c = half - radius;
    let mut out = Vec::with_capacity(24);
    for (quarter, (x, y)) in [(c, c), (-c, c), (-c, -c), (c, -c)].into_iter().enumerate() {
        for step in 0..6 {
            let a = (quarter as f32 + step as f32 / 5.0) * FRAC_PI_2;
            out.push(n + u * (x + radius * a.cos()) + v * (y + radius * a.sin()));
        }
    }
    out
}

const INK: Color32 = Color32::from_rgb(0x14, 0x1d, 0x33);

/// Rounded, outlined cartoon cube that turns with the camera.
/// Tap a face for that view, tap a
/// side of the rim for the perspective view.
pub(super) fn view_cube(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_cube"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(104.0, 108.0), Sense::click());
            let origin = rect.min + vec2(52.0, 52.0);
            let (sy, cy) = st.camera_yaw.sin_cos();
            let (sp, cp) = st.camera_pitch.sin_cos();
            let right = Vec3::new(cy, 0.0, -sy);
            let up = Vec3::new(-sy * sp, cp, -cy * sp);
            let toward = Vec3::new(sy * cp, sp, cy * cp);
            let project = |v: Vec3| pos2(origin.x + v.dot(right) * 28.0, origin.y - v.dot(up) * 28.0);
            let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
            let p = ui.painter();

            // Soft shadow, then the rounded body with a bold outline.
            // A circle around each pulled-in corner gives a silhouette
            // that stays round from every angle, straight-on included.
            const R: f32 = 0.3;
            let mut around = Vec::with_capacity(8 * 16);
            for i in 0..8 {
                let side = |bit: i32| if i & bit == 0 { R - 1.0 } else { 1.0 - R };
                let at = project(Vec3::new(side(1), side(2), side(4)));
                for k in 0..16 {
                    let a = k as f32 * std::f32::consts::TAU / 16.0;
                    around.push(at + vec2(a.cos(), a.sin()) * (R * 28.0));
                }
            }
            let body = hull(around);
            let shadow = body.iter().map(|&q| q + vec2(0.0, 4.0)).collect();
            p.add(Shape::convex_polygon(shadow, Color32::from_black_alpha(55), Stroke::NONE));
            let rim = Color32::from_rgb(0x9d, 0xb4, 0xe8);
            p.add(Shape::convex_polygon(body, rim, Stroke::new(2.5, INK)));

            // Flat, cel-shaded faces with chunky names.
            let light = Vec3::new(-0.25, 0.85, 0.45).normalize();
            let mut tapped = (0.61, 0.42);
            for (name, n, u, v, view) in faces() {
                if n.dot(toward) <= 0.04 {
                    continue;
                }
                let screen: Vec<Pos2> =
                    rounded_face(n, u, v, 0.84, 0.26).into_iter().map(&project).collect();
                let over = pointer.is_some_and(|at| inside(&screen, at));
                if over {
                    tapped = view;
                }
                let lit = Vec3::new(n.dot(right), n.dot(up), n.dot(toward)).dot(light);
                let fill = if over {
                    theme::ACCENT
                } else if lit > 0.7 {
                    Color32::from_rgb(0xff, 0xff, 0xff)
                } else if lit > 0.3 {
                    Color32::from_rgb(0xe4, 0xec, 0xff)
                } else {
                    Color32::from_rgb(0xc9, 0xd8, 0xfa)
                };
                p.add(Shape::convex_polygon(screen, fill, Stroke::NONE));
                if n.dot(toward) < 0.3 {
                    continue;
                }
                let ink = if over { Color32::WHITE } else { INK };
                let width = name.len() as f32 * 0.26 - 0.07;
                for (i, ch) in name.chars().enumerate() {
                    let left = i as f32 * 0.26 - width / 2.0;
                    for line in letter(ch) {
                        let pts: Vec<Pos2> = line
                            .iter()
                            .map(|&(x, y)| project(n + u * (left + x * 0.0475) + v * (y * 0.065 - 0.195)))
                            .collect();
                        // Dots on the joints give rounded stroke ends.
                        for &q in &pts {
                            p.circle_filled(q, 0.9, ink);
                        }
                        p.add(Shape::line(pts, Stroke::new(1.8, ink)));
                    }
                }
            }

            if resp.clicked() {
                st.view_request = Some(tapped);
            }
        });
    st.ui_rects.push(shown.response.rect);
}
