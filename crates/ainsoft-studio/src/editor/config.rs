//! `Config/DefaultEngine.ini`: project settings in Unreal's ini layout.

use std::path::{Path, PathBuf};

use egui::RichText;

use super::super::{theme, widgets, EditorState};

pub(crate) const FILE: &str = "DefaultEngine.ini";
const MAPS: &str = "/Script/EngineSettings.GameMapsSettings";
const PHYSICS: &str = "/Script/Engine.PhysicsSettings";

const TEMPLATE: &str = "; Project settings. Lines starting with ; are comments.

[/Script/EngineSettings.GameMapsSettings]
; World the editor opens at start, for example /Game/Worlds/Main
EditorStartupMap=/Game/Worlds/Main

[/Script/Engine.PhysicsSettings]
; Gravity for NEW worlds, in cm/s^2 as in Unreal (-981 is Earth)
DefaultGravityZ=-981
";

/// The value of `key` in `[section]`. Names ignore case; the last one wins.
fn value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    let mut found = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name.eq_ignore_ascii_case(section);
        } else if let Some((name, v)) = line.split_once('=') {
            if inside && name.trim().eq_ignore_ascii_case(key) {
                found = Some(v.trim().trim_matches('"'));
            }
        }
    }
    found
}

/// Gravity in the engine's m/s^2.
fn gravity(text: &str) -> Option<f32> {
    let cm: f32 = value(text, PHYSICS, "DefaultGravityZ")?.parse().ok()?;
    cm.is_finite().then_some(cm / 100.0)
}

/// `/Game/Worlds/Folder1/Cave.Cave` becomes `Folder1/Cave.world`.
fn world_file(map: &str) -> String {
    let map = map.strip_prefix("/Game/").unwrap_or(map);
    let map = map.strip_prefix("Worlds/").unwrap_or(map);
    let stem = map.split_once('.').map_or(map, |(stem, _)| stem);
    format!("{stem}.world")
}

fn path_in(dir: &Path) -> PathBuf {
    dir.join("Config").join(FILE)
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

fn text_id() -> egui::Id {
    egui::Id::unique("engine_ini_text")
}

impl EditorState {
    fn config_path(&self) -> Option<PathBuf> {
        self.data_dir.as_deref().map(path_in)
    }

    fn config_text(&self) -> String {
        self.config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_else(|| TEMPLATE.to_string())
    }

    /// Creates the file on first run and opens the startup world.
    pub(super) fn load_config(&mut self) {
        let Some(path) = self.config_path() else {
            return;
        };
        if !path.exists() {
            if let Err(error) = write(&path, TEMPLATE) {
                log::warn!("cannot create {FILE}: {error}");
            }
        }
        let text = self.config_text();
        let Some(map) = value(&text, MAPS, "EditorStartupMap") else {
            return;
        };
        let name = world_file(map);
        if name != self.current_world && self.project_files.contains(&name) {
            // Opening a world leaves the lobby; at startup we stay there.
            let workspace = self.workspace;
            self.open_world(&name);
            self.workspace = workspace;
        }
    }

    /// Project gravity for a new world, if the file sets a valid one.
    pub(super) fn default_gravity(&self) -> Option<f32> {
        gravity(&self.config_text())
    }

    pub(crate) fn open_config(&mut self, ctx: &egui::Context) {
        let text = self.config_text();
        ctx.data_mut(|d| d.insert_temp(text_id(), text));
    }

    /// Problems worth telling the creator about after saving.
    fn config_problem(&self, text: &str) -> Option<String> {
        if value(text, PHYSICS, "DefaultGravityZ").is_some() && gravity(text).is_none() {
            return Some("DefaultGravityZ must be a number".to_string());
        }
        let name = world_file(value(text, MAPS, "EditorStartupMap")?);
        (!self.project_files.contains(&name)).then(|| format!("World {name} does not exist"))
    }

    fn save_config(&mut self, text: &str) {
        let result = match self.config_path() {
            Some(path) => write(&path, text),
            None => Err(std::io::Error::other("no writable folder")),
        };
        self.notice = Some(match result {
            Ok(()) => match self.config_problem(text) {
                Some(problem) => (format!("Saved {FILE}. {problem}"), true),
                None => (format!("Saved {FILE}"), false),
            },
            Err(error) => (format!("Saving {FILE} failed: {error}"), true),
        });
    }

    /// The text editor for the file, while it is open.
    pub(crate) fn show_config(&mut self, ctx: &egui::Context) {
        let Some(mut text) = ctx.data(|d| d.get_temp::<String>(text_id())) else {
            return;
        };
        let mut close = false;
        egui::Modal::new(egui::Id::unique("engine_ini"))
            .frame(widgets::panel_frame().inner_margin(20.0))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.label(RichText::new(FILE).size(20.0).strong());
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .code_editor()
                                .desired_rows(14)
                                .desired_width(f32::INFINITY),
                        );
                    });
                if let Some((message, error)) = &self.notice {
                    let color = if *error { theme::AMBER } else { theme::MUTED };
                    ui.label(RichText::new(message).color(color));
                }
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.save_config(&text);
                    }
                    close = ui.button("Close").clicked();
                });
            });
        ctx.data_mut(|d| {
            if close {
                d.remove::<String>(text_id());
            } else {
                d.insert_temp(text_id(), text);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_unreal_style_ini() {
        let text = "; c\n[/script/engine.physicssettings]\nDefaultGravityZ = -500\n";
        assert_eq!(gravity(text), Some(-5.0));
        assert_eq!(value(text, MAPS, "DefaultGravityZ"), None);
        assert_eq!(world_file("/Game/Worlds/Main.Main"), "Main.world");
        assert_eq!(world_file("Folder1/Cave"), "Folder1/Cave.world");
    }

    #[test]
    fn settings_apply_to_the_project() {
        let dir = std::env::temp_dir().join(format!("ainsoft-ini-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut st = EditorState::default();
        st.open_storage(dir.clone());
        assert!(path_in(&dir).exists());
        let world = st.add_world().expect("world");
        st.save_config(
            "[/Script/EngineSettings.GameMapsSettings]\nEditorStartupMap=/Game/Worlds/World2\n\
             [/Script/Engine.PhysicsSettings]\nDefaultGravityZ=-162\n",
        );
        let mut again = EditorState::default();
        again.open_storage(dir.clone());
        assert_eq!(again.current_world, world);
        let next = again.add_world().expect("next");
        again.open_world(&next);
        assert!((again.scene.gravity + 1.62).abs() < 0.001);
        std::fs::remove_dir_all(&dir).ok();
    }
}
