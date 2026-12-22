//! Center panel: transparent over the wgpu viewport, with the tool
//! bar, Persp button, Delete/Add/Duplicate bar and the axis gizmo.

use egui::{
    pos2, vec2, Align2, Area, FontId, Frame, Id, Order, Painter, Pos2, Shape, Stroke, Vec2,
};

use super::icons::Icon;
use super::widgets::{self, Pill, PillStyle};
use super::{theme, EditorState, RunState, Tool};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let ctx = ui.ctx().clone();
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(6.0))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            st.viewport_rect = rect;

            // Axis gizmo follows camera orbit.
            let (sy, cy) = st.camera_yaw.sin_cos();
            let (sp, cp) = st.camera_pitch.sin_cos();
            let right = [cy, 0.0, -sy];
            let up = [-sy * sp, cp, -cy * sp];
            let project = |axis: [f32; 3]| {
                vec2(
                    (axis[0] * right[0] + axis[1] * right[1] + axis[2] * right[2]) * 44.0,
                    -(axis[0] * up[0] + axis[1] * up[1] + axis[2] * up[2]) * 44.0,
                )
            };
            let dirs = [
                project([1.0, 0.0, 0.0]),
                project([0.0, 1.0, 0.0]),
                project([0.0, 0.0, 1.0]),
            ];
            if !st.fullscreen {
                axes_gizmo(ui.painter(), rect.left_top() + vec2(82.0, 72.0), dirs);
            }

            st.ui_rects.clear();
            if st.run != RunState::Stopped {
                hud_overlay(&ctx, st, rect);
            }
            if st.fullscreen {
                fullscreen_button(&ctx, st, pos2(rect.right() - 34.0, rect.bottom() - 26.0));
                return;
            }
            let bar = tool_bar(&ctx, st, pos2(rect.center().x, rect.top() + 24.0));
            // Persp is ~140 wide. If the viewport is too narrow to fit it
            // beside the tool bar, put it under the bar, not on top of it.
            let persp_y = if bar.right() + 156.0 > rect.right() {
                bar.bottom() + 8.0
            } else {
                rect.top() + 26.0
            };
            persp_button(&ctx, st, pos2(rect.right() - 16.0, persp_y));
            action_bar(&ctx, st, pos2(rect.center().x, rect.bottom() - 24.0));
            // No fullscreen icon in the viewport; the Explorer icon
            // button beside + enters fullscreen. The icon only
            // appears while fullscreen, to exit.
        });
}

fn tool_bar(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) -> egui::Rect {
    let shown = Area::new(Id::unique("ainsoft_vp_tools"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::CENTER_TOP)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for tool in Tool::ALL {
                        let clicked = Pill::new(tool.label())
                            .icon(tool.icon())
                            .selected(st.tool == tool)
                            .height(36.0)
                            .show(ui)
                            .clicked();
                        if clicked {
                            st.tool = tool;
                        }
                    }
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
    shown.response.rect
}

fn persp_button(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_persp"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            // Only the perspective view exists so far.
            ui.add_enabled_ui(false, |ui| {
                Pill::new("Persp")
                    .icon(Icon::Cube)
                    .style(PillStyle::Outlined)
                    .height(38.0)
                    .chevron()
                    .show(ui);
            });
        });
    st.ui_rects.push(shown.response.rect);
}

fn action_bar(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_actions"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::CENTER_BOTTOM)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if Pill::new("Delete")
                        .icon(Icon::Trash)
                        .height(36.0)
                        .show(ui)
                        .clicked()
                    {
                        st.delete_selected();
                    }
                    widgets::separator(ui, 22.0);
                    if Pill::new("Add")
                        .icon(Icon::Plus)
                        .height(36.0)
                        .show(ui)
                        .clicked()
                    {
                        st.show_add_menu = true;
                    }
                    widgets::separator(ui, 22.0);
                    if Pill::new("Duplicate")
                        .icon(Icon::Duplicate)
                        .height(36.0)
                        .show(ui)
                        .clicked()
                    {
                        st.duplicate_selected();
                    }
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
}

/// Small X/Y/Z orientation gizmo; `dirs` are screen-space axis vectors.
fn axes_gizmo(p: &Painter, origin: Pos2, dirs: [Vec2; 3]) {
    for (i, dir) in dirs.into_iter().enumerate() {
        let color = theme::AXIS[i];
        let end = origin + dir;
        p.line_segment([origin, end], Stroke::new(2.0, color));
        let n = dir.normalized();
        let perp = vec2(-n.y, n.x);
        p.add(Shape::convex_polygon(
            vec![
                end + n * 7.0,
                end - n * 3.0 + perp * 5.0,
                end - n * 3.0 - perp * 5.0,
            ],
            color,
            Stroke::NONE,
        ));
        p.text(
            end + n * 16.0,
            Align2::CENTER_CENTER,
            ["X", "Y", "Z"][i],
            FontId::proportional(17.0),
            color,
        );
    }
}

fn fullscreen_button(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_fullscreen"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_BOTTOM)
        .show(ctx, |ui| {
            // Icon only, no background plate.
            let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 44.0), egui::Sense::click());
            let press = ui
                .ctx()
                .animate_value_with_time(
                    Id::unique("fullscreen_press"),
                    if resp.is_pointer_button_down_on() {
                        1.0
                    } else {
                        0.0
                    },
                    0.08,
                )
                .clamp(0.0, 1.0);
            Icon::Compress.paint(
                ui.painter(),
                rect.center(),
                34.0 * (1.0 - 0.12 * press),
                theme::TEXT.linear_multiply(0.55),
            );
            if resp.clicked() {
                st.toggle_fullscreen();
            }
        });
    st.ui_rects.push(shown.response.rect);
}

/// Game HUD from the UI canvas, shown over the viewport in Play.
fn hud_overlay(ctx: &egui::Context, st: &EditorState, rect: egui::Rect) {
    let mut y = rect.top() + 18.0;
    for (kind, text, px, py, _scale, _opacity, visible) in &st.scene.ui_elements {
        if !visible {
            continue;
        }
        let pos = if *px != 50.0 || *py != 50.0 {
            pos2(
                rect.left() + rect.width() * px / 100.0,
                rect.top() + rect.height() * py / 100.0,
            )
        } else {
            match kind.as_str() {
                "Joystick" => pos2(rect.left() + 90.0, rect.bottom() - 90.0),
                "Jump Button" => pos2(rect.right() - 90.0, rect.bottom() - 90.0),
                "Pause Button" => pos2(rect.right() - 50.0, rect.top() + 40.0),
                "Attack Button" => pos2(rect.right() - 90.0, rect.bottom() - 170.0),
                "Interact Button" => pos2(rect.right() - 220.0, rect.bottom() - 90.0),
                "Crosshair" => rect.center(),
                "Minimap" => pos2(rect.right() - 170.0, rect.top() + 24.0),
                _ => {
                    let p = pos2(rect.left() + 24.0, y);
                    y += 44.0;
                    p
                }
            }
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("ainsoft_hud"),
        ));
        if kind == "Joystick" {
            painter.circle_stroke(pos, 52.0, Stroke::new(2.0, theme::TEXT_SOFT));
            painter.circle_filled(pos, 22.0, theme::PANEL_2);
        } else if kind.contains("Button") {
            let r = egui::Rect::from_center_size(pos, vec2(120.0, 52.0));
            painter.rect_filled(r, 26.0, theme::PANEL_2);
            painter.rect_stroke(
                r,
                26.0,
                Stroke::new(1.0, theme::LINE),
                egui::StrokeKind::Inside,
            );
            painter.text(
                pos,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(17.0),
                theme::TEXT_SOFT,
            );
        } else if kind == "Crosshair" {
            for d in [
                vec2(18.0, 0.0),
                vec2(-18.0, 0.0),
                vec2(0.0, 18.0),
                vec2(0.0, -18.0),
            ] {
                painter.line_segment([pos + d * 0.4, pos + d], Stroke::new(2.0, theme::TEXT_SOFT));
            }
        } else if kind == "Minimap" {
            let r = egui::Rect::from_min_size(pos, vec2(146.0, 110.0));
            painter.rect_filled(r, 12.0, theme::PANEL_2);
            painter.rect_stroke(
                r,
                12.0,
                Stroke::new(1.0, theme::LINE),
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(r.center(), 5.0, theme::ACCENT);
        } else if kind == "Panel" {
            let r = egui::Rect::from_min_size(pos, vec2(260.0, 120.0));
            painter.rect_filled(r, 12.0, theme::PANEL_2);
            painter.rect_stroke(
                r,
                12.0,
                Stroke::new(1.0, theme::LINE),
                egui::StrokeKind::Inside,
            );
            painter.text(
                pos + vec2(14.0, 12.0),
                Align2::LEFT_TOP,
                text,
                FontId::proportional(16.0),
                theme::TEXT_SOFT,
            );
        } else if kind == "Checkbox" {
            let r = egui::Rect::from_min_size(pos, vec2(24.0, 24.0));
            painter.rect_stroke(
                r,
                6.0,
                Stroke::new(2.0, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
            painter.text(
                pos + vec2(34.0, 0.0),
                Align2::LEFT_TOP,
                text,
                FontId::proportional(18.0),
                theme::TEXT_SOFT,
            );
        } else if kind == "Slider" || kind == "Mana Bar" || kind == "Health Bar" {
            let r = egui::Rect::from_min_size(pos, vec2(220.0, 20.0));
            painter.rect_filled(r, 10.0, theme::PANEL_2);
            painter.rect_filled(
                egui::Rect::from_min_size(pos, vec2(220.0, 20.0)),
                10.0,
                theme::ACCENT,
            );
            painter.text(
                pos + vec2(0.0, 26.0),
                Align2::LEFT_TOP,
                text,
                FontId::proportional(14.0),
                theme::TEXT_SOFT,
            );
        } else {
            painter.text(
                pos,
                Align2::LEFT_TOP,
                text,
                FontId::proportional(24.0),
                theme::TEXT_SOFT,
            );
        }
    }
}
