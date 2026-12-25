//! Lobby shown first when the app opens: darker-navy glossy home
//! screen with one amber accent. Every button here works: create,
//! open, search, filter tabs, sidebar, and settings.

use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke};

use super::{theme, worlds::MAIN_WORLD, EditorState};

const BG: Color32 = Color32::from_rgb(0x04, 0x08, 0x13);
const PANEL: Color32 = Color32::from_rgb(0x07, 0x0e, 0x1c);
const CARD: Color32 = Color32::from_rgb(0x08, 0x11, 0x20);
const LINE: Color32 = Color32::from_rgb(0x1a, 0x29, 0x47);
const AMBER: Color32 = Color32::from_rgb(0xb4, 0x63, 0x09);
const AMBER_EDGE: Color32 = Color32::from_rgb(0xd9, 0x77, 0x06);
const AMBER_TEXT: Color32 = Color32::from_rgb(0xf5, 0xb0, 0x41);

fn glossy(ui: &egui::Ui, rect: Rect, fill: Color32, edge: Color32, radius: f32) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(radius as u8), fill);
    // Top sheen: one lighter band, no glow. Appearance settings can turn it off.
    let gloss = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::unique("lobby_gloss")))
        .unwrap_or(true);
    let sheen = Rect::from_min_max(
        rect.min,
        pos2(rect.right(), rect.top() + rect.height() * 0.45),
    );
    if gloss {
        p.rect_filled(
            sheen,
            CornerRadius {
                nw: radius as u8,
                ne: radius as u8,
                sw: 0,
                se: 0,
            },
            Color32::from_white_alpha(14),
        );
    }
    p.rect_stroke(
        rect,
        CornerRadius::same(radius as u8),
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
}

/// Press animation: shrink 4% while held, spring back on release.
fn press_rect(ui: &egui::Ui, rect: Rect, resp: &egui::Response) -> Rect {
    let t = ui.ctx().animate_value_with_time(
        resp.id.with("press"),
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        0.08,
    );
    rect.shrink2(vec2(rect.width() * 0.02 * t, rect.height() * 0.04 * t))
}

fn button(ui: &mut egui::Ui, size: egui::Vec2, label: &str, accent: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let rect = press_rect(ui, rect, &resp);
    let fill = if accent {
        if resp.hovered() {
            AMBER_EDGE
        } else {
            AMBER
        }
    } else if resp.hovered() {
        theme::HOVER
    } else {
        PANEL
    };
    glossy(ui, rect, fill, if accent { AMBER_EDGE } else { LINE }, 10.0);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(17.0),
        theme::TEXT,
    );
    resp.clicked()
}

fn logo(ui: &mut egui::Ui, size: f32) {
    let texture = ui
        .ctx()
        .data_mut(|d| d.get_temp::<egui::TextureHandle>(egui::Id::unique("ainsoft_logo")));
    let texture = match texture {
        Some(t) => t,
        None => {
            let raw = super::top_bar::decode_b64(include_str!("logo_rgba.b64"));
            let image = egui::ColorImage::from_rgba_unmultiplied([96, 96], &raw);
            let t = ui
                .ctx()
                .load_texture("ainsoft_logo", image, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::unique("ainsoft_logo"), t.clone()));
            t
        }
    };
    ui.image((texture.id(), vec2(size, size)));
}

fn preview(ui: &egui::Ui, rect: Rect, seed: usize) {
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(10),
        Color32::from_rgb(0x2a, 0x2d, 0x33),
    );
    // Checker floor in perspective-ish rows.
    let floor_top = rect.top() + rect.height() * 0.42;
    for row in 0..6 {
        let y0 = floor_top + (rect.bottom() - floor_top) * (row as f32 / 6.0).powf(1.4);
        let y1 = floor_top + (rect.bottom() - floor_top) * ((row + 1) as f32 / 6.0).powf(1.4);
        for col in 0..12 {
            let x0 = rect.left() + rect.width() * col as f32 / 12.0;
            let x1 = rect.left() + rect.width() * (col + 1) as f32 / 12.0;
            let shade = if (row + col) % 2 == 0 { 0x9a } else { 0x55 };
            p.rect_filled(
                Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)),
                CornerRadius::ZERO,
                Color32::from_gray(shade),
            );
        }
    }
    // Orange cube + blue sphere, like the starter scene.
    let cube = Rect::from_center_size(
        pos2(rect.center().x - 34.0, floor_top + 34.0),
        vec2(62.0, 62.0),
    );
    p.rect_filled(
        cube,
        CornerRadius::same(3),
        Color32::from_rgb(0xf0, 0x7d, 0x1a),
    );
    p.rect_filled(
        Rect::from_min_max(pos2(cube.right() - 14.0, cube.top()), cube.max),
        CornerRadius::ZERO,
        Color32::from_rgb(0xc2, 0x5f, 0x10),
    );
    let sphere_c = pos2(rect.center().x + 52.0, floor_top + 40.0);
    p.circle_filled(sphere_c, 27.0, Color32::from_rgb(0x1d, 0x4e, 0xd8));
    p.circle_filled(
        pos2(sphere_c.x - 9.0, sphere_c.y - 10.0),
        8.0,
        Color32::from_rgb(0x60, 0xa5, 0xfa),
    );
    if seed > 0 {
        // Extra blocks so other worlds do not look identical.
        for i in 0..seed.min(4) {
            let x = rect.left() + 26.0 + i as f32 * 34.0;
            p.rect_filled(
                Rect::from_min_size(
                    pos2(x, floor_top - 12.0 - (i % 2) as f32 * 18.0),
                    vec2(28.0, 28.0),
                ),
                CornerRadius::same(2),
                Color32::from_rgb(0x8a, 0x6d, 0x3b),
            );
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let gloss = st.appearance_gloss;
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::unique("lobby_gloss"), gloss));

    // Top bar
    egui::Panel::top("lobby_top")
        .exact_size(66.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(16, 8)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                logo(ui, 46.0);
                ui.label(RichText::new("Ainsoft Studio").size(23.0).strong());
                ui.add_space(36.0);
                for (i, label) in ["Home", "Worlds", "Templates"].iter().enumerate() {
                    let active = !st.lobby_settings && st.lobby_filter == i as u8;
                    let text = RichText::new(*label).size(17.0).color(if active {
                        theme::TEXT
                    } else {
                        theme::MUTED
                    });
                    if ui
                        .add(egui::Label::new(text).sense(Sense::click()))
                        .clicked()
                    {
                        st.lobby_filter = i as u8;
                        st.lobby_settings = false;
                    }
                    ui.add_space(22.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("v0.1.0").color(theme::MUTED));
                    ui.add_space(12.0);
                    ui.add_sized(
                        [300.0, 40.0],
                        egui::TextEdit::singleline(&mut st.lobby_search)
                            .hint_text("Search worlds...")
                            .font(FontId::proportional(16.0)),
                    );
                });
            });
        });

    // Status bar
    egui::Panel::bottom("lobby_status")
        .exact_size(30.0)
        .frame(
            egui::Frame::new()
                .fill(BG)
                .inner_margin(egui::Margin::symmetric(16, 5)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.painter().circle_filled(
                    pos2(ui.cursor().left() + 5.0, ui.cursor().top() + 9.0),
                    4.0,
                    AMBER_TEXT,
                );
                ui.add_space(16.0);
                let (text, color) = match &st.notice {
                    Some((text, true)) => (text.as_str(), theme::RED),
                    Some((text, false)) => (text.as_str(), theme::TEXT_SOFT),
                    None => ("Ready", theme::TEXT_SOFT),
                };
                ui.label(RichText::new(text).color(color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Android · Landscape").color(theme::MUTED));
                });
            });
        });

    // Sidebar
    egui::Panel::left("lobby_side")
        .exact_size(270.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(14, 16)),
        )
        .show(ui, |ui| {
            ui.label(RichText::new("LIBRARY").size(13.0).color(theme::MUTED));
            ui.add_space(14.0);
            for (filter, label) in [
                (0u8, "Home"),
                (1, "My Worlds"),
                (2, "Templates"),
                (3, "Samples"),
            ] {
                let active = !st.lobby_settings && st.lobby_filter == filter;
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                let rect = press_rect(ui, rect, &resp);
                if active {
                    glossy(ui, rect, theme::ACTIVE_BG, LINE, 9.0);
                    ui.painter().rect_filled(
                        Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
                        CornerRadius::ZERO,
                        AMBER_TEXT,
                    );
                }
                ui.painter().text(
                    pos2(rect.left() + 20.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(17.0),
                    if active {
                        theme::TEXT
                    } else {
                        theme::TEXT_SOFT
                    },
                );
                if resp.clicked() {
                    st.lobby_filter = filter;
                    st.lobby_settings = false;
                }
                ui.add_space(6.0);
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                let rect = press_rect(ui, rect, &resp);
                if st.lobby_settings {
                    glossy(ui, rect, theme::ACTIVE_BG, LINE, 9.0);
                }
                ui.painter().text(
                    pos2(rect.left() + 20.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    "Settings",
                    FontId::proportional(17.0),
                    theme::TEXT_SOFT,
                );
                if resp.clicked() {
                    st.lobby_settings = true;
                }
            });
        });

    // Main
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(BG)
                .inner_margin(egui::Margin::symmetric(28, 20)),
        )
        .show(ui, |ui| {
            if st.lobby_settings {
                ui.label(RichText::new("Settings").size(30.0).strong());
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    for (tab, label) in [(0u8, "General"), (1, "Appearance"), (2, "Audio")] {
                        let active = st.lobby_settings_tab == tab;
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(150.0, 44.0), Sense::click());
                        let rect = press_rect(ui, rect, &resp);
                        glossy(
                            ui,
                            rect,
                            if active { AMBER } else { PANEL },
                            if active { AMBER_EDGE } else { LINE },
                            9.0,
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(16.0),
                            if active { AMBER_TEXT } else { theme::TEXT_SOFT },
                        );
                        if resp.clicked() {
                            st.lobby_settings_tab = tab;
                        }
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(20.0);
                match st.lobby_settings_tab {
                    1 => {
                        ui.checkbox(
                            &mut st.appearance_gloss,
                            RichText::new("Glossy panels").size(17.0),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Theme: darker navy, amber accent.")
                                .color(theme::MUTED)
                                .size(15.0),
                        );
                    }
                    2 => {
                        ui.label(RichText::new("Volume").size(17.0));
                        ui.add(egui::Slider::new(&mut st.audio_volume, 0.0..=1.0).show_value(true));
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("There is no audio engine yet.")
                                .color(theme::MUTED)
                                .size(15.0),
                        );
                    }
                    _ => {
                        ui.checkbox(
                            &mut st.show_diagnostics,
                            RichText::new("Show diagnostics").size(17.0),
                        );
                        ui.add_space(10.0);
                        ui.checkbox(
                            &mut st.fit_layout,
                            RichText::new("Fit layout to screen").size(17.0),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Quality tiers are not available yet.")
                                .color(theme::MUTED)
                                .size(15.0),
                        );
                    }
                }
                return;
            }

            ui.horizontal(|ui| {
                ui.label(RichText::new("Worlds").size(32.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, vec2(170.0, 50.0), "Open World", false) {
                        let latest = st
                            .project_files
                            .iter()
                            .filter(|f| f.ends_with(".world"))
                            .filter_map(|f| st.world_modified(f).map(|time| (time, f)))
                            .max_by_key(|(time, _)| *time)
                            .map_or_else(|| st.current_world.clone(), |(_, f)| f.clone());
                        st.open_world(&latest);
                    }
                    ui.add_space(10.0);
                    if button(ui, vec2(210.0, 50.0), "+  Create World", true) {
                        st.create_world();
                    }
                });
            });
            ui.add_space(16.0);

            // Filter pills + count
            let mut worlds: Vec<String> = st
                .project_files
                .iter()
                .filter(|f| f.ends_with(".world"))
                .filter(|f| matches_search(f, &st.lobby_search))
                .cloned()
                .collect();
            // Templates and Samples are not the user's worlds.
            let library_view = matches!(st.lobby_filter, 2 | 3);
            if library_view {
                worlds.clear();
            }
            // "All" sorts by name, the other views newest first.
            if st.lobby_filter == 1 {
                worlds.sort();
            } else {
                worlds.sort_by_cached_key(|name| std::cmp::Reverse(st.world_modified(name)));
            }
            ui.horizontal(|ui| {
                for (filter, label) in [(0u8, "Recent"), (1, "All"), (2, "Templates")] {
                    let active = st.lobby_filter == filter;
                    let (rect, resp) = ui.allocate_exact_size(vec2(120.0, 42.0), Sense::click());
                    let rect = press_rect(ui, rect, &resp);
                    glossy(
                        ui,
                        rect,
                        if active { AMBER } else { PANEL },
                        if active { AMBER_EDGE } else { LINE },
                        9.0,
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(16.0),
                        if active { AMBER_TEXT } else { theme::TEXT_SOFT },
                    );
                    if resp.clicked() {
                        st.lobby_filter = filter;
                    }
                    ui.add_space(8.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !library_view {
                        ui.label(
                            RichText::new(format!("{} worlds", worlds.len())).color(theme::MUTED),
                        );
                    }
                });
            });
            ui.add_space(18.0);

            if library_view {
                ui.label(
                    RichText::new(if st.lobby_filter == 2 {
                        "Blank World is ready below. More templates soon."
                    } else {
                        "Samples soon. Blank World is ready below."
                    })
                    .color(theme::MUTED)
                    .size(16.0),
                );
                ui.add_space(14.0);
            }

            if worlds.is_empty() && !library_view {
                ui.label(
                    RichText::new("No worlds match your search.")
                        .color(theme::MUTED)
                        .size(17.0),
                );
                ui.add_space(14.0);
            }

            // Cards, wrapping into as many rows as needed.
            let gap = 18.0;
            // Fewer columns on narrow screens, so cards stay usable.
            let width = ui.available_width();
            let columns = ((width + gap) / (240.0 + gap)).floor().clamp(1.0, 3.0);
            let card_w = (((width - gap * (columns - 1.0)) / columns).floor() - 1.0).max(1.0);
            let card = vec2(card_w, 320.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        for name in &worlds {
                            world_card(ui, st, card, name);
                        }
                        blank_card(ui, st, card);
                    });
                });
        });
}

fn edited_label(st: &EditorState, name: &str) -> String {
    let Some(time) = st.world_modified(name) else {
        return "Not saved yet".to_string();
    };
    // A date in the future means the device clock moved.
    let Ok(age) = time.elapsed() else {
        return "Edit date unknown".to_string();
    };
    match age.as_secs() / 86_400 {
        0 => "Edited in the last day".to_string(),
        1 => "Edited 1 day ago".to_string(),
        days => format!("Edited {days} days ago"),
    }
}

/// Case-insensitive match on the name without its `.world` ending, which
/// every world shares.
fn matches_search(name: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    let query = query.strip_suffix(".world").unwrap_or(&query);
    let stem = name.strip_suffix(".world").unwrap_or(name);
    stem.to_lowercase().contains(query)
}

/// Thumbnail variation tied to the name, so a card keeps its picture when
/// the list is sorted or searched.
fn preview_seed(name: &str) -> usize {
    if name == MAIN_WORLD {
        0
    } else {
        1 + name.bytes().map(usize::from).sum::<usize>() % 4
    }
}

fn world_card(ui: &mut egui::Ui, st: &mut EditorState, size: egui::Vec2, name: &str) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let edge = if name == st.current_world {
        AMBER_EDGE
    } else {
        LINE
    };
    glossy(ui, rect, CARD, edge, 14.0);
    let img = Rect::from_min_size(
        pos2(rect.left() + 12.0, rect.top() + 12.0),
        vec2(size.x - 24.0, 210.0),
    );
    preview(ui, img, preview_seed(name));
    ui.painter().text(
        pos2(rect.left() + 16.0, img.bottom() + 34.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(19.0),
        theme::TEXT,
    );
    ui.painter().text(
        pos2(rect.left() + 16.0, img.bottom() + 62.0),
        Align2::LEFT_CENTER,
        edited_label(st, name),
        FontId::proportional(15.0),
        theme::MUTED,
    );
    if resp.clicked() {
        st.open_world(name);
    }
}

fn blank_card(ui: &mut egui::Ui, st: &mut EditorState, size: egui::Vec2) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let rect = press_rect(ui, rect, &resp);
    glossy(ui, rect, BG, LINE, 14.0);
    let p = ui.painter();
    p.text(
        pos2(rect.center().x, rect.top() + 110.0),
        Align2::CENTER_CENTER,
        "+",
        FontId::proportional(34.0),
        theme::MUTED,
    );
    p.text(
        pos2(rect.left() + 16.0, rect.top() + 256.0),
        Align2::LEFT_CENTER,
        "Blank World",
        FontId::proportional(19.0),
        theme::TEXT,
    );
    p.text(
        pos2(rect.left() + 16.0, rect.top() + 284.0),
        Align2::LEFT_CENTER,
        "Empty scene",
        FontId::proportional(15.0),
        theme::MUTED,
    );
    if resp.clicked() {
        st.create_world();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_the_shared_extension() {
        assert!(matches_search("Main.world", ""));
        assert!(matches_search("Folder1/Cave.world", " cave "));
        assert!(matches_search("Cave.world", "Cave.world"));
        assert!(!matches_search("Cave.world", "wor"));
    }

    #[test]
    fn main_world_keeps_the_starter_thumbnail() {
        assert_eq!(preview_seed(MAIN_WORLD), 0);
        assert!((1..=4).contains(&preview_seed("World2.world")));
    }
}
