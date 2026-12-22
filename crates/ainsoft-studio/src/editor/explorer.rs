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
                                ("Content/Scripts", &[".aino"], "S"),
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
        // Multi-select is not built yet.
        ui.add_enabled(false, egui::Button::new("Multi"));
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
    if st.show_add_menu {
        egui::Window::new("Add Object")
            .collapsible(false)
            .resizable(false)
            .fixed_size(vec2(360.0, 420.0))
            .anchor(egui::Align2::LEFT_TOP, vec2(320.0, 130.0))
            .show(ui.ctx(), |ui| {
                widgets::search_field(
                    ui,
                    &mut st.add_search,
                    "Search objects...",
                    Icon::Search,
                    36.0,
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("PRIMITIVES")
                        .size(12.0)
                        .color(theme::MUTED)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (label, kind, base, icon) in [
                        ("Cube", ainsoft_core::NodeKind::Cube, "Cube", Icon::Cube),
                        (
                            "Sphere",
                            ainsoft_core::NodeKind::Sphere,
                            "Sphere",
                            Icon::Sphere,
                        ),
                        (
                            "Cylinder",
                            ainsoft_core::NodeKind::Cylinder,
                            "Cylinder",
                            Icon::Cylinder,
                        ),
                        ("Plane", ainsoft_core::NodeKind::Plane, "Plane", Icon::Plane),
                        ("Cone", ainsoft_core::NodeKind::Cone, "Cone", Icon::Cone),
                        (
                            "Capsule",
                            ainsoft_core::NodeKind::Capsule,
                            "Capsule",
                            Icon::Sphere,
                        ),
                        (
                            "Torus",
                            ainsoft_core::NodeKind::Torus,
                            "Torus",
                            Icon::Rotate,
                        ),
                    ] {
                        if !label
                            .to_ascii_lowercase()
                            .contains(&st.add_search.to_ascii_lowercase())
                        {
                            continue;
                        }
                        ui.vertical(|ui| {
                            if widgets::icon_button(
                                ui,
                                icon,
                                vec2(64.0, 64.0),
                                widgets::Tone::Plain,
                                false,
                                true,
                            )
                            .clicked()
                            {
                                st.add_shape(kind, base);
                                st.show_add_menu = false;
                            }
                            ui.label(RichText::new(label).size(13.0));
                        });
                    }
                });
                ui.add_space(12.0);
                ui.label(
                    RichText::new("LIGHTS / UI")
                        .size(12.0)
                        .color(theme::MUTED)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_enabled(false, egui::Button::new("Point Light"));
                    ui.add_enabled(false, egui::Button::new("Button"));
                    ui.add_enabled(false, egui::Button::new("Text"));
                });
                ui.label(RichText::new("Coming soon").size(12.0).color(theme::MUTED));
                ui.add_space(10.0);
                if ui.button("Close").clicked() {
                    st.show_add_menu = false;
                }
            });
    }
    ui.add_space(8.0);
    // Action row like the reference: duplicate / eye / delete.
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if widgets::icon_button(
            ui,
            Icon::Duplicate,
            vec2(32.0, 32.0),
            widgets::Tone::Plain,
            false,
            st.selected.is_some(),
        )
        .clicked()
        {
            st.duplicate_selected();
        }
        if widgets::icon_button(
            ui,
            Icon::Eye,
            vec2(32.0, 32.0),
            widgets::Tone::Plain,
            false,
            st.selected.is_some(),
        )
        .clicked()
        {
            if let Some(id) = st.selected {
                st.toggle_visible(id);
            }
        }
        // Node locking is not built yet.
        widgets::icon_button(
            ui,
            Icon::Lock,
            vec2(32.0, 32.0),
            widgets::Tone::Plain,
            false,
            false,
        );
        if widgets::icon_button(
            ui,
            Icon::Trash,
            vec2(32.0, 32.0),
            widgets::Tone::Plain,
            false,
            st.selected.is_some(),
        )
        .clicked()
        {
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
                    row(ui, node, depth + 1, st.selected == Some(id), &mut acts);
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
            st.add_cube();
        }
    });

    for act in acts {
        match act {
            Act::Select(id) => st.selected = Some(id),
            Act::ToggleVisible(id) => st.toggle_visible(id),
            Act::Delete(id) => st.delete_node(id),
        }
    }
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

fn icon_for(name: &str) -> Icon {
    let n = name.to_lowercase();
    if n.contains("sphere") {
        Icon::Sphere
    } else if n.contains("cylinder") {
        Icon::Cylinder
    } else if n.contains("ground") || n.contains("plane") {
        Icon::Grid
    } else {
        Icon::Cube
    }
}

fn row(ui: &mut egui::Ui, node: &Node, depth: usize, selected: bool, acts: &mut Vec<Act>) {
    let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let rect = full.shrink2(vec2(10.0, 0.0));
    let eye_rect =
        Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(28.0, 28.0));
    let del_rect =
        Rect::from_center_size(pos2(rect.right() - 54.0, rect.center().y), vec2(28.0, 28.0));
    let eye = ui.interact(
        eye_rect,
        ui.scope_id().with(("eye", node.id.0)),
        Sense::click(),
    );
    let del = selected.then(|| {
        ui.interact(
            del_rect,
            ui.scope_id().with(("del", node.id.0)),
            Sense::click(),
        )
    });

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
    let x0 = rect.left() + 12.0 + depth as f32 * 16.0;
    icon_for(&node.name).paint(p, pos2(x0 + 9.0, rect.center().y), 18.0, theme::TEXT_SOFT);
    let name_left = x0 + 32.0;
    let name_right = if selected {
        del_rect.left()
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
    if del.is_some() {
        Icon::Trash.paint(p, del_rect.center(), 18.0, theme::TEXT_SOFT);
    }

    if del.is_some_and(|d| d.clicked()) {
        acts.push(Act::Delete(node.id));
    } else if eye.clicked() {
        acts.push(Act::ToggleVisible(node.id));
    } else if resp.clicked() {
        acts.push(Act::Select(node.id));
    }
}
