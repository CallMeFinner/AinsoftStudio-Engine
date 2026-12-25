//! Vector icons drawn with egui's painter. No icon font is needed
//! (egui's bundled fonts miss many symbols and show them as boxes).

use std::f32::consts::{PI, TAU};

use egui::{pos2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Icon {
    Undo,
    Redo,
    Save,
    Home,
    Cube,
    Layout,
    Code,
    Play,
    Expand,
    Minimize,
    Compress,
    Lock,
    Sun,
    Ungroup,
    Unlock,
    Cone,
    Capsule,
    Torus,
    Plane,
    Pause,
    Stop,
    Menu,
    Search,
    Eye,
    Trash,
    ChevDown,
    ChevRight,
    Filter,
    Sliders,
    Cursor,
    Move,
    Rotate,
    Scale,
    Plus,
    Duplicate,
    Drop,
    Sphere,
    Cylinder,
    Grid,
    Check,
    Layers,
    Folder,
    File,
    Globe,
    Pencil,
    ArrowUp,
    ArrowDown,
    Close,
    Cut,
    Paste,
}

/// Points on an ellipse arc, in unit-box coordinates.
fn arc(cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let t = from + (to - from) * i as f32 / n as f32;
            (cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect()
}

impl Icon {
    /// Paints the icon centered on `c`, fitting a `size` x `size` box.
    pub(crate) fn paint(self, p: &Painter, c: Pos2, size: f32, color: Color32) {
        let q = |x: f32, y: f32| pos2(c.x + x * size, c.y + y * size);
        let st = Stroke::new(if self == Icon::Expand { 3.2 } else { 1.6 }, color);
        let add = |s: Shape| {
            p.add(s);
        };
        let path =
            |pts: &[(f32, f32)]| Shape::line(pts.iter().map(|&(x, y)| q(x, y)).collect(), st);
        let closed = |pts: &[(f32, f32)]| {
            Shape::closed_line(pts.iter().map(|&(x, y)| q(x, y)).collect(), st)
        };
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(q(x0, y0), q(x1, y1));

        match self {
            Icon::Undo => {
                add(path(&[(-0.12, -0.32), (-0.38, -0.1), (-0.12, 0.12)]));
                add(path(&[
                    (-0.38, -0.1),
                    (0.12, -0.1),
                    (0.38, 0.08),
                    (0.28, 0.3),
                    (0.0, 0.34),
                ]));
            }
            Icon::Redo => {
                add(path(&[(0.12, -0.32), (0.38, -0.1), (0.12, 0.12)]));
                add(path(&[
                    (0.38, -0.1),
                    (-0.12, -0.1),
                    (-0.38, 0.08),
                    (-0.28, 0.3),
                    (0.0, 0.34),
                ]));
            }
            Icon::Save => {
                add(closed(&[
                    (-0.4, -0.4),
                    (0.25, -0.4),
                    (0.4, -0.25),
                    (0.4, 0.4),
                    (-0.4, 0.4),
                ]));
                add(path(&[
                    (-0.2, -0.4),
                    (-0.2, -0.12),
                    (0.2, -0.12),
                    (0.2, -0.4),
                ]));
                add(path(&[
                    (-0.22, 0.4),
                    (-0.22, 0.1),
                    (0.22, 0.1),
                    (0.22, 0.4),
                ]));
            }
            Icon::Home => {
                add(Shape::convex_polygon(
                    vec![q(-0.5, 0.0), q(0.0, -0.46), q(0.5, 0.0)],
                    color,
                    Stroke::NONE,
                ));
                add(Shape::rect_filled(rect(-0.34, 0.0, 0.34, 0.42), 1.0, color));
            }
            Icon::Cube => {
                add(closed(&[
                    (0.0, -0.5),
                    (0.43, -0.25),
                    (0.43, 0.25),
                    (0.0, 0.5),
                    (-0.43, 0.25),
                    (-0.43, -0.25),
                ]));
                add(path(&[(-0.43, -0.25), (0.0, 0.0), (0.43, -0.25)]));
                add(path(&[(0.0, 0.0), (0.0, 0.5)]));
            }
            Icon::Layout => {
                add(Shape::rect_stroke(
                    rect(-0.45, -0.38, 0.45, 0.38),
                    2.0,
                    st,
                    StrokeKind::Inside,
                ));
                add(path(&[(-0.1, -0.38), (-0.1, 0.38)]));
                add(path(&[(-0.45, -0.05), (-0.1, -0.05)]));
            }
            Icon::Code => {
                add(path(&[(-0.2, -0.3), (-0.5, 0.0), (-0.2, 0.3)]));
                add(path(&[(0.2, -0.3), (0.5, 0.0), (0.2, 0.3)]));
                add(path(&[(0.1, -0.4), (-0.1, 0.4)]));
            }
            Icon::Play => add(Shape::convex_polygon(
                vec![q(-0.28, -0.42), q(0.42, 0.0), q(-0.28, 0.42)],
                color,
                Stroke::NONE,
            )),
            Icon::Pause => {
                add(Shape::rect_filled(
                    rect(-0.28, -0.38, -0.08, 0.38),
                    1.5,
                    color,
                ));
                add(Shape::rect_filled(
                    rect(0.08, -0.38, 0.28, 0.38),
                    1.5,
                    color,
                ));
            }
            Icon::Stop => add(Shape::rect_filled(
                rect(-0.34, -0.34, 0.34, 0.34),
                3.0,
                color,
            )),
            Icon::Menu => {
                for y in [-0.3, 0.0, 0.3] {
                    add(path(&[(-0.42, y), (0.42, y)]));
                }
            }
            Icon::Search => {
                add(Shape::circle_stroke(q(-0.1, -0.1), 0.3 * size, st));
                add(path(&[(0.12, 0.12), (0.42, 0.42)]));
            }
            Icon::Eye => {
                let mut lens = Vec::new();
                for i in 0..=12 {
                    let x = -0.5 + i as f32 / 12.0;
                    lens.push((x, -0.3 * (1.0 - (2.0 * x) * (2.0 * x))));
                }
                for i in (0..=12).rev() {
                    let x = -0.5 + i as f32 / 12.0;
                    lens.push((x, 0.3 * (1.0 - (2.0 * x) * (2.0 * x))));
                }
                add(closed(&lens));
                add(Shape::circle_stroke(q(0.0, 0.0), 0.14 * size, st));
            }
            Icon::Trash => {
                add(path(&[(-0.4, -0.28), (0.4, -0.28)]));
                add(path(&[
                    (-0.14, -0.28),
                    (-0.14, -0.42),
                    (0.14, -0.42),
                    (0.14, -0.28),
                ]));
                add(path(&[
                    (-0.3, -0.28),
                    (-0.24, 0.42),
                    (0.24, 0.42),
                    (0.3, -0.28),
                ]));
                add(path(&[(-0.1, -0.12), (-0.1, 0.28)]));
                add(path(&[(0.1, -0.12), (0.1, 0.28)]));
            }
            Icon::ChevDown => add(path(&[(-0.3, -0.12), (0.0, 0.18), (0.3, -0.12)])),
            Icon::ChevRight => add(path(&[(-0.12, -0.3), (0.18, 0.0), (-0.12, 0.3)])),
            Icon::Filter => add(closed(&[
                (-0.45, -0.4),
                (0.45, -0.4),
                (0.08, 0.05),
                (0.08, 0.42),
                (-0.08, 0.34),
                (-0.08, 0.05),
            ])),
            Icon::Sliders => {
                add(path(&[(-0.42, -0.22), (0.05, -0.22)]));
                add(path(&[(0.35, -0.22), (0.42, -0.22)]));
                add(Shape::circle_stroke(q(0.2, -0.22), 0.1 * size, st));
                add(path(&[(-0.42, 0.22), (-0.35, 0.22)]));
                add(path(&[(-0.05, 0.22), (0.42, 0.22)]));
                add(Shape::circle_stroke(q(-0.2, 0.22), 0.1 * size, st));
            }
            Icon::Cursor => {
                add(Shape::convex_polygon(
                    vec![q(-0.3, -0.45), q(0.4, 0.1), q(0.02, 0.18)],
                    color,
                    Stroke::NONE,
                ));
                add(Shape::line(
                    vec![q(0.0, 0.16), q(0.16, 0.46)],
                    Stroke::new(2.6, color),
                ));
            }
            Icon::Move => {
                add(path(&[(0.0, -0.5), (0.0, 0.5)]));
                add(path(&[(-0.5, 0.0), (0.5, 0.0)]));
                add(path(&[(-0.12, -0.38), (0.0, -0.5), (0.12, -0.38)]));
                add(path(&[(-0.12, 0.38), (0.0, 0.5), (0.12, 0.38)]));
                add(path(&[(-0.38, -0.12), (-0.5, 0.0), (-0.38, 0.12)]));
                add(path(&[(0.38, -0.12), (0.5, 0.0), (0.38, 0.12)]));
            }
            Icon::Rotate => {
                add(path(&arc(0.0, 0.0, 0.38, 0.38, -0.9, 4.6, 18)));
                add(path(&[(0.14, -0.46), (0.34, -0.34), (0.18, -0.2)]));
            }
            Icon::Scale => {
                add(path(&[(0.1, -0.4), (0.42, -0.4), (0.42, -0.08)]));
                add(path(&[(0.42, -0.4), (0.05, -0.05)]));
                add(path(&[(-0.1, 0.4), (-0.42, 0.4), (-0.42, 0.08)]));
                add(path(&[(-0.42, 0.4), (-0.05, 0.05)]));
            }
            Icon::Expand => {
                // Four arrows pointing out, like the reference icon.
                add(path(&[(0.0, -0.42), (0.0, -0.12)]));
                add(path(&[(-0.14, -0.30), (0.0, -0.44), (0.14, -0.30)]));
                add(path(&[(0.0, 0.42), (0.0, 0.12)]));
                add(path(&[(-0.14, 0.30), (0.0, 0.44), (0.14, 0.30)]));
                add(path(&[(-0.42, 0.0), (-0.12, 0.0)]));
                add(path(&[(-0.30, -0.14), (-0.44, 0.0), (-0.30, 0.14)]));
                add(path(&[(0.42, 0.0), (0.12, 0.0)]));
                add(path(&[(0.30, -0.14), (0.44, 0.0), (0.30, 0.14)]));
            }
            Icon::Compress => {
                // Four arrows pointing in.
                add(path(&[(0.0, -0.42), (0.0, -0.16)]));
                add(path(&[(-0.14, -0.28), (0.0, -0.14), (0.14, -0.28)]));
                add(path(&[(0.0, 0.42), (0.0, 0.16)]));
                add(path(&[(-0.14, 0.28), (0.0, 0.14), (0.14, 0.28)]));
                add(path(&[(-0.42, 0.0), (-0.16, 0.0)]));
                add(path(&[(-0.28, -0.14), (-0.14, 0.0), (-0.28, 0.14)]));
                add(path(&[(0.42, 0.0), (0.16, 0.0)]));
                add(path(&[(0.28, -0.14), (0.14, 0.0), (0.28, 0.14)]));
            }
            Icon::Cone => {
                add(closed(&[(0.0, -0.42), (0.36, 0.34), (-0.36, 0.34)]));
                add(path(&arc(0.0, 0.34, 0.36, 0.10, 0.0, PI, 12)));
            }
            Icon::Capsule => {
                add(path(&arc(0.0, -0.18, 0.24, 0.24, PI, TAU, 12)));
                add(path(&arc(0.0, 0.18, 0.24, 0.24, 0.0, PI, 12)));
                add(path(&[(-0.24, -0.18), (-0.24, 0.18)]));
                add(path(&[(0.24, -0.18), (0.24, 0.18)]));
            }
            Icon::Torus => {
                add(path(&arc(0.0, 0.0, 0.42, 0.42, 0.0, TAU, 24)));
                add(path(&arc(0.0, 0.0, 0.18, 0.18, 0.0, TAU, 16)));
            }
            Icon::Plane => {
                add(closed(&[
                    (-0.42, 0.22),
                    (-0.12, -0.22),
                    (0.42, -0.22),
                    (0.12, 0.22),
                ]));
            }
            Icon::Lock => {
                add(Shape::rect_stroke(
                    rect(-0.34, -0.02, 0.34, 0.42),
                    CornerRadius::same(2),
                    st,
                    StrokeKind::Inside,
                ));
                add(path(&arc(0.0, -0.02, 0.22, 0.30, PI, TAU, 12)));
                add(Shape::circle_filled(q(0.0, 0.20), size * 0.07, color));
            }
            Icon::Unlock => {
                add(Shape::rect_stroke(
                    rect(-0.34, -0.02, 0.34, 0.42),
                    CornerRadius::same(2),
                    st,
                    StrokeKind::Inside,
                ));
                // Shackle swung open to the side.
                add(path(&arc(0.30, -0.20, 0.20, 0.24, PI, TAU, 12)));
                add(path(&[(0.10, -0.20), (0.10, -0.02)]));
                add(Shape::circle_filled(q(0.0, 0.20), size * 0.07, color));
            }
            Icon::Sun => {
                add(path(&arc(0.0, 0.0, 0.18, 0.18, 0.0, TAU, 16)));
                for i in 0..8 {
                    let (sin, cos) = (i as f32 * TAU / 8.0).sin_cos();
                    add(path(&[(0.30 * cos, 0.30 * sin), (0.44 * cos, 0.44 * sin)]));
                }
            }
            Icon::Ungroup => {
                // An open-topped folder with its contents lifting out.
                add(path(&[
                    (-0.2, -0.12),
                    (-0.45, -0.12),
                    (-0.45, 0.44),
                    (0.45, 0.44),
                    (0.45, -0.12),
                    (0.2, -0.12),
                ]));
                add(path(&[(0.0, 0.22), (0.0, -0.44)]));
                add(path(&[(-0.18, -0.26), (0.0, -0.44), (0.18, -0.26)]));
            }
            Icon::Minimize => {
                add(path(&[(-0.4, 0.18), (0.4, 0.18)]));
            }
            Icon::Plus => {
                add(path(&[(0.0, -0.4), (0.0, 0.4)]));
                add(path(&[(-0.4, 0.0), (0.4, 0.0)]));
            }
            Icon::Duplicate => {
                add(Shape::rect_stroke(
                    rect(-0.12, -0.12, 0.42, 0.42),
                    2.0,
                    st,
                    StrokeKind::Inside,
                ));
                add(path(&[
                    (-0.4, 0.2),
                    (-0.4, -0.4),
                    (0.2, -0.4),
                    (0.2, -0.12),
                ]));
            }
            Icon::Drop => add(closed(&[
                (0.0, -0.5),
                (0.3, -0.08),
                (0.36, 0.1),
                (0.26, 0.34),
                (0.0, 0.46),
                (-0.26, 0.34),
                (-0.36, 0.1),
                (-0.3, -0.08),
            ])),
            Icon::Sphere => {
                add(Shape::circle_stroke(q(0.0, 0.0), 0.42 * size, st));
                add(path(&[(-0.42, 0.0), (0.42, 0.0)]));
                add(closed(&arc(0.0, 0.0, 0.18, 0.42, 0.0, TAU, 20)));
            }
            Icon::Cylinder => {
                add(closed(&arc(0.0, -0.3, 0.36, 0.14, 0.0, TAU, 16)));
                add(path(&[(-0.36, -0.3), (-0.36, 0.3)]));
                add(path(&[(0.36, -0.3), (0.36, 0.3)]));
                add(path(&arc(0.0, 0.3, 0.36, 0.14, 0.0, PI, 12)));
            }
            Icon::Grid => {
                add(Shape::rect_stroke(
                    rect(-0.42, -0.42, 0.42, 0.42),
                    1.0,
                    st,
                    StrokeKind::Inside,
                ));
                add(path(&[(-0.42, -0.14), (0.42, -0.14)]));
                add(path(&[(-0.42, 0.14), (0.42, 0.14)]));
                add(path(&[(-0.14, -0.42), (-0.14, 0.42)]));
                add(path(&[(0.14, -0.42), (0.14, 0.42)]));
            }
            Icon::Check => {
                add(Shape::rect_stroke(
                    rect(-0.42, -0.42, 0.42, 0.42),
                    3.0,
                    st,
                    StrokeKind::Inside,
                ));
                add(path(&[(-0.2, 0.0), (-0.05, 0.16), (0.22, -0.14)]));
            }
            Icon::Folder => add(closed(&[
                (-0.45, -0.32),
                (-0.14, -0.32),
                (-0.02, -0.18),
                (0.45, -0.18),
                (0.45, 0.34),
                (-0.45, 0.34),
            ])),
            Icon::File => {
                add(closed(&[
                    (-0.32, -0.45),
                    (0.1, -0.45),
                    (0.34, -0.2),
                    (0.34, 0.45),
                    (-0.32, 0.45),
                ]));
                add(path(&[(0.1, -0.45), (0.1, -0.2), (0.34, -0.2)]));
            }
            Icon::Globe => {
                add(closed(&arc(0.0, 0.0, 0.45, 0.45, 0.0, TAU, 24)));
                add(closed(&arc(0.0, 0.0, 0.2, 0.45, 0.0, TAU, 20)));
                add(path(&[(-0.45, 0.0), (0.45, 0.0)]));
            }
            Icon::Pencil => {
                add(closed(&[
                    (-0.42, 0.42),
                    (-0.34, 0.18),
                    (0.22, -0.38),
                    (0.38, -0.22),
                    (-0.18, 0.34),
                ]));
                add(path(&[(0.1, -0.26), (0.26, -0.1)]));
            }
            Icon::ArrowUp => {
                add(path(&[(0.0, 0.38), (0.0, -0.36)]));
                add(path(&[(-0.28, -0.08), (0.0, -0.36), (0.28, -0.08)]));
            }
            Icon::ArrowDown => {
                add(path(&[(0.0, -0.38), (0.0, 0.36)]));
                add(path(&[(-0.28, 0.08), (0.0, 0.36), (0.28, 0.08)]));
            }
            Icon::Close => {
                add(path(&[(-0.28, -0.28), (0.28, 0.28)]));
                add(path(&[(-0.28, 0.28), (0.28, -0.28)]));
            }
            Icon::Cut => {
                add(closed(&arc(-0.24, 0.26, 0.14, 0.14, 0.0, TAU, 14)));
                add(closed(&arc(0.24, 0.26, 0.14, 0.14, 0.0, TAU, 14)));
                add(path(&[(-0.15, 0.15), (0.28, -0.42)]));
                add(path(&[(0.15, 0.15), (-0.28, -0.42)]));
            }
            Icon::Paste => {
                add(closed(&[
                    (-0.34, -0.3),
                    (0.34, -0.3),
                    (0.34, 0.44),
                    (-0.34, 0.44),
                ]));
                add(closed(&[
                    (-0.16, -0.44),
                    (0.16, -0.44),
                    (0.16, -0.2),
                    (-0.16, -0.2),
                ]));
                add(path(&[(-0.16, 0.06), (0.16, 0.06)]));
                add(path(&[(-0.16, 0.24), (0.16, 0.24)]));
            }
            Icon::Layers => {
                add(closed(&[
                    (0.0, -0.42),
                    (0.45, -0.18),
                    (0.0, 0.06),
                    (-0.45, -0.18),
                ]));
                add(path(&[(-0.45, 0.06), (0.0, 0.3), (0.45, 0.06)]));
                add(path(&[(-0.45, 0.28), (0.0, 0.5), (0.45, 0.28)]));
            }
        }
    }
}
