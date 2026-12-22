//! Left panel: Explorer (scene hierarchy) and Files tabs.

use ainsoft_core::{Node, NodeId, Scene};
use egui::{pos2, vec2, FontId, Rect, RichText, Sense, Stroke, StrokeKind};

use super::icons::Icon;
use super::{menu, touch_dnd, widgets};
use super::{theme, EditorState, LeftTab};

const MAX_DEPTH: usize = super::hierarchy::MAX_DEPTH;

enum Act {
    Select(NodeId),
    ToggleVisible(NodeId),
    Delete(NodeId),
    Unlock(NodeId),
    PickGroup(NodeId),
    FoldGroup(NodeId),
    Ungroup(NodeId),
    UnlockGroup(NodeId),
    ToggleGroup(NodeId),
    Move(NodeId, Option<NodeId>, bool),
    Place(NodeId, NodeId, bool),
    OpenGroup(NodeId),
    Duplicate(NodeId),
    ToggleLock(NodeId),
    Isolate(NodeId),
    NewFolder(NodeId),
    SavePrefab(NodeId),
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let anim = ui.ctx().animate_value_with_time(
        egui::Id::unique("explorer_anim"),
        if st.show_explorer { 1.0 } else { 0.0 },
        0.25,
    );
    if anim < 0.99 {
        egui::Panel::left("ainsoft_explorer_tab")
            .exact_size(44.0 + anim * 196.0)
            .resizable(false)
            .frame(widgets::gutter_frame())
            .show(ui, |ui| {
                ui.add_space(24.0);
                if anim < 0.5 && widgets::vertical_tab(ui, "Explorer") {
                    st.show_explorer = true;
                }
            });
        return;
    }
    egui::Panel::left("ainsoft_explorer")
        .default_size(240.0)
        .size_range(220.0..=420.0)
        .resizable(true)
        .frame(widgets::gutter_frame())
        .show(ui, |ui| {
            widgets::panel_frame().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    for (tab, label) in [(LeftTab::Explorer, "Explorer"), (LeftTab::Files, "Files")]
                    {
                        if widgets::underline_tab(ui, label, st.left_tab == tab).clicked() {
                            st.left_tab = tab;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::close_button(ui) {
                            st.show_explorer = false;
                        }
                        // + beside X: make a new world file.
                        if ui.button("+").clicked() {
                            st.left_tab = LeftTab::Files;
                            st.add_world();
                        }
                    });
                });
                let y = ui.min_rect().bottom();
                ui.painter()
                    .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, theme::LINE));

                match st.left_tab {
                    LeftTab::Explorer => explorer_tab(ui, st),
                    LeftTab::Files => super::files::show(ui, st),
                }
            });
            // Painted after the panel so its fill cannot cover the
            // handle; x is the panel border itself, so the bar sits
            // on the border line instead of beside it.
            widgets::drag_handle(ui, ui.max_rect().right() + 3.0);
        });
}

fn explorer_tab(ui: &mut egui::Ui, st: &mut EditorState) {
    if let Some(id) = egui::DragAndDrop::payload::<NodeId>(ui.ctx()) {
        let count = st.drag_set(*id).len();
        if let Some(node) = st.scene.node(*id) {
            if count > 1 {
                menu::drag_ghost(ui, &format!("{count} objects"));
            } else {
                menu::drag_ghost(ui, &node.name);
            }
        }
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if widgets::Pill::new("Multi")
            .icon(Icon::Layers)
            .selected(st.multi_mode && !st.group_pick)
            .height(32.0)
            .show(ui)
            .clicked()
        {
            st.set_multi(!st.multi_mode || st.group_pick);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(12.0);
            // + beside fullscreen adds an object.
            if widgets::icon_button(
                ui,
                Icon::Plus,
                vec2(32.0, 32.0),
                widgets::Tone::Plain,
                false,
                st.is_editing(),
            )
            .clicked()
            {
                st.show_add_menu = !st.show_add_menu;
            }
            // Fullscreen icon, no text label.
            if widgets::icon_button(
                ui,
                Icon::Expand,
                vec2(32.0, 32.0),
                widgets::Tone::Plain,
                false,
                true,
            )
            .clicked()
            {
                st.toggle_fullscreen();
            }
        });
    });
    multi_banner(ui, st);
    name_field(ui, st);
    ui.add_space(8.0);
    // Action row: duplicate / eye / lock / delete, for the whole selection.
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let any = !st.targets().is_empty();
        let locked = st.all_targets_locked();
        let button = |ui: &mut egui::Ui, icon, active, enabled| {
            widgets::icon_button(
                ui,
                icon,
                vec2(32.0, 32.0),
                widgets::Tone::Plain,
                active,
                enabled,
            )
            .clicked()
        };
        if button(ui, Icon::Duplicate, false, any) {
            st.duplicate_selected();
        }
        if button(ui, Icon::Eye, false, any) {
            st.toggle_visible_many(&st.targets());
        }
        let lock_icon = if locked { Icon::Lock } else { Icon::Unlock };
        if button(ui, lock_icon, locked, any) {
            st.toggle_lock_targets();
        }
        if button(ui, Icon::Trash, false, st.any_target_unlocked()) {
            st.delete_selected();
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let width = ui.available_width() - 12.0;
        ui.allocate_ui(vec2(width, 34.0), |ui| {
            widgets::search_field(
                ui,
                &mut st.explorer_search,
                "Search nodes...",
                Icon::Search,
                34.0,
            );
        });
    });
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.add_space(6.0);
        if tool(ui, "Add", Icon::Plus) && st.is_editing() {
            st.show_add_menu = true;
        }
        if tool(ui, "Folder", Icon::Folder) {
            st.group_selected();
        }
        if tool(ui, "Show all", Icon::Eye) {
            let hidden: Vec<_> = st
                .scene
                .nodes()
                .iter()
                .filter(|n| !n.visible)
                .map(|n| n.id)
                .collect();
            // Every id is hidden, so the toggle shows them in one undo step.
            st.toggle_visible_many(&hidden);
        }
    });
    ui.add_space(8.0);

    let mut acts = Vec::new();
    let rows = visible_rows(&st.scene, &st.explorer_search, &st.closed_groups);
    let height = ui.available_height().max(40.0);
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
        .max_height(height)
        .show(ui, |ui| {
            touch_dnd::autoscroll(ui);
            tree(ui, st, &rows, &mut acts);
        });

    for act in acts {
        match act {
            Act::Select(id) => st.pick(Some(id)),
            Act::Unlock(id) => st.unlock(id),
            Act::ToggleVisible(id) => st.toggle_visible(id),
            Act::Delete(id) => st.delete_node(id),
            Act::PickGroup(id) => st.pick_group(id),
            Act::FoldGroup(id) => {
                if st.closed_groups.contains(&id) {
                    st.closed_groups.retain(|x| *x != id);
                } else {
                    st.closed_groups.push(id);
                }
            }
            Act::Ungroup(id) => st.ungroup(id),
            Act::UnlockGroup(id) => st.unlock_group(id),
            Act::ToggleGroup(id) => st.toggle_group_visible(id),
            Act::Move(id, parent, environment) => st.move_node(id, parent, environment),
            Act::Place(id, anchor, after) => st.place_node(id, anchor, after),
            Act::OpenGroup(id) => st.closed_groups.retain(|x| *x != id),
            Act::Duplicate(id) => {
                st.set_multi(false);
                st.pick(Some(id));
                st.duplicate_selected();
            }
            Act::ToggleLock(id) => {
                st.set_multi(false);
                st.pick(Some(id));
                st.toggle_lock_targets();
            }
            Act::NewFolder(id) => {
                st.set_multi(false);
                st.pick(Some(id));
                st.group_selected();
            }
            Act::SavePrefab(id) => {
                st.set_multi(false);
                st.pick(Some(id));
                st.save_prefab();
            }
            Act::Isolate(id) => {
                // Hide every other visible object; "Show all" brings them back.
                let others: Vec<_> = st
                    .scene
                    .nodes()
                    .iter()
                    .filter(|n| {
                        n.visible
                            && n.id != id
                            && !matches!(
                                n.kind,
                                ainsoft_core::NodeKind::Ground | ainsoft_core::NodeKind::Group
                            )
                    })
                    .map(|n| n.id)
                    .collect();
                st.toggle_visible_many(&others);
            }
        }
    }
}

/// A small outlined button for the panel toolbars.
fn tool(ui: &mut egui::Ui, label: &str, icon: Icon) -> bool {
    widgets::Pill::new(label)
        .icon(icon)
        .style(widgets::PillStyle::Outlined)
        .height(28.0)
        .show(ui)
        .clicked()
}

/// Slides open while Multi is on: what mode this is, how many are
/// picked, and quick All / Clear.
fn multi_banner(ui: &mut egui::Ui, st: &mut EditorState) {
    let t = ui.ctx().animate_bool_with_time(
        egui::Id::unique("multi_banner"),
        st.multi_mode && !st.group_pick,
        0.18,
    );
    if t <= 0.0 {
        return;
    }
    ui.add_space(8.0 * t);
    ui.scope(|ui| {
        ui.multiply_opacity(t);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(
                RichText::new(format!("{} selected", st.multi_selected.len()))
                    .size(14.0)
                    .color(theme::ACCENT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                if ui.button("Clear").clicked() {
                    st.select_all_of(Vec::new());
                }
                if st.can_group() && ui.button("Group").clicked() {
                    st.group_selected();
                }
                if ui.button("All").clicked() {
                    // The ground is left out so group moves do not drag it.
                    let ids = st
                        .scene
                        .nodes()
                        .iter()
                        .filter(|n| {
                            !matches!(
                                n.kind,
                                ainsoft_core::NodeKind::Ground | ainsoft_core::NodeKind::Group
                            )
                        })
                        .map(|n| n.id)
                        .collect();
                    st.select_all_of(ids);
                }
            });
        });
    });
}

/// Rename box, shown while exactly one whole group is selected.
fn name_field(ui: &mut egui::Ui, st: &mut EditorState) {
    let single = match st.targets()[..] {
        [id] => Some(id),
        _ => None,
    };
    let Some(id) = st.picked_group().or(single).filter(|_| st.is_editing()) else {
        return;
    };
    let Some(mut name) = st.scene.node(id).map(|n| n.name.clone()) else {
        return;
    };
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new("Name  ").color(theme::MUTED).size(13.0));
        let width = ui.available_width() - 12.0;
        let field = egui::TextEdit::singleline(&mut name).desired_width(width);
        if ui.add(field).changed() {
            if let Some(node) = st.scene.node_mut(id) {
                node.name = name.clone();
            }
        }
    });
}

/// World > Environment (SunLight, Ground) and the objects beside it.
fn tree(ui: &mut egui::Ui, st: &mut EditorState, rows: &[(NodeId, usize)], acts: &mut Vec<Act>) {
    let searching = !st.explorer_search.trim().is_empty();
    let world = st.current_world.trim_end_matches(".world").to_string();
    let top = folder_row(ui, &world, Icon::Globe, 0, st.world_closed);
    if let Some(id) = touch_dnd::target::<NodeId>(ui, top.rect).1 {
        acts.push(Act::Move(id, None, false));
    }
    if top.clicked() {
        st.world_closed = !st.world_closed;
    }
    if st.world_closed && !searching {
        return;
    }
    let env = folder_row(ui, "Environment", Icon::Sun, 1, st.environment_closed);
    if let Some(id) = touch_dnd::target::<NodeId>(ui, env.rect).1 {
        acts.push(Act::Move(id, None, true));
    }
    if env.clicked() {
        st.environment_closed = !st.environment_closed;
    }
    let in_environment = |id: &NodeId| {
        st.scene.node(*id).is_some_and(|n| {
            let mut top = n;
            for _ in 0..MAX_DEPTH {
                let Some(up) = top.parent.and_then(|p| st.scene.node(p)) else {
                    break;
                };
                top = up;
            }
            top.environment || n.kind == ainsoft_core::NodeKind::Ground
        })
    };
    let (inside, others): (Vec<_>, Vec<_>) = rows.iter().partition(|(id, _)| in_environment(id));
    if !st.environment_closed || searching {
        sun_row(ui);
        for (id, depth) in inside {
            node_row(ui, st, id, depth + 2, acts);
        }
    }
    for (id, depth) in others {
        node_row(ui, st, id, depth + 1, acts);
    }
}

fn node_row(ui: &mut egui::Ui, st: &EditorState, id: NodeId, depth: usize, acts: &mut Vec<Act>) {
    let Some(node) = st.scene.node(id) else {
        return;
    };
    let is_group = node.kind == ainsoft_core::NodeKind::Group;
    let open = (is_group || st.scene.children_of(Some(id)).next().is_some())
        .then(|| !st.closed_groups.contains(&id));
    let group = is_group.then_some(());
    let state = RowState {
        selected: match group {
            Some(_) => st.group_selected_fully(id),
            None => st.is_selected(id),
        },
        locked: match group {
            Some(_) => st.group_locked(id),
            None => st.is_locked(id),
        },
        multi: st.multi_mode && !st.group_pick,
        open,
        folder: is_group,
    };
    let folders: Vec<_> = st
        .scene
        .nodes()
        .iter()
        .filter(|n| n.kind == ainsoft_core::NodeKind::Group)
        .map(|n| (n.id, n.name.clone()))
        .collect();
    let drag = egui::DragAndDrop::payload::<NodeId>(ui.ctx()).map(|dragged| {
        let free = !st.drag_set(*dragged).contains(&id);
        Drag {
            id: *dragged,
            into: free && st.accepts(*dragged, Some(id)),
            beside: free && st.accepts(*dragged, node.parent),
            lines: st.explorer_search.trim().is_empty(),
        }
    });
    row(ui, node, depth, state, drag, &folders, acts);
    ui.add_space(6.0);
}

/// A fixed folder of the tree. Also a place to drop nodes.
fn folder_row(
    ui: &mut egui::Ui,
    name: &str,
    icon: Icon,
    depth: usize,
    closed: bool,
) -> egui::Response {
    let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let rect = full.shrink2(vec2(10.0, 0.0));
    let p = ui.painter();
    if resp.hovered() || touch_dnd::target_hover::<NodeId>(ui, full) {
        p.rect_filled(rect, 9.0, theme::HOVER);
    }
    if touch_dnd::target_hover::<NodeId>(ui, full) {
        p.rect_stroke(
            rect,
            9.0,
            Stroke::new(1.5, theme::ACCENT),
            StrokeKind::Inside,
        );
    }
    let x = rect.left() + 8.0 + depth as f32 * 16.0;
    let arrow = if closed {
        Icon::ChevRight
    } else {
        Icon::ChevDown
    };
    arrow.paint(p, pos2(x + 6.0, rect.center().y), 12.0, theme::MUTED);
    icon.paint(p, pos2(x + 26.0, rect.center().y), 17.0, theme::TEXT_SOFT);
    p.text(
        pos2(x + 42.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.0),
        theme::TEXT,
    );
    ui.add_space(4.0);
    resp
}

/// The built-in light. It has no settings yet, so it cannot be tapped.
fn sun_row(ui: &mut egui::Ui) {
    let (full, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let x = full.left() + 22.0 + 2.0 * 16.0;
    let p = ui.painter();
    Icon::Sun.paint(p, pos2(x + 9.0, full.center().y), 18.0, theme::AMBER);
    p.text(
        pos2(x + 32.0, full.center().y),
        egui::Align2::LEFT_CENTER,
        "SunLight",
        FontId::proportional(15.0),
        theme::TEXT_SOFT,
    );
    ui.add_space(6.0);
}

/// Hierarchy order with depth, or a flat list of matches while searching.
/// Members of a folded group are left out.
fn visible_rows(scene: &Scene, search: &str, closed: &[NodeId]) -> Vec<(NodeId, usize)> {
    let needle = search.trim().to_lowercase();
    if !needle.is_empty() {
        return scene
            .nodes()
            .iter()
            .filter(|n| n.name.to_lowercase().contains(&needle))
            .map(|n| (n.id, 0))
            .collect();
    }
    fn walk(
        scene: &Scene,
        parent: Option<NodeId>,
        depth: usize,
        closed: &[NodeId],
        out: &mut Vec<(NodeId, usize)>,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        for node in scene.children_of(parent) {
            out.push((node.id, depth));
            if !closed.contains(&node.id) {
                walk(scene, Some(node.id), depth + 1, closed, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(scene, None, 0, closed, &mut out);
    out
}

fn icon_for(kind: ainsoft_core::NodeKind) -> Icon {
    use ainsoft_core::NodeKind;
    match kind {
        NodeKind::Ground => Icon::Grid,
        NodeKind::Cube => Icon::Cube,
        NodeKind::Sphere => Icon::Sphere,
        NodeKind::Cylinder => Icon::Cylinder,
        NodeKind::Plane => Icon::Plane,
        NodeKind::Cone => Icon::Cone,
        NodeKind::Capsule => Icon::Capsule,
        NodeKind::Torus => Icon::Torus,
        NodeKind::Group => Icon::Folder,
    }
}

/// What is being dragged right now.
struct Drag {
    id: NodeId,
    /// Whether the drop can go inside this row, or beside it.
    into: bool,
    beside: bool,
    /// Off while searching: the flat list has no order to drop into.
    lines: bool,
}

/// Where a drop on a row would land.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Before,
    Into,
    After,
}

/// `t` is the finger's height within the row, 0 at the top and 1 at the
/// bottom. `folder` is Some(open) for a folder that can take the drag.
/// Lines are off when `lines` is false (search results have no order).
fn spot_at(t: f32, folder: Option<bool>, lines: bool) -> Option<Spot> {
    match folder {
        Some(_) if !lines => Some(Spot::Into),
        Some(_) if t < 0.25 => Some(Spot::Before),
        // Below an open folder is its first member, so that stays "into".
        Some(open) if t > 0.75 && !open => Some(Spot::After),
        Some(_) => Some(Spot::Into),
        None if !lines => None,
        None if t < 0.5 => Some(Spot::Before),
        None => Some(Spot::After),
    }
}

struct RowState {
    selected: bool,
    locked: bool,
    multi: bool,
    /// Set for rows with children: whether they are shown.
    open: Option<bool>,
    folder: bool,
}

fn row(
    ui: &mut egui::Ui,
    node: &Node,
    depth: usize,
    state: RowState,
    drag: Option<Drag>,
    folders: &[(NodeId, String)],
    acts: &mut Vec<Act>,
) {
    let RowState {
        selected,
        locked,
        multi,
        open,
        folder,
    } = state;
    let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let rect = full.shrink2(vec2(10.0, 0.0));
    let eye_rect =
        Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(28.0, 28.0));
    // Second slot: the lock badge, or else the trash of a single selection.
    let slot_rect =
        Rect::from_center_size(pos2(rect.right() - 54.0, rect.center().y), vec2(28.0, 28.0));
    let eye = ui.interact(
        eye_rect,
        ui.scope_id().with(("eye", node.id.0)),
        Sense::click(),
    );
    let has_slot = locked || folder || (selected && !multi);
    // The selected row shows a grip that drags at once, without a hold.
    let grip_rect = (selected && node.kind != ainsoft_core::NodeKind::Ground).then(|| {
        Rect::from_center_size(pos2(rect.right() - 84.0, rect.center().y), vec2(28.0, 32.0))
    });
    let slot = has_slot.then(|| {
        ui.interact(
            slot_rect,
            ui.scope_id().with(("slot", node.id.0)),
            Sense::click(),
        )
    });
    // A group folds from its arrow.
    let fold_x = rect.left() + 12.0 + depth as f32 * 16.0 - 8.0;
    let fold_rect = Rect::from_center_size(
        pos2(fold_x + if multi { 16.0 } else { 0.0 }, rect.center().y),
        vec2(22.0, 32.0),
    );
    let fold = open.map(|_| {
        ui.interact(
            fold_rect,
            ui.scope_id().with(("fold", node.id.0)),
            Sense::click(),
        )
    });
    // Checkboxes slide in with Multi; lock badges pop in.
    // Drag by the icon, so swiping the rest of the row still scrolls.
    let icon_x = rect.left()
        + 21.0
        + depth as f32 * 16.0
        + if multi { 10.0 } else { 0.0 }
        + if open.is_some() { 8.0 } else { 0.0 };
    let handle = ui.interact(
        Rect::from_center_size(pos2(icon_x, rect.center().y), vec2(28.0, 36.0)),
        ui.scope_id().with(("drag", node.id.0)),
        Sense::click_and_drag(),
    );
    if node.kind != ainsoft_core::NodeKind::Ground {
        handle.dnd_set_drag_payload(node.id);
        // The eye and trash at the right end stay plain buttons.
        let body = Rect::from_min_max(rect.min, pos2(slot_rect.left(), rect.max.y));
        touch_dnd::source(ui, body, node.id);
    }
    if let Some(grip) = grip_rect {
        ui.interact(
            grip,
            ui.scope_id().with(("grip", node.id.0)),
            Sense::click_and_drag(),
        )
        .dnd_set_drag_payload(node.id);
    }
    // The gap under a row belongs to it too, so lines do not flicker.
    let zone = full.expand2(vec2(0.0, 3.0));
    let mut spot = None;
    if let Some(drag) = &drag {
        if touch_dnd::target_hover::<NodeId>(ui, zone) {
            let t =
                touch_dnd::last_pos(ui.ctx()).map_or(0.5, |p| (p.y - full.top()) / full.height());
            let into = drag.into.then(|| open == Some(true));
            spot = spot_at(t, into, drag.lines).filter(|s| *s == Spot::Into || drag.beside);
            if spot == Some(Spot::Into)
                && open == Some(false)
                && touch_dnd::dwell(ui.ctx(), egui::Id::unique(("group_dwell", node.id.0)))
            {
                acts.push(Act::OpenGroup(node.id));
            }
            if let (Some(spot), Some(_)) = (spot, touch_dnd::target::<NodeId>(ui, zone).1) {
                acts.push(match spot {
                    Spot::Into => Act::Move(drag.id, Some(node.id), node.environment),
                    Spot::Before => Act::Place(drag.id, node.id, false),
                    Spot::After => Act::Place(drag.id, node.id, true),
                });
            }
        }
    }
    let ctx = ui.ctx();
    let check = ctx.animate_bool_with_time(egui::Id::unique("row_checks"), multi, 0.18);
    let tick =
        ctx.animate_bool_with_time(egui::Id::unique(("row_tick", node.id.0)), selected, 0.12);
    let pop = ctx.animate_bool_with_time(egui::Id::unique(("row_lock", node.id.0)), locked, 0.2);

    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 9.0, theme::ACTIVE_BG);
        p.rect_stroke(
            rect,
            9.0,
            Stroke::new(1.0, theme::ACCENT_EDGE),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        p.rect_filled(rect, 9.0, theme::HOVER);
    }
    let text_color = if node.visible {
        theme::TEXT
    } else {
        theme::MUTED
    };
    let mut x0 = rect.left() + 12.0 + depth as f32 * 16.0;
    if check > 0.0 {
        let center = pos2(rect.left() + 14.0, rect.center().y);
        let square = Rect::from_center_size(center, vec2(15.0, 15.0) * check);
        p.rect_stroke(
            square,
            4.0,
            Stroke::new(1.4, theme::MUTED),
            StrokeKind::Inside,
        );
        if tick > 0.0 {
            p.rect_filled(square, 4.0, theme::ACCENT.gamma_multiply(tick));
            Icon::Check.paint(p, center, 11.0 * tick, egui::Color32::WHITE);
        }
        x0 += 10.0 * check;
    }
    if let Some(open) = open {
        let arrow = if open {
            Icon::ChevDown
        } else {
            Icon::ChevRight
        };
        arrow.paint(p, fold_rect.center(), 12.0, theme::MUTED);
        x0 += 8.0;
    }
    icon_for(node.kind).paint(p, pos2(x0 + 9.0, rect.center().y), 18.0, theme::TEXT_SOFT);
    let name_left = x0 + 32.0;
    let name_right = if let Some(grip) = grip_rect {
        grip.left()
    } else if has_slot {
        slot_rect.left()
    } else {
        eye_rect.left()
    } - 4.0;
    let mut job = egui::text::LayoutJob::simple_singleline(
        node.name.clone(),
        FontId::proportional(15.0),
        text_color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((name_right - name_left).max(0.0));
    let galley = p.layout_job(job);
    let top = rect.center().y - galley.size().y / 2.0;
    p.galley(pos2(name_left, top), galley, text_color);
    if let Some(grip) = grip_rect {
        for dx in [-3.0, 3.0] {
            for dy in [-5.0, 0.0, 5.0] {
                p.circle_filled(grip.center() + vec2(dx, dy), 1.6, theme::TEXT_SOFT);
            }
        }
    }
    let eye_color = if node.visible {
        theme::TEXT_SOFT
    } else {
        theme::MUTED.linear_multiply(0.6)
    };
    Icon::Eye.paint(p, eye_rect.center(), 18.0, eye_color);
    if !node.visible {
        p.line_segment(
            [
                eye_rect.center() + vec2(-8.0, 8.0),
                eye_rect.center() + vec2(8.0, -8.0),
            ],
            Stroke::new(1.6, eye_color),
        );
    }
    if locked {
        let size = 18.0 * (1.0 + 0.4 * (pop * std::f32::consts::PI).sin());
        Icon::Lock.paint(p, slot_rect.center(), size, theme::AMBER);
    } else if folder {
        Icon::Ungroup.paint(p, slot_rect.center(), 18.0, theme::TEXT_SOFT);
    } else if has_slot {
        Icon::Trash.paint(p, slot_rect.center(), 18.0, theme::TEXT_SOFT);
    }

    let group = folder;
    let id = node.id;
    resp.context_menu(|ui| {
        if group {
            if menu::item(ui, Icon::Eye, "Show / Hide", false) {
                acts.push(Act::ToggleGroup(id));
            }
            if menu::item(ui, Icon::Ungroup, "Ungroup", false) {
                acts.push(Act::Ungroup(id));
            }
            for (group_id, name) in folders {
                if *group_id != id
                    && node.parent != Some(*group_id)
                    && menu::item(ui, Icon::Folder, &format!("Move to {name}"), false)
                {
                    acts.push(Act::Move(id, Some(*group_id), node.environment));
                }
            }
            if node.parent.is_some() && menu::item(ui, Icon::Layers, "Move out", false) {
                acts.push(Act::Move(id, None, node.environment));
            }
            return;
        }
        if menu::item(ui, Icon::Duplicate, "Duplicate", false) {
            acts.push(Act::Duplicate(id));
        }
        if menu::item(ui, Icon::Eye, "Show / Hide", false) {
            acts.push(Act::ToggleVisible(id));
        }
        if menu::item(ui, Icon::Search, "Isolate", false) {
            acts.push(Act::Isolate(id));
        }
        let (icon, label) = if locked {
            (Icon::Unlock, "Unlock")
        } else {
            (Icon::Lock, "Lock")
        };
        if menu::item(ui, icon, label, false) {
            acts.push(Act::ToggleLock(id));
        }
        if node.kind != ainsoft_core::NodeKind::Ground {
            menu::line(ui);
            if menu::item(ui, Icon::Folder, "New folder with this", false) {
                acts.push(Act::NewFolder(id));
            }
            for (group_id, name) in folders {
                if node.parent != Some(*group_id)
                    && menu::item(ui, Icon::Folder, &format!("Move to {name}"), false)
                {
                    acts.push(Act::Move(id, Some(*group_id), false));
                }
            }
            if menu::item(ui, Icon::Cube, "Save as prefab", false) {
                acts.push(Act::SavePrefab(id));
            }
            if node.parent.is_some() && menu::item(ui, Icon::Layers, "Move out of parent", false) {
                acts.push(Act::Move(id, None, false));
            }
        }
        menu::line(ui);
        if menu::item(ui, Icon::Trash, "Delete", true) {
            acts.push(Act::Delete(id));
        }
    });
    match spot {
        Some(Spot::Into) => {
            ui.painter().rect_stroke(
                rect,
                9.0,
                Stroke::new(1.5, theme::ACCENT),
                StrokeKind::Inside,
            );
        }
        Some(line) => {
            let y = if line == Spot::Before {
                full.top() - 3.0
            } else {
                full.bottom() + 3.0
            };
            let x = rect.left() + 12.0 + depth as f32 * 16.0;
            let p = ui.painter();
            p.circle_filled(pos2(x, y), 3.5, theme::ACCENT);
            p.hline(x..=rect.right(), y, Stroke::new(2.0, theme::ACCENT));
        }
        None => {}
    }
    if slot.is_some_and(|r| r.clicked()) {
        acts.push(match (locked, group) {
            (true, true) => Act::UnlockGroup(id),
            (true, false) => Act::Unlock(id),
            (false, true) => Act::Ungroup(id),
            (false, false) => Act::Delete(id),
        });
    } else if eye.clicked() {
        acts.push(if group {
            Act::ToggleGroup(id)
        } else {
            Act::ToggleVisible(id)
        });
    } else if fold.is_some_and(|r| r.clicked()) {
        acts.push(Act::FoldGroup(id));
    } else if resp.clicked() || handle.clicked() {
        acts.push(if group {
            Act::PickGroup(id)
        } else {
            Act::Select(id)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    /// One frame of the tree; returns where each name was painted.
    fn frame(
        ctx: &egui::Context,
        st: &mut EditorState,
        time: f64,
        events: Vec<Event>,
    ) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 900.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| explorer_tab(ui, st));
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Holds the row named `from`, moves to `dy` off the row named `to`.
    fn drag(st: &mut EditorState, from: &str, to: &str, dy: f32) {
        let ctx = egui::Context::default();
        frame(&ctx, st, 0.0, vec![]);
        let texts = frame(&ctx, st, 0.1, vec![]);
        let at = |name: &str| texts.iter().rfind(|(t, _)| t == name).expect(name).1;
        let start = at(from);
        let end = at(to) + vec2(0.0, dy);
        frame(
            &ctx,
            st,
            0.2,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        frame(&ctx, st, 0.7, vec![]);
        frame(&ctx, st, 0.8, vec![Event::PointerMoved(end)]);
        frame(&ctx, st, 0.9, vec![button(end, false), Event::PointerGone]);
    }

    fn names(st: &EditorState) -> Vec<&str> {
        st.scene
            .nodes()
            .iter()
            .filter(|n| n.kind != ainsoft_core::NodeKind::Group)
            .map(|n| n.name.as_str())
            .collect()
    }

    #[test]
    fn a_drop_near_a_row_edge_reorders() {
        let mut st = EditorState::default();
        drag(&mut st, "Cylinder", "Cube", -16.0);
        assert_eq!(names(&st), ["Ground", "Cylinder", "Cube", "Sphere"]);
        drag(&mut st, "Cylinder", "Sphere", 16.0);
        assert_eq!(names(&st), ["Ground", "Cube", "Sphere", "Cylinder"]);
    }

    #[test]
    fn a_drop_on_the_middle_of_a_folder_moves_into_it() {
        let mut st = EditorState::default();
        let cube = st.scene.nodes()[1].id;
        st.pick(Some(cube));
        st.group_selected();
        st.set_multi(false);
        st.pick(None);
        drag(&mut st, "Sphere", "Group", 0.0);
        let group = st.scene.node(cube).and_then(|n| n.parent);
        let sphere = st.scene.nodes().iter().find(|n| n.name == "Sphere");
        assert_eq!(sphere.and_then(|n| n.parent), group);
        assert!(group.is_some());
    }

    #[test]
    fn folder_edges_and_middle_are_different_drops() {
        assert_eq!(spot_at(0.1, Some(false), true), Some(Spot::Before));
        assert_eq!(spot_at(0.5, Some(false), true), Some(Spot::Into));
        assert_eq!(spot_at(0.9, Some(false), true), Some(Spot::After));
        assert_eq!(spot_at(0.9, Some(true), true), Some(Spot::Into));
        assert_eq!(spot_at(0.5, None, false), None);
    }
}
