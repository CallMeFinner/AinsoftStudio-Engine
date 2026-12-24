//! Top bar: brand, undo/redo, save, workspace tabs, run controls, fps.

use egui::{vec2, Align, Align2, FontId, Frame, Layout, RichText, Sense, Stroke, StrokeKind};

use super::icons::Icon;
use super::widgets::{self, Pill, PillStyle, Tone};
use super::{theme, EditorState, FrameInfo, RunState, Workspace};

const RUN_W: f32 = 3.0 * 48.0 + 2.0 * 8.0;
const RIGHT_W: f32 = 200.0;

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState, info: &FrameInfo) {
    egui::Panel::top("ainsoft_top_bar")
        .exact_size(66.0)
        .resizable(false)
        .frame(Frame::new().fill(theme::TOP_BAR))
        .show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter()
                .hline(r.x_range(), r.bottom(), Stroke::new(1.0, theme::LINE));
            ui.horizontal_centered(|ui| {
                ui.add_space(14.0);
                brand(ui);
                ui.add_space(10.0);

                // Back to lobby, like the reference: arrow + world name.
                let world = st.current_world.clone();
                let (rect, resp) = ui.allocate_exact_size(vec2(190.0, 40.0), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(9),
                    if resp.hovered() {
                        theme::HOVER
                    } else {
                        theme::PANEL
                    },
                );
                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(9),
                    Stroke::new(1.0, theme::LINE_2),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 16.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("<-  {world}"),
                    egui::FontId::proportional(16.0),
                    theme::TEXT,
                );
                if resp.clicked() {
                    st.workspace = Workspace::Home;
                }
                ui.add_space(10.0);

                let btn = vec2(40.0, 40.0);
                if widgets::icon_button(ui, Icon::Undo, btn, Tone::Plain, false, st.can_undo())
                    .clicked()
                {
                    st.undo();
                }
                if widgets::icon_button(ui, Icon::Redo, btn, Tone::Plain, false, st.can_redo())
                    .clicked()
                {
                    st.redo();
                }
                if Pill::new("Save")
                    .icon(Icon::Save)
                    .style(PillStyle::Outlined)
                    .height(40.0)
                    .show(ui)
                    .clicked()
                {
                    st.save_requested = true;
                }

                // Center the tabs, using their width from the last frame
                let width_id = egui::Id::unique("ainsoft_tabs_width");
                let last_w = ui.ctx().data_mut(|d| d.get_temp::<f32>(width_id));
                let left = r.center().x - last_w.unwrap_or(360.0) / 2.0;
                ui.add_space((left - ui.cursor().left()).max(8.0));
                let tabs_w = workspace_tabs(ui, st);
                if last_w != Some(tabs_w) {
                    ui.ctx().data_mut(|d| d.insert_temp(width_id, tabs_w));
                    ui.ctx().request_repaint();
                }

                if Pill::new("Export")
                    .style(PillStyle::Outlined)
                    .height(40.0)
                    .show(ui)
                    .clicked()
                {
                    st.export_open = true;
                }
                ui.add_space((ui.available_width() - RUN_W - RIGHT_W - 40.0).max(8.0));
                run_controls(ui, st);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(14.0);
                    let menu = widgets::icon_button(ui, Icon::Menu, btn, Tone::Plain, false, true);
                    egui::Popup::menu(&menu).show(|ui| {
                        ui.set_min_width(170.0);
                        if ui.button("Save").clicked() {
                            st.save_requested = true;
                        }
                        if ui.button("Fullscreen").clicked() {
                            st.toggle_fullscreen();
                        }
                        ui.checkbox(&mut st.show_explorer, "Explorer");
                        ui.checkbox(&mut st.show_inspector, "Inspector");
                        ui.checkbox(&mut st.show_console, "Console");
                    });
                    fps_chip(ui, info.fps);
                });
            });
        });
}

fn brand(ui: &mut egui::Ui) {
    // Aino logo, transparent, decoded once from embedded RGBA.
    let texture = ui
        .ctx()
        .data_mut(|data| data.get_temp::<egui::TextureHandle>(egui::Id::unique("ainsoft_logo")));
    let texture = match texture {
        Some(texture) => texture,
        None => {
            let raw = decode_b64(include_str!("logo_rgba.b64"));
            let image = egui::ColorImage::from_rgba_unmultiplied([96, 96], &raw);
            let texture =
                ui.ctx()
                    .load_texture("ainsoft_logo", image, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|data| {
                data.insert_temp(egui::Id::unique("ainsoft_logo"), texture.clone())
            });
            texture
        }
    };
    ui.image((texture.id(), vec2(44.0, 44.0)));
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(9.0);
        ui.label(RichText::new("Ainsoft Studio").size(22.0).strong());
        ui.label(RichText::new("Game Engine").size(11.0).color(theme::MUTED));
    });
}

fn workspace_tabs(ui: &mut egui::Ui, st: &mut EditorState) -> f32 {
    let tabs = [
        (Workspace::Home, "Home", Icon::Home),
        (Workspace::Model, "Model", Icon::Cube),
        (Workspace::Ui, "UI", Icon::Layout),
        (Workspace::Script, "Script", Icon::Code),
    ];
    Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(12.0)
        .inner_margin(4.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (ws, label, icon) in tabs {
                    let clicked = Pill::new(label)
                        .icon(icon)
                        .style(PillStyle::Tab)
                        .selected(st.workspace == ws)
                        .height(38.0)
                        .show(ui)
                        .clicked();
                    if clicked {
                        st.workspace = ws;
                    }
                }
            });
        })
        .response
        .rect
        .width()
}

fn run_controls(ui: &mut egui::Ui, st: &mut EditorState) {
    let size = vec2(48.0, 44.0);
    if widgets::icon_button(
        ui,
        Icon::Play,
        size,
        Tone::Green,
        st.run == RunState::Playing,
        true,
    )
    .clicked()
    {
        st.play();
    }
    if widgets::icon_button(
        ui,
        Icon::Pause,
        size,
        Tone::Plain,
        st.run == RunState::Paused,
        true,
    )
    .clicked()
    {
        st.toggle_pause();
    }
    if widgets::icon_button(ui, Icon::Stop, size, Tone::Red, false, true).clicked() {
        st.stop();
    }
}

fn fps_chip(ui: &mut egui::Ui, fps: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(116.0, 40.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 10.0, theme::PANEL_2);
    p.rect_stroke(r, 10.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    p.circle_filled(egui::pos2(r.left() + 20.0, r.center().y), 5.0, theme::GREEN);
    p.text(
        egui::pos2(r.left() + 36.0, r.center().y),
        Align2::LEFT_CENTER,
        format!("{fps:.0} fps"),
        FontId::proportional(15.0),
        theme::TEXT,
    );
}

pub(crate) fn decode_b64(input: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        } as u32;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

pub(crate) fn export_dialog(ui: &mut egui::Ui, st: &mut EditorState) {
    if !st.export_open {
        return;
    }
    let mut open = true;
    egui::Window::new("Export APK")
        .open(&mut open)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            egui::Grid::new("export_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("Game name");
                    ui.text_edit_singleline(&mut st.export_name);
                    ui.end_row();
                    ui.label("Package");
                    ui.text_edit_singleline(&mut st.export_package);
                    ui.end_row();
                    ui.label("Version");
                    ui.text_edit_singleline(&mut st.export_version);
                    ui.end_row();
                });
            ui.label("Check -> Compile -> Package -> Align -> Sign");
            if !st.export_status.is_empty() {
                ui.label(&st.export_status);
            }
            ui.horizontal(|ui| {
                if ui.button("Build APK").clicked() {
                    st.export_status = match crate::export::compile(&st.scene) {
                        Ok(pack) => format!("Compiled game.pack ({} bytes)", pack.len()),
                        Err(error) => error,
                    };
                }
                if ui.button("Cancel").clicked() {
                    st.export_open = false;
                }
            });
        });
    if !open {
        st.export_open = false;
    }
}
