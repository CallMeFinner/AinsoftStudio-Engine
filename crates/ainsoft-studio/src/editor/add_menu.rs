//! "Add Object" picker: searchable, grouped tiles.

use ainsoft_core::NodeKind;
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke, StrokeKind, Ui};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState};

const GAP: f32 = 8.0;
const TILE_HEIGHT: f32 = 60.0;
const RAIL_WIDTH: f32 = 112.0;
const WIDTH: f32 = 600.0;

struct Item {
    label: &'static str,
    icon: Icon,
    /// `None` while the object type is not built yet.
    kind: Option<NodeKind>,
}

const fn item(label: &'static str, icon: Icon, kind: Option<NodeKind>) -> Item {
    Item { label, icon, kind }
}

const GROUPS: [(&str, &[Item]); 3] = [
    (
        "Basic",
        &[
            item("Cube", Icon::Cube, Some(NodeKind::Cube)),
            item("Plane", Icon::Plane, Some(NodeKind::Plane)),
            item("Cylinder", Icon::Cylinder, Some(NodeKind::Cylinder)),
            item("Cone", Icon::Cone, Some(NodeKind::Cone)),
        ],
    ),
    (
        "Round",
        &[
            item("Sphere", Icon::Sphere, Some(NodeKind::Sphere)),
            item("Capsule", Icon::Capsule, Some(NodeKind::Capsule)),
            item("Torus", Icon::Torus, Some(NodeKind::Torus)),
        ],
    ),
    (
        "Coming soon",
        &[
            item("Point Light", Icon::Drop, None),
            item("Button", Icon::Layout, None),
            item("Text", Icon::Code, None),
        ],
    ),
];

fn matches(label: &str, search: &str) -> bool {
    label
        .to_ascii_lowercase()
        .contains(&search.trim().to_ascii_lowercase())
}

pub(crate) fn show(ctx: &egui::Context, st: &mut EditorState) {
    if !st.show_add_menu {
        return;
    }
    let screen = ctx.content_rect();
    let width = WIDTH.min(screen.width() - 48.0);
    let height = (screen.height() - 140.0).clamp(140.0, 350.0);
    let id = egui::Id::unique("add_object_category");
    // 0 shows everything, n shows GROUPS[n - 1].
    let mut category: usize = ctx.data(|d| d.get_temp(id)).unwrap_or(0);
    let mut picked = None;
    let mut place = None;
    let prefabs = st.list_prefabs();
    let mut close = false;

    let modal = egui::Modal::new(egui::Id::unique("add_object"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(widgets::panel_frame().inner_margin(16.0))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Add object")
                        .size(18.0)
                        .color(theme::TEXT)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = widgets::close_button(ui);
                });
            });
            widgets::search_field(
                ui,
                &mut st.add_search,
                "Search objects...",
                Icon::Search,
                40.0,
            );
            ui.add_space(4.0);

            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(RAIL_WIDTH);
                    let titles = std::iter::once("All").chain(GROUPS.iter().map(|g| g.0));
                    for (index, title) in titles.enumerate() {
                        let tab = egui::Button::selectable(category == index, title)
                            .min_size(vec2(RAIL_WIDTH, 40.0));
                        if ui.add(tab).clicked() {
                            category = index;
                        }
                    }
                });
                ui.separator();
                // Without this the list inherits the row's sideways layout.
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .min_scrolled_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                            let columns = if ui.available_width() > 360.0 { 3 } else { 2 };
                            let tile_width = ((ui.available_width() - GAP * (columns - 1) as f32)
                                / columns as f32)
                                .floor();
                            let mut found = false;
                            let mut found_prefab = false;
                            // A search looks through every category.
                            let all = category == 0 || !st.add_search.trim().is_empty();

                            for (index, (title, items)) in GROUPS.into_iter().enumerate() {
                                let visible: Vec<&Item> = items
                                    .iter()
                                    .filter(|i| matches(i.label, &st.add_search))
                                    .collect();
                                if visible.is_empty() || !(all || category == index + 1) {
                                    continue;
                                }
                                found = true;
                                ui.label(RichText::new(title).size(13.0).color(theme::MUTED));
                                for row in visible.chunks(columns) {
                                    ui.horizontal(|ui| {
                                        for i in row {
                                            if tile(ui, i, vec2(tile_width, TILE_HEIGHT)) {
                                                picked = i.kind.map(|k| (k, i.label));
                                            }
                                        }
                                    });
                                }
                            }

                            if category == 0 || !st.add_search.trim().is_empty() {
                                for name in &prefabs {
                                    if !matches(name, &st.add_search) {
                                        continue;
                                    }
                                    if !found_prefab {
                                        ui.label(
                                            RichText::new("Prefabs").size(13.0).color(theme::MUTED),
                                        );
                                        found_prefab = true;
                                        found = true;
                                    }
                                    let button = egui::Button::new(name)
                                        .min_size(vec2(ui.available_width(), 40.0));
                                    if ui.add(button).clicked() {
                                        place = Some(name.clone());
                                    }
                                }
                            }

                            if !found {
                                ui.add_space(20.0);
                                ui.label(
                                    RichText::new("No objects match your search")
                                        .color(theme::MUTED),
                                );
                            }
                        });
                });
            });
        });

    ctx.data_mut(|d| d.insert_temp(id, category));
    if let Some((kind, base)) = picked {
        st.add_shape(kind, base);
    }
    if let Some(name) = &place {
        st.place_prefab(name);
    }
    if picked.is_some() || place.is_some() || close || modal.should_close() {
        st.show_add_menu = false;
        st.add_search.clear();
    }
}

/// One object card: icon chip beside the name. Returns true when tapped.
fn tile(ui: &mut Ui, item: &Item, size: egui::Vec2) -> bool {
    let enabled = item.kind.is_some();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (fill, edge) = if enabled && resp.is_pointer_button_down_on() {
        (theme::ACTIVE_BG, theme::ACCENT)
    } else if enabled && resp.hovered() {
        (theme::HOVER, theme::ACCENT_EDGE)
    } else {
        (theme::PANEL_2, theme::LINE)
    };
    let (icon_color, text_color) = if enabled {
        (theme::ACCENT, theme::TEXT)
    } else {
        (theme::MUTED, theme::MUTED)
    };

    let p = ui.painter();
    p.rect_filled(rect, 10.0, fill);
    p.rect_stroke(rect, 10.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let chip =
        egui::Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(40.0, 40.0));
    p.rect_filled(chip, 8.0, theme::FIELD_BG);
    item.icon.paint(p, chip.center(), 24.0, icon_color);
    p.text(
        pos2(chip.right() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        item.label,
        FontId::proportional(14.0),
        text_color,
    );
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_case_and_spaces() {
        assert!(matches("Point Light", "  light "));
        assert!(matches("Cube", ""));
        assert!(!matches("Cube", "sphere"));
    }
}

#[cfg(test)]
mod layout_tests {
    #[test]
    fn menu_stays_on_screen() {
        for size in [egui::vec2(1539.0, 720.0), egui::vec2(800.0, 380.0)] {
            let ctx = egui::Context::default();
            let mut st = super::super::EditorState {
                show_add_menu: true,
                ..Default::default()
            };
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            // Several passes: egui sizes a window from the previous frame.
            for _ in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let mut out = ctx.run_pass(input, |c| super::show(c, &mut st));
                out.textures_delta.clear();
            }
            let menu = ctx
                .memory(|m| m.area_rect(egui::Id::unique("add_object")))
                .expect("menu is open");
            assert!(screen.contains_rect(menu), "{menu:?} leaves {screen:?}");
        }
    }
}
