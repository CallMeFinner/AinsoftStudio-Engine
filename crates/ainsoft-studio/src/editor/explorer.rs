//! Left panel: Explorer (scene hierarchy) and Files tabs.

use ainsoft_core::{Node, NodeId, Scene};
use egui::{pos2, vec2, FontId, Rect, RichText, Sense, Stroke, StrokeKind};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState, LeftTab};

const MAX_DEPTH: usize = 32;

enum Act {
    Select(NodeId),
    ToggleVisible(NodeId),
    Delete(NodeId),
    Unlock(NodeId),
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
                    LeftTab::Files => {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            // Content browser like Unity/Unreal: search,
                            // collapsible folders by kind, create row.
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
                            let mut remove: Option<String> = None;
                            // Ainsoft project layout, Unreal-style split:
                            // Content/ holds game files, Config/ settings,
                            // Plugins/ add-ons, Saved/ cache (safe to delete).
                            let groups: [(&str, &[&str], &str); 7] = [
                                ("Content/Worlds", &[".world"], "W"),
                                ("Content/Scripts", &[".ae", ".aino"], "S"),
                                ("Content/Materials", &[".material"], "M"),
                                ("Content/Assets", &[".png", ".glb", ".wav"], "A"),
                                ("Config", &[".ini"], "C"),
                                ("Plugins", &[".plugin"], "P"),
                                ("Saved", &[".log", ".cache"], "~"),
                            ];
                            for (gi, (title, exts, badge)) in groups.iter().enumerate() {
                                let mut files: Vec<String> = st
                                    .project_files
                                    .iter()
                                    .filter(|f| exts.iter().any(|e| f.ends_with(e)))
                                    .filter(|f| {
                                        f.to_ascii_lowercase()
                                            .contains(&st.files_search.to_ascii_lowercase())
                                    })
                                    .cloned()
                                    .collect();
                                files.sort();
                                let collapsed = st.files_collapsed & (1 << gi) != 0;
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    let arrow = if collapsed { ">" } else { "v" };
                                    if ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{arrow}  {title}  ({})",
                                                    files.len()
                                                ))
                                                .color(theme::TEXT_SOFT)
                                                .size(14.0),
                                            )
                                            .sense(Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        st.files_collapsed ^= 1 << gi;
                                    }
                                });
                                if collapsed {
                                    continue;
                                }
                                ui.add_space(6.0);
                                if files.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(36.0);
                                        ui.label(
                                            RichText::new("Empty").color(theme::MUTED).size(13.0),
                                        );
                                    });
                                    ui.add_space(6.0);
                                }
                                for file in files {
                                    ui.horizontal(|ui| {
                                        ui.add_space(36.0);
                                        ui.label(
                                            RichText::new(*badge).color(theme::ACCENT).size(13.0),
                                        );
                                        ui.label(RichText::new(&file).color(theme::TEXT));
                                        let protected = file == "Main.world"
                                            || file == "main.ae"
                                            || file == "main.aino"
                                            || file == st.current_world;
                                        if !protected
                                            && ui
                                                .with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.add_space(12.0);
                                                        ui.button("x").clicked()
                                                    },
                                                )
                                                .inner
                                        {
                                            remove = Some(file.clone());
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                            }
                            if let Some(file) = remove {
                                st.remove_file(&file);
                            }
                        });
                    }
                }
            });
            // Painted after the panel so its fill cannot cover the
            // handle; x is the panel border itself, so the bar sits
            // on the border line instead of beside it.
            widgets::drag_handle(ui, ui.max_rect().right() + 3.0);
        });
}

fn explorer_tab(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if widgets::Pill::new("Multi")
            .icon(Icon::Layers)
            .selected(st.multi_mode)
            .height(32.0)
            .show(ui)
            .clicked()
        {
            st.set_multi(!st.multi_mode);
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

    let mut acts = Vec::new();
    let rows = visible_rows(&st.scene, &st.explorer_search);
    let height = (ui.available_height() - 48.0).max(40.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, |ui| {
            // Environment tree like the reference.
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new("v  Environment").color(theme::TEXT));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(44.0);
                ui.label(RichText::new("SunLight").color(theme::TEXT_SOFT));
            });
            ui.add_space(6.0);
            for (id, depth) in rows {
                if let Some(node) = st.scene.node(id) {
                    let state = RowState {
                        selected: st.is_selected(id),
                        locked: st.is_locked(id),
                        multi: st.multi_mode,
                    };
                    row(ui, node, depth + 1, state, &mut acts);
                    ui.add_space(6.0);
                }
            }
        });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
        let p = ui.painter();
        let edge = if resp.hovered() {
            theme::ACCENT
        } else {
            theme::LINE_2
        };
        p.circle_stroke(r.center(), 14.0, Stroke::new(1.0, edge));
        Icon::Plus.paint(p, r.center(), 14.0, theme::MUTED);
        if resp.clicked() {
            st.show_add_menu = true;
        }
    });

    for act in acts {
        match act {
            Act::Select(id) => st.pick(Some(id)),
            Act::Unlock(id) => st.unlock(id),
            Act::ToggleVisible(id) => st.toggle_visible(id),
            Act::Delete(id) => st.delete_node(id),
        }
    }
}

/// Slides open while Multi is on: what mode this is, how many are
/// picked, and quick All / Clear.
fn multi_banner(ui: &mut egui::Ui, st: &mut EditorState) {
    let t = ui
        .ctx()
        .animate_bool_with_time(egui::Id::unique("multi_banner"), st.multi_mode, 0.18);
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
                if ui.button("All").clicked() {
                    // The ground is left out so group moves do not drag it.
                    let ids = st
                        .scene
                        .nodes()
                        .iter()
                        .filter(|n| n.kind != ainsoft_core::NodeKind::Ground)
                        .map(|n| n.id)
                        .collect();
                    st.select_all_of(ids);
                }
            });
        });
    });
}

/// Hierarchy order with depth, or a flat list of matches while searching.
fn visible_rows(scene: &Scene, search: &str) -> Vec<(NodeId, usize)> {
    let needle = search.trim().to_lowercase();
    if !needle.is_empty() {
        return scene
            .nodes()
            .iter()
            .filter(|n| n.name.to_lowercase().contains(&needle))
            .map(|n| (n.id, 0))
            .collect();
    }
    fn walk(scene: &Scene, parent: Option<NodeId>, depth: usize, out: &mut Vec<(NodeId, usize)>) {
        if depth > MAX_DEPTH {
            return;
        }
        for node in scene.children_of(parent) {
            out.push((node.id, depth));
            walk(scene, Some(node.id), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(scene, None, 0, &mut out);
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
    }
}

struct RowState {
    selected: bool,
    locked: bool,
    multi: bool,
}

fn row(ui: &mut egui::Ui, node: &Node, depth: usize, state: RowState, acts: &mut Vec<Act>) {
    let RowState {
        selected,
        locked,
        multi,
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
    let has_slot = locked || (selected && !multi);
    let slot = has_slot.then(|| {
        ui.interact(
            slot_rect,
            ui.scope_id().with(("slot", node.id.0)),
            Sense::click(),
        )
    });
    // Checkboxes slide in with Multi; lock badges pop in.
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
    icon_for(node.kind).paint(p, pos2(x0 + 9.0, rect.center().y), 18.0, theme::TEXT_SOFT);
    let name_left = x0 + 32.0;
    let name_right = if has_slot {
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
    } else if has_slot {
        Icon::Trash.paint(p, slot_rect.center(), 18.0, theme::TEXT_SOFT);
    }

    if slot.is_some_and(|r| r.clicked()) {
        acts.push(if locked {
            Act::Unlock(node.id)
        } else {
            Act::Delete(node.id)
        });
    } else if eye.clicked() {
        acts.push(Act::ToggleVisible(node.id));
    } else if resp.clicked() {
        acts.push(Act::Select(node.id));
    }
}
