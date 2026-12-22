//! Center panel: transparent over the wgpu viewport, with the tool
//! bar, Persp button, Delete/Add/Duplicate bar and the axis gizmo.

use egui::{
    pos2, vec2, Align2, Area, FontId, Frame, Id, Order, Painter, Pos2, Shape, Stroke, Vec2,
};

use super::icons::Icon;
use super::menu;
use super::widgets::{self, Pill, PillStyle};
use super::{theme, EditorState, RunState, Tool};
use ainsoft_core::glam::Vec3;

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
            st.fly_input = Vec3::ZERO;
            if st.run != RunState::Stopped {
                hud_overlay(&ctx, st, rect);
            }
            if st.fullscreen {
                fullscreen_button(&ctx, st, pos2(rect.right() - 34.0, rect.bottom() - 26.0));
                return;
            }
            let bar = tool_bar(&ctx, st, pos2(rect.center().x, rect.top() + 24.0));
            let extras = extra_bar(&ctx, st, pos2(rect.center().x, bar.bottom() + 6.0));
            if st.fly_mode {
                fly_pad(&ctx, st, pos2(rect.left() + 16.0, rect.bottom() - 70.0));
            }
            // Persp is ~140 wide. If the viewport is too narrow to fit it
            // beside the tool bar, put it under the bar, not on top of it.
            let persp_y = if bar.right() + 156.0 > rect.right() {
                extras.bottom() + 8.0
            } else {
                rect.top() + 26.0
            };
            persp_button(&ctx, st, pos2(rect.right() - 16.0, persp_y));
            if st.is_editing() {
                selection_chip(&ctx, st, pos2(rect.center().x, rect.bottom() - 78.0));
            }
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

/// Snapping and camera helpers, under the tool bar.
fn extra_bar(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) -> egui::Rect {
    let shown = Area::new(Id::unique("ainsoft_vp_extra"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::CENTER_TOP)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let pill = |ui: &mut egui::Ui, text: &str, on: bool| {
                        Pill::new(text).selected(on).height(30.0).show(ui).clicked()
                    };
                    if pill(ui, "Grid", st.snap_grid) {
                        st.snap_grid = !st.snap_grid;
                    }
                    if pill(ui, "Angle", st.snap_angle) {
                        st.snap_angle = !st.snap_angle;
                    }
                    if pill(ui, "Surface", st.snap_surface) {
                        st.snap_surface = !st.snap_surface;
                    }
                    if pill(ui, "Drop", false) {
                        st.drop_to_ground();
                    }
                    if pill(ui, "Focus", false) {
                        st.focus_selection();
                    }
                    if pill(ui, "Fly", st.fly_mode) {
                        st.fly_mode = !st.fly_mode;
                    }
                    if pill(ui, "Search", false) {
                        st.show_commands = true;
                    }
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
    shown.response.rect
}

/// Hold to move the camera while flying.
fn fly_pad(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_fly"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::LEFT_BOTTOM)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                let mut hold = |ui: &mut egui::Ui, text: &str, dir: Vec3| {
                    let button = egui::Button::new(text)
                        .min_size(vec2(64.0, 44.0))
                        .sense(egui::Sense::click_and_drag());
                    if ui.add(button).is_pointer_button_down_on() {
                        st.fly_input += dir;
                    }
                };
                egui::Grid::new("fly_grid").show(ui, |ui| {
                    hold(ui, "Up", Vec3::Y);
                    hold(ui, "Fwd", Vec3::Z);
                    hold(ui, "Down", Vec3::NEG_Y);
                    ui.end_row();
                    hold(ui, "Left", Vec3::NEG_X);
                    hold(ui, "Back", Vec3::NEG_Z);
                    hold(ui, "Right", Vec3::X);
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
}

const VIEWS: [(&str, (f32, f32)); 4] = [
    ("Persp", (0.61, 0.42)),
    ("Front", (0.0, 0.0)),
    ("Side", (std::f32::consts::FRAC_PI_2, 0.0)),
    ("Top", (0.0, 1.45)),
];

fn persp_button(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let shown = Area::new(Id::unique("ainsoft_vp_persp"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            // Each tap turns the camera to the next view.
            let near = |(yaw, pitch): (f32, f32)| {
                (st.camera_yaw - yaw).abs() < 0.02 && (st.camera_pitch - pitch).abs() < 0.02
            };
            let current = VIEWS.iter().position(|(_, view)| near(*view));
            let label = current.map_or("Persp", |i| VIEWS[i].0);
            let button = Pill::new(label)
                .icon(Icon::Cube)
                .style(PillStyle::Outlined)
                .height(38.0)
                .chevron()
                .show(ui);
            egui::Popup::menu(&button).show(|ui| {
                for (name, view) in VIEWS {
                    if menu::item(ui, Icon::Cube, name, false) {
                        st.view_request = Some(view);
                    }
                }
            });
        });
    st.ui_rects.push(shown.response.rect);
}

/// Says why the viewport behaves differently: Multi is on, or the
/// selection is locked. Tapping it while locked unlocks.
fn selection_chip(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) {
    let locked = st.all_targets_locked();
    let t = ctx.animate_bool_with_time(Id::unique("vp_chip"), locked || st.multi_mode, 0.18);
    if !(locked || st.multi_mode) {
        return;
    }
    let count = st.targets().len();
    let (icon, text) = if locked {
        (Icon::Lock, "Locked - tap to unlock".to_string())
    } else if count == 0 {
        (Icon::Layers, "Multi: tap objects to select".to_string())
    } else {
        (Icon::Layers, format!("Multi: {count} selected"))
    };
    let shown = Area::new(Id::unique("ainsoft_vp_chip"))
        .order(Order::Foreground)
        .fixed_pos(pos + vec2(0.0, 10.0 * (1.0 - t)))
        .pivot(Align2::CENTER_BOTTOM)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            widgets::float_frame().show(ui, |ui| {
                if Pill::new(&text)
                    .icon(icon)
                    .selected(!locked)
                    .height(30.0)
                    .show(ui)
                    .clicked()
                    && locked
                {
                    st.toggle_lock_targets();
                }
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
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::unique("ainsoft_hud"),
    ));
    let k = (rect.width() / 1604.0).min(rect.height() / 720.0);
    for (kind, text, x, y, scale, opacity, visible) in &st.scene.ui_elements {
        if *visible {
            let pos = rect.min + vec2(rect.width() * x, rect.height() * y) / 100.0;
            super::ui_editor::draw_element(&painter, kind, text, pos, k * scale, *opacity);
        }
    }
}
