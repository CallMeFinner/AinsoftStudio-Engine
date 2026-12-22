//! "Add Object" picker: searchable, grouped tiles.

use ainsoft_core::NodeKind;
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke, StrokeKind, Ui};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState};

const COLUMNS: usize = 4;
const GAP: f32 = 8.0;
const TILE_HEIGHT: f32 = 84.0;
const WIDTH: f32 = 392.0;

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
        "Basic shapes",
        &[
            item("Cube", Icon::Cube, Some(NodeKind::Cube)),
            item("Plane", Icon::Plane, Some(NodeKind::Plane)),
            item("Cylinder", Icon::Cylinder, Some(NodeKind::Cylinder)),
            item("Cone", Icon::Cone, Some(NodeKind::Cone)),
        ],
    ),
    (
        "Round shapes",
        &[
            item("Sphere", Icon::Sphere, Some(NodeKind::Sphere)),
            item("Capsule", Icon::Capsule, Some(NodeKind::Capsule)),
            item("Torus", Icon::Torus, Some(NodeKind::Torus)),
        ],
    ),
    (
        "Lights and UI",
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
    let list_height = (screen.height() - 190.0).clamp(120.0, 430.0);
    let mut picked = None;
    let mut close = false;

    egui::Window::new("Add Object")
        .title_bar(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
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
            ui.add_space(4.0);
            widgets::search_field(
                ui,
                &mut st.add_search,
                "Search objects...",
                Icon::Search,
                40.0,
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .max_height(list_height)
                .min_scrolled_height(list_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                    let tile_width = ((ui.available_width() - GAP * (COLUMNS - 1) as f32)
                        / COLUMNS as f32)
                        .floor();
                    let mut found = false;

                    for (title, items) in GROUPS {
                        let visible: Vec<&Item> = items
                            .iter()
                            .filter(|i| matches(i.label, &st.add_search))
                            .collect();
                        if visible.is_empty() {
                            continue;
                        }
                        found = true;
                        ui.add_space(4.0);
                        ui.label(RichText::new(title).size(13.0).color(theme::MUTED));
                        for row in visible.chunks(COLUMNS) {
                            ui.horizontal(|ui| {
                                for i in row {
                                    if tile(ui, i, vec2(tile_width, TILE_HEIGHT)) {
                                        picked = i.kind.map(|k| (k, i.label));
                                    }
                                }
                            });
                        }
                    }

                    if !found {
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No objects match your search").color(theme::MUTED),
                            );
                        });
                        ui.add_space(20.0);
                    }
                });
        });

    if let Some((kind, base)) = picked {
        st.add_shape(kind, base);
    }
    if picked.is_some() || close {
        st.show_add_menu = false;
        st.add_search.clear();
    }
}

/// One object card: icon over name. Returns true when tapped.
fn tile(ui: &mut Ui, item: &Item, size: egui::Vec2) -> bool {
    let enabled = item.kind.is_some();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let down = enabled && resp.is_pointer_button_down_on();
    let hot = enabled && resp.hovered();

    let (fill, edge) = if down {
        (theme::ACTIVE_BG, theme::ACCENT)
    } else if hot {
        (theme::HOVER, theme::ACCENT_EDGE)
    } else if enabled {
        (theme::PANEL_2, theme::LINE)
    } else {
        (Color32::TRANSPARENT, theme::LINE)
    };
    let (icon_color, text_color) = if enabled {
        (theme::ACCENT, theme::TEXT_SOFT)
    } else {
        let dim = theme::MUTED.linear_multiply(0.5);
        (dim, dim)
    };

    let p = ui.painter();
    p.rect_filled(rect, 12.0, fill);
    p.rect_stroke(rect, 12.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    item.icon.paint(
        p,
        pos2(rect.center().x, rect.top() + 32.0),
        30.0,
        icon_color,
    );
    p.text(
        pos2(rect.center().x, rect.bottom() - 18.0),
        Align2::CENTER_CENTER,
        item.label,
        FontId::proportional(13.0),
        text_color,
    );
    if !enabled {
        p.text(
            rect.right_top() + vec2(-7.0, 5.0),
            Align2::RIGHT_TOP,
            "Soon",
            FontId::proportional(10.0),
            theme::MUTED,
        );
    }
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
