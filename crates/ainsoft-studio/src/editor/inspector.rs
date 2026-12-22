//! Right panel: Transform, Material and Mesh sections of the selection.

use ainsoft_core::glam::{EulerRot, Quat};
use egui::{vec2, Align2, FontId, RichText, Sense, Stroke, StrokeKind};

use super::icons::Icon;
use super::widgets;
use super::{theme, EditorState};

pub(crate) fn show(ui: &mut egui::Ui, st: &mut EditorState) {
    let anim = ui.ctx().animate_value_with_time(
        egui::Id::unique("inspector_anim"),
        if st.show_inspector { 1.0 } else { 0.0 },
        0.25,
    );
    if anim < 0.99 {
        egui::Panel::right("ainsoft_inspector_tab")
            .exact_size(44.0 + anim * 316.0)
            .resizable(false)
            .frame(widgets::gutter_frame())
            .show(ui, |ui| {
                ui.add_space(24.0);
                if anim < 0.5 && widgets::vertical_tab(ui, "Inspector") {
                    st.show_inspector = true;
                }
            });
        return;
    }
    egui::Panel::right("ainsoft_inspector")
        .default_size(360.0)
        .size_range(300.0..=520.0)
        .resizable(true)
        .frame(widgets::gutter_frame())
        .show(ui, |ui| {
            widgets::panel_frame().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                header(ui, st);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| content(ui, st));
            });
            // Painted after the panel so its fill cannot cover the
            // handle; x is the panel border itself, so the bar sits
            // on the border line instead of beside it.
            widgets::drag_handle(ui, ui.max_rect().left() - 3.0);
        });
}

/// Filter row. It sits outside the scroll area so it never scrolls away,
/// and the buttons are placed first so they always keep their room.
fn header(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.add_space(8.0);
    let size = vec2(ui.available_width(), 38.0);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(8.0);
        // Folds every section, or opens them all again.
        let any_open = st.open_transform || st.open_material || st.open_physics || st.open_mesh;
        if widgets::icon_button(
            ui,
            Icon::Sliders,
            vec2(38.0, 38.0),
            widgets::Tone::Plain,
            !any_open,
            true,
        )
        .clicked()
        {
            st.open_transform = !any_open;
            st.open_material = !any_open;
            st.open_physics = !any_open;
            st.open_mesh = !any_open;
        }
        if widgets::close_button(ui) {
            st.show_inspector = false;
        }
        let width = (ui.available_width() - 8.0).max(60.0);
        ui.allocate_ui(vec2(width, 38.0), |ui| {
            widgets::search_field(
                ui,
                &mut st.inspector_filter,
                "Filter...",
                Icon::Filter,
                38.0,
            );
        });
    });
    ui.add_space(8.0);
}

fn content(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.spacing_mut().item_spacing = vec2(8.0, 12.0);

    let Some(id) = st.selected else {
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.label(RichText::new("Select a node to edit it.").color(theme::MUTED));
        });
        return;
    };
    let filter = st.inspector_filter.trim().to_lowercase();
    let wants = |title: &str| filter.is_empty() || title.to_lowercase().contains(&filter);

    if !["transform", "material", "mesh", "physics"]
        .iter()
        .any(|t| wants(t))
    {
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.label(RichText::new("No matching sections.").color(theme::MUTED));
        });
        return;
    }
    // While a Play session exists the scene is frozen: show where the
    // simulation has the node, read-only, instead of the stale editor value.
    let scene_editing = st.is_editing();
    let locked = st.is_locked(id);
    let editing = scene_editing && !locked;
    let count = st.targets().len();
    if st.multi_mode && count > 1 {
        let name = st
            .scene
            .node(id)
            .map(|n| n.name.clone())
            .unwrap_or_default();
        note(
            ui,
            theme::ACCENT,
            &format!("{count} selected. Fields edit {name}; gizmo drags apply to all unlocked."),
        );
    }
    if locked {
        note(ui, theme::AMBER, "Locked. Unlock to edit.");
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            if ui.button("Unlock").clicked() {
                st.unlock(id);
            }
        });
    }
    let live = st.scene.node(id).map(|node| st.display_transform(node));
    let Some(node) = st.scene.node_mut(id) else {
        return;
    };

    if wants("transform") {
        widgets::section(ui, Icon::Cube, "Transform", &mut st.open_transform, |ui| {
            ui.add_enabled_ui(editing, |ui| {
                let shown = live.unwrap_or(node.transform);
                let mut position = shown.position.to_array();
                let limit = ainsoft_core::MAX_COORDINATE;
                let range = Some(-limit..=limit);
                if widgets::vec3_row(ui, "Position", &mut position, 0.02, range) && editing {
                    node.transform.position = position.into();
                }

                // Rotation is stored as a quaternion; edit it as YXZ euler degrees.
                let mut rotation = match st.rotation_cache {
                    Some((cached, quat, angles))
                        if cached == id && quat.abs_diff_eq(shown.rotation, 1e-5) =>
                    {
                        angles
                    }
                    _ => {
                        let (ey, ex, ez) = shown.rotation.to_euler(EulerRot::YXZ);
                        [ex.to_degrees(), ey.to_degrees(), ez.to_degrees()]
                    }
                };
                if widgets::vec3_row(ui, "Rotation", &mut rotation, 0.5, None)
                    && editing
                    && rotation.iter().all(|angle| angle.is_finite())
                {
                    node.transform.rotation = Quat::from_euler(
                        EulerRot::YXZ,
                        rotation[1].to_radians(),
                        rotation[0].to_radians(),
                        rotation[2].to_radians(),
                    );
                    st.rotation_cache = Some((id, node.transform.rotation, rotation));
                }

                let mut scale = shown.scale.to_array();
                if widgets::vec3_row(ui, "Scale", &mut scale, 0.01, Some(0.1..=10.0)) && editing {
                    node.transform.scale =
                        locked_scale(node.kind, shown.scale.to_array(), scale).into();
                }
            });
        });
    }

    if wants("material") {
        widgets::section(ui, Icon::Drop, "Material", &mut st.open_material, |ui| {
            ui.add_enabled_ui(editing, |ui| {
                let mut material = node.material.clone();
                let mut changed = false;

                ui.horizontal(|ui| {
                    ui.add_sized(
                        [76.0, 40.0],
                        egui::Label::new(RichText::new("Color").size(15.0)),
                    );
                    ui.scope(|ui| {
                        ui.spacing_mut().interact_size = vec2(40.0, 40.0);
                        changed |= ui
                            .color_edit_button_rgba_unmultiplied(&mut material.base_color)
                            .changed();
                    });
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, 8.0, theme::FIELD_BG);
                    p.rect_stroke(r, 8.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
                    p.text(
                        r.left_center() + vec2(14.0, 0.0),
                        Align2::LEFT_CENTER,
                        hex(material.base_color),
                        FontId::proportional(15.0),
                        theme::TEXT,
                    );
                });

                changed |= widgets::slider_row(ui, "Roughness", &mut material.roughness, true);
                changed |= widgets::slider_row(ui, "Metallic", &mut material.metallic, true);
                // Material has no emission field yet; shown disabled so the
                // layout matches. Wire it up when the PBR fields land.
                let mut emission = 0.0;
                widgets::slider_row(ui, "Emission", &mut emission, false);

                if changed && editing {
                    node.material = material.sanitized();
                }
            });
        });
    }

    if wants("physics") {
        widgets::section(ui, Icon::Cube, "Physics", &mut st.open_physics, |ui| {
            ui.add_enabled_ui(scene_editing, |ui| {
                ui.add_enabled_ui(editing, |ui| {
                    ui.horizontal(|ui| {
                        let dynamic = node.physics.body_type == ainsoft_core::BodyType::Dynamic;
                        if ui.selectable_label(dynamic, "Dynamic").clicked() && editing {
                            node.physics.body_type = ainsoft_core::BodyType::Dynamic;
                        }
                        if ui.selectable_label(!dynamic, "Static").clicked() && editing {
                            node.physics.body_type = ainsoft_core::BodyType::Static;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [76.0, 32.0],
                            egui::Label::new(RichText::new("Mass").size(15.0)),
                        );
                        let mut mass = node.physics.mass;
                        if ui
                            .add(
                                egui::DragValue::new(&mut mass)
                                    .range(0.01..=1000.0)
                                    .speed(0.1),
                            )
                            .changed()
                            && editing
                        {
                            node.physics.mass = mass;
                        }
                    });
                    let mut bounce = node.physics.restitution;
                    if widgets::slider_row(ui, "Bounciness", &mut bounce, editing) && editing {
                        node.physics.restitution = bounce.clamp(0.0, 1.0);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [76.0, 32.0],
                        egui::Label::new(RichText::new("Gravity").size(15.0)),
                    );
                    ui.add(
                        egui::DragValue::new(&mut st.gravity_edit)
                            .range(-100.0..=100.0)
                            .speed(0.1),
                    );
                });
                let mut friction = node.physics.friction;
                if widgets::slider_row(ui, "Friction", &mut friction, editing) && editing {
                    node.physics.friction = friction.clamp(0.0, 1.0);
                }
            });
        });
    }

    if wants("mesh") {
        widgets::section(ui, Icon::Cube, "Mesh", &mut st.open_mesh, |ui| {
            ui.add_enabled_ui(editing, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [76.0, 32.0],
                        egui::Label::new(RichText::new("Name").size(15.0)),
                    );
                    ui.add(egui::TextEdit::singleline(&mut node.name).desired_width(f32::INFINITY));
                });
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [76.0, 32.0],
                        egui::Label::new(RichText::new("Visible").size(15.0)),
                    );
                    ui.checkbox(&mut node.visible, "");
                });
                ui.label(RichText::new(format!("Node id {}", node.id.0)).color(theme::MUTED));
            });
        });
    }
}

fn note(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.add(egui::Label::new(RichText::new(text).size(14.0).color(color)).wrap());
    });
}

/// Keeps locked axes equal, following whichever field was just edited.
pub(super) fn locked_scale(
    kind: ainsoft_core::NodeKind,
    old: [f32; 3],
    mut new: [f32; 3],
) -> [f32; 3] {
    let edited = (0..3).find(|&i| new[i] != old[i]).unwrap_or(0);
    let value = new[edited];
    match kind {
        ainsoft_core::NodeKind::Sphere => new = [value; 3],
        ainsoft_core::NodeKind::Cylinder if edited != 1 => {
            new[0] = value;
            new[2] = value;
        }
        _ => {}
    }
    new
}

/// `#RRGGBB` of a linear RGBA color, as the swatch shows it (sRGB).
fn hex(linear_rgba: [f32; 4]) -> String {
    let c = egui::Color32::from(egui::Rgba::from_rgba_unmultiplied(
        linear_rgba[0],
        linear_rgba[1],
        linear_rgba[2],
        linear_rgba[3],
    ));
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ainsoft_core::NodeKind;

    #[test]
    fn locked_axes_follow_the_edited_field() {
        let one = [1.0; 3];
        assert_eq!(
            locked_scale(NodeKind::Sphere, one, [1.0, 2.0, 1.0]),
            [2.0; 3]
        );
        assert_eq!(
            locked_scale(NodeKind::Cylinder, one, [1.0, 1.0, 3.0]),
            [3.0, 1.0, 3.0]
        );
    }
}
