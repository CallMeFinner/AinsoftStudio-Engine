//! Center panel: transparent over the wgpu viewport, with the tool
//! bar, view cube and Delete/Add/Duplicate bar.

use egui::{pos2, vec2, Align2, Area, Frame, Id, Order, Pos2};

use super::icons::Icon;
use super::widgets::{self, Pill};
use super::{theme, EditorState, RunState, Tool};
use ainsoft_core::glam::Vec3;

#[rustfmt::skip]
mod chrome;

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let ctx = ui.ctx().clone();
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(6.0))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            st.viewport_rect = rect;

            st.ui_rects.clear();
            st.fly_input = Vec3::ZERO;
            if st.run != RunState::Stopped {
                hud_overlay(&ctx, st, rect);
            }
            if st.fullscreen {
                fullscreen_button(&ctx, st, pos2(rect.right() - 34.0, rect.bottom() - 26.0));
                return;
            }
            // LT: transform tools.
            let bar = tool_bar(&ctx, st, pos2(rect.left() + 10.0, rect.top() + 150.0));
            if st.fly_mode {
                fly_pad(&ctx, st, pos2(bar.right() + 8.0, rect.bottom() - 70.0));
            }
            chrome::view_cube(&ctx, st, pos2(rect.right() - 4.0, rect.top() + 4.0));
            // RT: snapping and camera helpers, under the view cube.
            extra_bar(&ctx, st, pos2(rect.right() - 10.0, rect.top() + 150.0));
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
        .pivot(Align2::LEFT_TOP)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, tool) in Tool::ALL.iter().copied().enumerate() {
                        if i > 0 {
                            chrome::divider(ui);
                        }
                        let glyph = chrome::icon(tool.icon());
                        if chrome::button(ui, glyph, st.tool == tool, tool.label()) {
                            st.tool = tool;
                        }
                    }
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
    shown.response.rect
}

/// Snapping and camera helpers, under the view cube.
fn extra_bar(ctx: &egui::Context, st: &mut EditorState, pos: Pos2) -> egui::Rect {
    let shown = Area::new(Id::unique("ainsoft_vp_extra"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            widgets::float_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if chrome::button(ui, chrome::GRID, st.snap_grid, "Grid") {
                        st.snap_grid = !st.snap_grid;
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::ANGLE, st.snap_angle, "Angle") {
                        st.snap_angle = !st.snap_angle;
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::SURFACE, st.snap_surface, "Surface") {
                        st.snap_surface = !st.snap_surface;
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::DROP, false, "Drop") {
                        st.drop_to_ground();
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::FOCUS, false, "Focus") {
                        st.focus_selection();
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::FLY, st.fly_mode, "Fly") {
                        st.fly_mode = !st.fly_mode;
                    }
                    chrome::divider(ui);
                    if chrome::button(ui, chrome::SEARCH, false, "Search") {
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
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if chrome::button(ui, chrome::DELETE, false, "Delete") {
                        st.delete_selected();
                    }
                    widgets::separator(ui, 22.0);
                    if chrome::button(ui, chrome::ADD, false, "Add") {
                        st.show_add_menu = true;
                    }
                    widgets::separator(ui, 22.0);
                    if chrome::button(ui, chrome::DUPLICATE, false, "Duplicate") {
                        st.duplicate_selected();
                    }
                });
            });
        });
    st.ui_rects.push(shown.response.rect);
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
