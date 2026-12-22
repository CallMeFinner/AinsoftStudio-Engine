//! Crash recovery: unsaved work is written beside the world every few
//! seconds and offered back the next time that world opens.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ainsoft_core::Scene;
use egui::RichText;

use super::{theme, widgets, write_scene, EditorState};

const EVERY: Duration = Duration::from_secs(5);

/// The recovery file that belongs to a world file.
pub(super) fn path_for(world: &std::path::Path) -> PathBuf {
    let mut name = world.as_os_str().to_owned();
    name.push(".recover");
    name.into()
}

impl EditorState {
    fn recovery_path(&self) -> Option<PathBuf> {
        self.world_path(&self.current_world).map(|p| path_for(&p))
    }

    pub(crate) fn tick_recovery(&mut self) {
        if self.recovery.is_some()
            || !self.is_editing()
            || self.recovery_at.elapsed() < EVERY
            || self.scene == self.saved_scene
        {
            return;
        }
        self.recovery_at = Instant::now();
        if let Some(path) = self.recovery_path() {
            if let Err(error) = write_scene(&self.scene, &path) {
                log::warn!("recovery copy failed: {error}");
            }
        }
    }

    /// Looks for leftover work after a world was opened.
    pub(super) fn check_recovery(&mut self) {
        self.recovery = None;
        let Some(path) = self.recovery_path() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        match Scene::from_json(&text) {
            Ok(scene) if scene != self.scene => self.recovery = Some(scene),
            Ok(_) => {
                std::fs::remove_file(path).ok();
            }
            // Left on disk so it can be inspected.
            Err(error) => log::warn!("recovery copy did not load: {error}"),
        }
    }

    /// Called after a successful save. Keeps a copy still being offered.
    pub(super) fn clear_recovery(&mut self) {
        if self.recovery.is_none() {
            if let Some(path) = self.recovery_path() {
                std::fs::remove_file(path).ok();
            }
        }
    }

    pub(crate) fn restore_recovery(&mut self) {
        if let Some(scene) = self.recovery.take() {
            self.begin_action();
            self.gravity_edit = scene.gravity;
            self.scene = scene;
            self.reset_selection();
            self.end_action();
        }
    }

    pub(crate) fn discard_recovery(&mut self) {
        self.recovery = None;
        self.clear_recovery();
    }
}

pub(super) fn show(ctx: &egui::Context, st: &mut EditorState) {
    if st.recovery.is_none() {
        return;
    }
    egui::Modal::new(egui::Id::unique("recovery"))
        .frame(widgets::panel_frame().inner_margin(20.0))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Unsaved work found").size(20.0).strong());
            ui.label(
                RichText::new(format!(
                    "{} has changes that were not saved.",
                    st.current_world
                ))
                .color(theme::MUTED),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Restore").clicked() {
                    st.restore_recovery();
                }
                if ui.button("Discard").clicked() {
                    st.discard_recovery();
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_work_is_offered_after_a_crash() {
        let dir = std::env::temp_dir().join(format!("ainsoft-recover-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut st = EditorState::default();
        st.open_storage(dir.clone());
        st.add_cube();
        st.recovery_at = Instant::now() - EVERY;
        st.tick_recovery();
        let mut again = EditorState::default();
        again.open_storage(dir.clone());
        assert!(again.recovery.is_some());
        again.restore_recovery();
        assert_eq!(again.scene, st.scene);
        assert!(again.save());
        assert!(!path_for(&dir.join("scene.ainsoft.json")).exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
