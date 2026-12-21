//! World files: one scene file per world in the app's data folder.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ainsoft_core::{NodeKind, Scene, Transform};

use super::{write_scene, EditorState, Workspace};

/// The first world. It keeps the file name used before there were
/// several worlds, so existing saves still open.
pub(crate) const MAIN_WORLD: &str = "Main.world";
const MAIN_FILE: &str = "scene.ainsoft.json";

impl EditorState {
    fn world_path(&self, name: &str) -> Option<PathBuf> {
        let file = if name == MAIN_WORLD { MAIN_FILE } else { name };
        self.data_dir.as_ref().map(|dir| dir.join(file))
    }

    /// Lists the worlds in `dir` and opens the main one.
    pub(crate) fn open_storage(&mut self, dir: PathBuf) {
        let mut found: Vec<String> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.ends_with(".world") && name != MAIN_WORLD)
            .collect();
        found.sort();
        for name in found {
            if !self.project_files.contains(&name) {
                self.project_files.push(name);
            }
        }
        self.data_dir = Some(dir);
        if let Some(path) = self.world_path(MAIN_WORLD) {
            self.load_scene_file(&path);
        }
    }

    fn report(&mut self, message: String, error: bool) {
        if error {
            log::error!("{message}");
        } else {
            log::info!("{message}");
        }
        self.notice = Some((message, error));
    }

    /// Writes the open world. False (with a notice) when it could not.
    pub(crate) fn save(&mut self) -> bool {
        let name = self.current_world.clone();
        let result = match self.world_path(&name) {
            Some(path) => self.save_scene_file(&path),
            None => Err(std::io::Error::other("no writable folder")),
        };
        match result {
            Ok(()) => {
                self.saved_scene = self.scene.clone();
                self.report(format!("Saved {name}"), false);
                true
            }
            Err(error) => {
                self.report(format!("Saving {name} failed: {error}"), true);
                false
            }
        }
    }

    /// Saves only if something changed. True when nothing is left unsaved.
    pub(crate) fn autosave(&mut self) -> bool {
        self.scene == self.saved_scene || self.save()
    }

    /// Switches to another world, saving the open one first. Stays put if
    /// that save fails or the other file cannot be read.
    pub(crate) fn open_world(&mut self, name: &str) {
        if name == self.current_world {
            self.workspace = Workspace::Model;
            return;
        }
        self.stop();
        if !self.autosave() {
            return;
        }
        let Some(path) = self.world_path(name) else {
            self.report("no writable folder".to_string(), true);
            return;
        };
        if path.exists() {
            let blocked = self.save_blocked;
            if !self.load_scene_file(&path) {
                // The flag belongs to the world that is still open.
                self.save_blocked = blocked;
                return;
            }
        } else {
            // Only the main world is listed before it has a file.
            self.replace_scene(Scene::starter());
        }
        self.current_world = name.to_string();
        self.rotation_cache = None;
        self.script_error = false;
        self.script_console = "ready".to_string();
        self.notice = None;
        self.workspace = Workspace::Model;
    }

    fn replace_scene(&mut self, scene: Scene) {
        self.selected = scene.nodes().first().map(|n| n.id);
        self.gravity_edit = scene.gravity;
        self.last_seen = scene.clone();
        self.saved_scene = scene.clone();
        self.scene = scene;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.save_blocked = false;
    }

    /// Makes an empty world (just the ground) under an unused name and
    /// returns that name.
    pub(crate) fn add_world(&mut self) -> Option<String> {
        if self.data_dir.is_none() {
            self.report("no writable folder".to_string(), true);
            return None;
        }
        let name = (2..).map(|n| format!("World{n}.world")).find(|name| {
            !self.project_files.contains(name) && !self.world_path(name).is_some_and(|p| p.exists())
        })?;
        let mut scene = Scene::new(name.trim_end_matches(".world"));
        scene.add_node_kind("Ground", NodeKind::Ground, None, Transform::default());
        let path = self.world_path(&name)?;
        if let Err(error) = write_scene(&scene, &path) {
            self.report(format!("Creating {name} failed: {error}"), true);
            return None;
        }
        self.project_files.push(name.clone());
        Some(name)
    }

    /// Creates an empty world and opens it.
    pub(crate) fn create_world(&mut self) {
        if let Some(name) = self.add_world() {
            self.open_world(&name);
        }
    }

    /// Removes a file from the project. A world file is renamed, not
    /// erased, so it can be recovered. The open world stays.
    pub(crate) fn remove_file(&mut self, name: &str) {
        if name == MAIN_WORLD || name == self.current_world {
            return;
        }
        if let Some(path) = self.world_path(name).filter(|p| p.exists()) {
            let target = (1..)
                .map(|i| path.with_extension(format!("deleted-{i}")))
                .find(|candidate| !candidate.exists());
            if let Some(Err(error)) = target.map(|t| std::fs::rename(&path, t)) {
                self.report(format!("Deleting {name} failed: {error}"), true);
                return;
            }
        }
        self.project_files.retain(|f| f != name);
    }

    /// When the world file was last written.
    pub(crate) fn world_modified(&self, name: &str) -> Option<SystemTime> {
        modified(&self.world_path(name)?)
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ainsoft-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn storage(dir: &Path) -> EditorState {
        let mut state = EditorState::default();
        state.open_storage(dir.to_path_buf());
        state
    }

    #[test]
    fn worlds_are_separate_and_survive_a_restart() {
        let dir = temp("worlds");
        let mut state = storage(&dir);
        state.add_cube();
        let main = state.scene.clone();
        state.create_world();
        assert_eq!(state.current_world, "World2.world");
        assert_eq!(state.scene.nodes().len(), 1);
        state.add_cube();
        let second = state.scene.clone();
        state.open_world(MAIN_WORLD);
        assert_eq!(state.scene, main);
        let mut restarted = storage(&dir);
        assert_eq!(restarted.scene, main);
        restarted.open_world("World2.world");
        assert_eq!(restarted.scene, second);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn names_stay_unique_and_delete_is_recoverable() {
        let dir = temp("names");
        let mut state = storage(&dir);
        let a = state.add_world().expect("a");
        let b = state.add_world().expect("b");
        state.remove_file(&a);
        let c = state.add_world().expect("c");
        assert_ne!(b, c);
        assert_eq!(a, c);
        assert!(dir.join("World2.deleted-1").exists());
        state.remove_file(MAIN_WORLD);
        assert!(state.project_files.iter().any(|f| f == MAIN_WORLD));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn autosave_writes_only_real_changes() {
        let dir = temp("auto");
        let mut state = storage(&dir);
        assert!(state.autosave());
        assert!(!dir.join(MAIN_FILE).exists());
        state.add_cube();
        assert!(state.autosave());
        assert_eq!(storage(&dir).scene, state.scene);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_damaged_world_does_not_replace_the_open_one() {
        let dir = temp("damaged");
        std::fs::write(dir.join("Bad.world"), "not json").expect("write");
        let mut state = storage(&dir);
        state.open_world("Bad.world");
        assert_eq!(state.current_world, MAIN_WORLD);
        assert!(state.notice.as_ref().is_some_and(|(_, error)| *error));
        assert_eq!(
            std::fs::read_to_string(dir.join("Bad.world")).expect("kept"),
            "not json"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
