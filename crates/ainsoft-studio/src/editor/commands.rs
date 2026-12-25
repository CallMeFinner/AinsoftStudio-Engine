//! Command search: every editor action in one filterable list.

use egui::{vec2, RichText};

use super::icons::Icon;
use super::{theme, widgets, EditorState, Tool, Workspace};

type Command = (&'static str, fn(&mut EditorState));

const COMMANDS: &[Command] = &[
    ("Add object", |s| s.show_add_menu = true),
    ("Duplicate selection", |s| s.duplicate_selected()),
    ("Delete selection", |s| s.delete_selected()),
    ("Drop to ground", |s| s.drop_to_ground()),
    ("Focus camera on selection", |s| s.focus_selection()),
    ("Toggle fly camera", |s| s.fly_mode = !s.fly_mode),
    ("View: perspective", |s| s.view_request = Some((0.61, 0.42))),
    ("View: front", |s| s.view_request = Some((0.0, 0.0))),
    ("View: side", |s| {
        s.view_request = Some((std::f32::consts::FRAC_PI_2, 0.0));
    }),
    ("View: top", |s| s.view_request = Some((0.0, 1.45))),
    ("Toggle grid snap", |s| s.snap_grid = !s.snap_grid),
    ("Toggle angle snap", |s| s.snap_angle = !s.snap_angle),
    ("Toggle surface snap", |s| s.snap_surface = !s.snap_surface),
    ("Tool: select", |s| s.tool = Tool::Select),
    ("Tool: move", |s| s.tool = Tool::Move),
    ("Tool: rotate", |s| s.tool = Tool::Rotate),
    ("Tool: scale", |s| s.tool = Tool::Scale),
    ("Group into folder", |s| s.group_selected()),
    ("Save as prefab", |s| s.save_prefab()),
    ("Lock or unlock selection", |s| s.toggle_lock_targets()),
    ("Undo", |s| s.undo()),
    ("Redo", |s| s.redo()),
    ("Save world", |s| s.save_requested = true),
    ("Play", |s| s.play()),
    ("Stop", |s| s.stop()),
    ("Fullscreen", |s| s.toggle_fullscreen()),
    ("Open script editor", |s| s.workspace = Workspace::Script),
    ("Open UI editor", |s| s.workspace = Workspace::Ui),
];

fn matching(search: &str) -> impl Iterator<Item = &'static Command> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    COMMANDS.iter().filter(move |(label, _)| {
        let label = label.to_lowercase();
        words.iter().all(|w| label.contains(w))
    })
}

pub(super) fn show(ctx: &egui::Context, st: &mut EditorState) {
    if !st.show_commands {
        return;
    }
    let height = (ctx.content_rect().height() - 180.0).clamp(140.0, 420.0);
    let mut run = None;
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("commands"))
        .frame(widgets::panel_frame().inner_margin(16.0))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Commands").size(18.0).color(theme::TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = widgets::close_button(ui);
                });
            });
            widgets::search_field(
                ui,
                &mut st.command_search,
                "Search commands...",
                Icon::Search,
                40.0,
            );
            egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| {
                    for (label, action) in matching(&st.command_search) {
                        let button = egui::Button::new(*label).min_size(vec2(360.0, 36.0));
                        if ui.add(button).clicked() {
                            run = Some(*action);
                        }
                    }
                });
        });
    if close || run.is_some() || modal.should_close() {
        st.show_commands = false;
        st.command_search.clear();
    }
    if let Some(action) = run {
        action(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_all_words_in_any_order() {
        let found: Vec<_> = matching("ground drop").map(|c| c.0).collect();
        assert_eq!(found, ["Drop to ground"]);
    }
}
