//! Bottom status bar: current page, tool, selection, node count, GPU.

use egui::{pos2, vec2, Align, Frame, Layout, RichText, Sense, Stroke};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState, FrameInfo, RunState};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState, info: &FrameInfo) {
    egui::Panel::bottom("ainsoft_status_bar")
        .exact_size(48.0)
        .resizable(false)
        .frame(Frame::new().fill(theme::STATUS_BAR))
        .show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter()
                .hline(r.x_range(), r.top(), Stroke::new(1.0, theme::LINE));
            ui.horizontal_centered(|ui| {
                ui.add_space(12.0);
                if crumb(ui, st.current_world.trim_end_matches(".world")) {
                    st.workspace = super::Workspace::Home;
                }
                ui.add_space(8.0);
                item(
                    ui,
                    Some(st.tool.icon()),
                    &format!("{} tool", st.tool.label()),
                );
                let selected = st.targets().len();
                item(ui, Some(Icon::Check), &format!("{selected} selected"));
                widgets::separator(ui, 18.0);
                // Console button between selected and nodes.
                if ui
                    .add(
                        egui::Label::new(RichText::new("Console").color(if st.show_console {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        }))
                        .sense(egui::Sense::click()),
                    )
                    .clicked()
                {
                    st.show_console = !st.show_console;
                }
                widgets::separator(ui, 18.0);
                item(
                    ui,
                    Some(Icon::Layers),
                    &format!(
                        "{} nodes",
                        st.scene
                            .nodes()
                            .iter()
                            .filter(|n| n.kind != ainsoft_core::NodeKind::Group)
                            .count()
                    ),
                );
                widgets::separator(ui, 18.0);
                item(ui, None, info.backend_name);
                item(ui, None, info.adapter_name);
                if let Some((text, error)) = &st.notice {
                    widgets::separator(ui, 18.0);
                    let color = if *error { theme::RED } else { theme::TEXT_SOFT };
                    ui.label(RichText::new(text).size(14.0).color(color));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(14.0);
                    let (r, chevron) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    let icon = if st.show_console {
                        Icon::ChevDown
                    } else {
                        Icon::ChevRight
                    };
                    icon.paint(ui.painter(), r.center(), 14.0, theme::MUTED);
                    if chevron.clicked() {
                        st.show_console = !st.show_console;
                    }
                    let (text, color) = match st.run {
                        RunState::Stopped => ("Ready", theme::GREEN),
                        RunState::Playing => ("Running", theme::GREEN),
                        RunState::Paused => ("Paused", egui::Color32::from_rgb(0xe0, 0xa8, 0x2e)),
                    };
                    ui.label(RichText::new(text).size(14.0).color(theme::TEXT_SOFT));
                    let (d, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 5.0, color);
                });
            });
        });
}

fn crumb(ui: &mut egui::Ui, label: &str) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(92.0, 36.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 9.0, theme::CRUMB_BG);
    Icon::Home.paint(
        p,
        pos2(r.left() + 22.0, r.center().y),
        18.0,
        egui::Color32::WHITE,
    );
    p.text(
        pos2(r.left() + 42.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        egui::Color32::WHITE,
    );
    response.clicked()
}

fn item(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if let Some(icon) = icon {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            icon.paint(ui.painter(), r.center(), 16.0, theme::MUTED);
        }
        ui.label(RichText::new(text).size(14.0).color(theme::MUTED));
    });
    ui.add_space(6.0);
}
