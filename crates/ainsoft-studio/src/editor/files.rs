//! The Files tab: a small content browser with real world folders.

use egui::{pos2, vec2, Align2, FontId, Sense, Stroke, StrokeKind, Ui};

use super::icons::Icon;
use super::worlds::config;
use super::{menu, theme, touch_dnd, widgets, EditorState};

/// A world being dragged to another folder.
#[derive(Clone)]
struct WorldDrag(String);

enum Act {
    Open(String),
    Copy(String),
    Rename(String, String),
    StartRename(String),
    Delete(String),
    Move(String, Option<String>),
    DeleteFolder(String),
}

const KINDS: [(&str, &[&str]); 7] = [
    ("Content/Worlds", &[".world"]),
    ("Content/Scripts", &[".ae", ".aino"]),
    ("Content/Materials", &[".material"]),
    ("Content/Assets", &[".png", ".glb", ".wav"]),
    ("Config", &[".ini"]),
    ("Plugins", &[".plugin"]),
    ("Saved", &[".log", ".cache"]),
];

pub(crate) fn show(ui: &mut Ui, st: &mut EditorState) {
    let sort_id = egui::Id::unique("files_reverse");
    let rename_id = egui::Id::unique("files_rename");
    let closed_id = egui::Id::unique("files_closed_folders");
    let mut reverse = ui.data(|d| d.get_temp::<bool>(sort_id).unwrap_or(false));
    let mut renaming = ui.data(|d| d.get_temp::<(String, String)>(rename_id));
    let mut closed = ui.data(|d| d.get_temp::<Vec<String>>(closed_id).unwrap_or_default());
    let mut acts = Vec::new();
    touch_dnd::track(ui.ctx());
    let dragging = egui::DragAndDrop::has_any_payload(ui.ctx());

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: if dragging {
                egui::scroll_area::DragScroll::Never
            } else {
                egui::scroll_area::DragScroll::OnTouch
            },
            ..Default::default()
        })
        .show(ui, |ui| {
            touch_dnd::autoscroll(ui);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let width = ui.available_width() - 12.0;
                ui.allocate_ui(vec2(width, 34.0), |ui| {
                    widgets::search_field(
                        ui,
                        &mut st.files_search,
                        "Search files...",
                        Icon::Search,
                        34.0,
                    );
                });
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.add_space(6.0);
                if tool(ui, "World", Icon::Globe) {
                    st.add_world();
                }
                if tool(ui, "Folder", Icon::Folder) {
                    st.add_folder();
                }
                let order = if reverse { "Z-A" } else { "A-Z" };
                if tool(ui, order, Icon::Filter) {
                    reverse = !reverse;
                }
            });
            ui.add_space(8.0);

            let needle = st.files_search.to_ascii_lowercase();
            for (kind, (title, exts)) in KINDS.iter().enumerate() {
                let mut files: Vec<String> = st
                    .project_files
                    .iter()
                    .filter(|f| exts.iter().any(|e| f.ends_with(e)))
                    .filter(|f| f.to_ascii_lowercase().contains(&needle))
                    .cloned()
                    .collect();
                files.sort();
                if reverse {
                    files.reverse();
                }
                let shut = st.files_collapsed & (1 << kind) != 0 && needle.is_empty();
                let label = format!("{title}  ({})", files.len());
                let head = folder_row(ui, &label, 0, shut, kind == 0);
                if head.clicked() {
                    st.files_collapsed ^= 1 << kind;
                }
                if kind == 0 {
                    if shut && resting_on(ui, head.rect, "Content/Worlds") {
                        st.files_collapsed &= !1;
                    }
                    // Dropping on the Worlds header moves back to the root.
                    if let Some(drag) = touch_dnd::target::<WorldDrag>(ui, head.rect).1 {
                        acts.push(Act::Move(drag.0, None));
                    }
                }
                if shut {
                    continue;
                }
                if kind == 0 {
                    for folder in &st.folders {
                        let inside: Vec<_> = files
                            .iter()
                            .filter(|f| folder_of(f) == Some(folder.as_str()))
                            .collect();
                        let folded = closed.contains(folder) && needle.is_empty();
                        let head = folder_row(ui, folder, 1, folded, true);
                        if folded && resting_on(ui, head.rect, folder) {
                            closed.retain(|f| f != folder);
                        }
                        if head.clicked() {
                            if folded {
                                closed.retain(|f| f != folder);
                            } else {
                                closed.push(folder.clone());
                            }
                        }
                        if let Some(drag) = touch_dnd::target::<WorldDrag>(ui, head.rect).1 {
                            acts.push(Act::Move(drag.0, Some(folder.clone())));
                        }
                        head.context_menu(|ui| {
                            if menu::item(ui, Icon::Trash, "Delete empty folder", true) {
                                acts.push(Act::DeleteFolder(folder.clone()));
                            }
                        });
                        if !folded {
                            for file in inside {
                                file_row(ui, st, file, 2, &mut renaming, &mut acts);
                            }
                        }
                    }
                }
                for file in files.iter().filter(|f| folder_of(f).is_none()) {
                    file_row(ui, st, file, 1, &mut renaming, &mut acts);
                }
            }
        });

    for act in acts {
        match act {
            Act::Open(file) if file == config::FILE => st.open_config(ui.ctx()),
            Act::Open(file) => st.open_world(&file),
            Act::Copy(file) => {
                st.duplicate_world(&file);
            }
            Act::StartRename(file) => {
                let stem = base(&file).trim_end_matches(".world").to_string();
                renaming = Some((file, stem));
            }
            Act::Rename(file, stem) => {
                if st.rename_world(&file, &stem) {
                    renaming = None;
                }
            }
            Act::Delete(file) => st.remove_file(&file),
            Act::Move(file, folder) => {
                // Show where it went.
                closed.retain(|f| Some(f) != folder.as_ref());
                st.move_world(&file, folder.as_deref());
            }
            Act::DeleteFolder(folder) => st.remove_folder(&folder),
        }
    }
    ui.data_mut(|d| {
        d.insert_temp(sort_id, reverse);
        d.insert_temp(closed_id, closed);
        match renaming {
            Some(value) => {
                d.insert_temp(rename_id, value);
            }
            None => d.remove::<(String, String)>(rename_id),
        }
    });
    st.show_config(ui.ctx());
    if let Some(drag) = egui::DragAndDrop::payload::<WorldDrag>(ui.ctx()) {
        menu::drag_ghost(ui, base(&drag.0));
    }
}

/// True once a dragged world has rested long enough to open a folder.
fn resting_on(ui: &Ui, rect: egui::Rect, name: &str) -> bool {
    touch_dnd::target_hover::<WorldDrag>(ui, rect)
        && touch_dnd::dwell(ui.ctx(), egui::Id::unique(("folder_dwell", name)))
}

fn folder_of(file: &str) -> Option<&str> {
    file.split_once('/').map(|(folder, _)| folder)
}

fn base(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

fn tool(ui: &mut Ui, label: &str, icon: Icon) -> bool {
    widgets::Pill::new(label)
        .icon(icon)
        .style(widgets::PillStyle::Outlined)
        .height(28.0)
        .show(ui)
        .clicked()
}

fn folder_row(ui: &mut Ui, label: &str, depth: usize, shut: bool, accepts: bool) -> egui::Response {
    let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let rect = full.shrink2(vec2(10.0, 0.0));
    let p = ui.painter();
    let target = accepts && touch_dnd::target_hover::<WorldDrag>(ui, full);
    if resp.hovered() || target {
        p.rect_filled(rect, 8.0, theme::HOVER);
    }
    if target {
        p.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.5, theme::ACCENT),
            StrokeKind::Inside,
        );
    }
    let x = rect.left() + 8.0 + depth as f32 * 16.0;
    let y = rect.center().y;
    let arrow = if shut {
        Icon::ChevRight
    } else {
        Icon::ChevDown
    };
    arrow.paint(p, pos2(x + 5.0, y), 11.0, theme::MUTED);
    Icon::Folder.paint(p, pos2(x + 24.0, y), 16.0, theme::AMBER);
    p.text(
        pos2(x + 40.0, y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        theme::TEXT_SOFT,
    );
    resp
}

fn file_row(
    ui: &mut Ui,
    st: &EditorState,
    file: &str,
    depth: usize,
    renaming: &mut Option<(String, String)>,
    acts: &mut Vec<Act>,
) {
    let indent = 30.0 + depth as f32 * 16.0;
    if let Some((_, text)) = renaming.as_mut().filter(|(f, _)| f == file) {
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(indent);
            let field = ui.add(egui::TextEdit::singleline(text).desired_width(80.0));
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Save").clicked() || enter {
                acts.push(Act::Rename(file.to_string(), text.clone()));
            }
            cancel = ui.button("Cancel").clicked();
        });
        if cancel {
            *renaming = None;
        }
        return;
    }
    let world = file.ends_with(".world");
    let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let rect = full.shrink2(vec2(10.0, 0.0));
    let x = rect.left() + indent - 10.0;
    // Drag by the icon, so swiping the name still scrolls.
    let handle = ui.interact(
        egui::Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(32.0, 34.0)),
        ui.scope_id().with(("file_drag", file)),
        Sense::click_and_drag(),
    );
    let movable = world && file != "Main.world";
    if movable {
        handle.dnd_set_drag_payload(WorldDrag(file.to_string()));
        touch_dnd::source(ui, rect, WorldDrag(file.to_string()));
    }
    // Dropping on a world moves the dragged one into that world's folder.
    let mut drop_here = false;
    if let Some(drag) = egui::DragAndDrop::payload::<WorldDrag>(ui.ctx()) {
        if world && folder_of(&drag.0) != folder_of(file) {
            drop_here = touch_dnd::target_hover::<WorldDrag>(ui, full);
            if let Some(drag) = touch_dnd::target::<WorldDrag>(ui, full).1 {
                acts.push(Act::Move(drag.0, folder_of(file).map(str::to_string)));
            }
        }
    }
    let current = file == st.current_world;
    let p = ui.painter();
    if current {
        p.rect_filled(rect, 8.0, theme::ACTIVE_BG);
    } else if resp.hovered() {
        p.rect_filled(rect, 8.0, theme::HOVER);
    }
    if drop_here {
        p.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.5, theme::ACCENT),
            StrokeKind::Inside,
        );
    }
    let icon = if world { Icon::Globe } else { Icon::File };
    icon.paint(p, pos2(x + 8.0, rect.center().y), 16.0, theme::ACCENT);
    p.text(
        pos2(x + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        base(file),
        FontId::proportional(14.0),
        theme::TEXT,
    );
    if (world || file == config::FILE) && (resp.clicked() || handle.clicked()) {
        acts.push(Act::Open(file.to_string()));
    }
    let protected = ["Main.world", "main.ae", "main.aino", config::FILE].contains(&file) || current;
    if !world && protected {
        return;
    }
    resp.context_menu(|ui| {
        if world {
            if menu::item(ui, Icon::Globe, "Open", false) {
                acts.push(Act::Open(file.to_string()));
            }
            if menu::item(ui, Icon::Duplicate, "Duplicate", false) {
                acts.push(Act::Copy(file.to_string()));
            }
        }
        if movable {
            if menu::item(ui, Icon::Pencil, "Rename", false) {
                acts.push(Act::StartRename(file.to_string()));
            }
            menu::line(ui);
            if folder_of(file).is_some() && menu::item(ui, Icon::Layers, "Move to Worlds", false) {
                acts.push(Act::Move(file.to_string(), None));
            }
            for folder in &st.folders {
                if folder_of(file) != Some(folder.as_str())
                    && menu::item(ui, Icon::Folder, &format!("Move to {folder}"), false)
                {
                    acts.push(Act::Move(file.to_string(), Some(folder.clone())));
                }
            }
        }
        if !protected {
            menu::line(ui);
            if menu::item(ui, Icon::Trash, "Delete", true) {
                acts.push(Act::Delete(file.to_string()));
            }
        }
    });
}
