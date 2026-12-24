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
    pub(super) fn world_path(&self, name: &str) -> Option<PathBuf> {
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
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(folder) = entry.file_name().into_string() else {
                continue;
            };
            if !entry.path().is_dir() || !folder.starts_with("Folder") {
                continue;
            }
            for file in std::fs::read_dir(entry.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = format!("{folder}/{}", file.file_name().to_string_lossy());
                if name.ends_with(".world") && !self.project_files.contains(&name) {
                    self.project_files.push(name);
                }
            }
            self.folders.push(folder);
        }
        self.folders.sort();
        self.data_dir = Some(dir);
        if let Some(path) = self.world_path(MAIN_WORLD) {
            self.load_scene_file(&path);
        }
        self.check_recovery();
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
                self.clear_recovery();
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
        // A game has no world file; only its progress is kept.
        if self.game {
            return match (self.game_save.as_mut(), self.physics.as_ref()) {
                (Some(save), Some(world)) => save.flush(&world.saved_data),
                _ => true,
            };
        }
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
        self.check_recovery();
        self.rotation_cache = None;
        self.script_error = false;
        self.script_console = "ready".to_string();
        self.notice = None;
        self.workspace = Workspace::Model;
    }

    fn replace_scene(&mut self, scene: Scene) {
        self.gravity_edit = scene.gravity;
        self.last_seen = scene.clone();
        self.saved_scene = scene.clone();
        self.scene = scene;
        self.reset_selection();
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
        if let Some(path) = self.world_path(name) {
            std::fs::remove_file(super::recovery::path_for(&path)).ok();
        }
        self.project_files.retain(|f| f != name);
    }

    /// Copies a world to the next free "-copy" name and returns that name.
    pub(crate) fn duplicate_world(&mut self, name: &str) -> Option<String> {
        let stem = name.strip_suffix(".world")?;
        if name == self.current_world && !self.autosave() {
            return None;
        }
        let source = self.world_path(name)?;
        let copy = (1..)
            .map(|n| match n {
                1 => format!("{stem}-copy.world"),
                n => format!("{stem}-copy{n}.world"),
            })
            .find(|c| {
                !self.project_files.contains(c) && !self.world_path(c).is_some_and(|p| p.exists())
            })?;
        let target = self.world_path(&copy)?;
        let result = if source.exists() {
            std::fs::copy(&source, &target).map(|_| ())
        } else if name == self.current_world {
            write_scene(&self.scene, &target)
        } else {
            write_scene(&Scene::starter(), &target)
        };
        if let Err(error) = result {
            self.report(format!("Copying {name} failed: {error}"), true);
            return None;
        }
        self.project_files.push(copy.clone());
        Some(copy)
    }

    /// Renames a world. The main world keeps its name, and an existing
    /// file is never overwritten.
    pub(crate) fn rename_world(&mut self, old: &str, new_stem: &str) -> bool {
        let stem = new_stem.trim().trim_end_matches(".world");
        let valid = !stem.is_empty()
            && stem.len() <= 48
            && stem
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c));
        // A renamed world stays in its folder.
        let folder = old
            .rsplit_once('/')
            .map_or(String::new(), |(f, _)| format!("{f}/"));
        let new = format!("{folder}{stem}.world");
        if old == MAIN_WORLD || !old.ends_with(".world") || !valid || new == old {
            return false;
        }
        let (Some(from), Some(to)) = (self.world_path(old), self.world_path(&new)) else {
            return false;
        };
        if new.eq_ignore_ascii_case(MAIN_WORLD) || self.project_files.contains(&new) || to.exists()
        {
            self.report(format!("{new} already exists"), true);
            return false;
        }
        if let Err(error) = std::fs::rename(&from, &to) {
            self.report(format!("Renaming {old} failed: {error}"), true);
            return false;
        }
        std::fs::rename(
            super::recovery::path_for(&from),
            super::recovery::path_for(&to),
        )
        .ok();
        for file in &mut self.project_files {
            if file == old {
                file.clone_from(&new);
            }
        }
        if self.current_world == old {
            self.current_world = new;
        }
        true
    }

    /// Makes the next free "FolderN" directory for worlds.
    pub(crate) fn add_folder(&mut self) {
        let Some(dir) = self.data_dir.clone() else {
            self.report("no writable folder".to_string(), true);
            return;
        };
        let Some(name) = (1..)
            .map(|n| format!("Folder{n}"))
            .find(|name| !dir.join(name).exists())
        else {
            return;
        };
        match std::fs::create_dir(dir.join(&name)) {
            Ok(()) => self.folders.push(name),
            Err(error) => self.report(format!("Creating {name} failed: {error}"), true),
        }
    }

    /// Removes a folder only when nothing is left in it.
    pub(crate) fn remove_folder(&mut self, name: &str) {
        let Some(path) = self.data_dir.as_ref().map(|d| d.join(name)) else {
            return;
        };
        match std::fs::remove_dir(path) {
            Ok(()) => self.folders.retain(|f| f != name),
            Err(_) => self.report(
                format!("{name} still holds worlds or deleted backups"),
                true,
            ),
        }
    }

    /// Moves a world into a folder, or back to the root with `None`.
    pub(crate) fn move_world(&mut self, name: &str, folder: Option<&str>) -> bool {
        if name == MAIN_WORLD || !self.project_files.iter().any(|f| f == name) {
            return false;
        }
        let file = name.rsplit('/').next().unwrap_or(name);
        let new = folder.map_or_else(|| file.to_string(), |f| format!("{f}/{file}"));
        let (Some(from), Some(to)) = (self.world_path(name), self.world_path(&new)) else {
            return false;
        };
        if new == name {
            return false;
        }
        if new == MAIN_WORLD || self.project_files.contains(&new) || to.exists() {
            self.report(format!("{new} already exists"), true);
            return false;
        }
        if let Err(error) = std::fs::rename(&from, &to) {
            self.report(format!("Moving {name} failed: {error}"), true);
            return false;
        }
        std::fs::rename(
            super::recovery::path_for(&from),
            super::recovery::path_for(&to),
        )
        .ok();
        for entry in &mut self.project_files {
            if entry == name {
                entry.clone_from(&new);
            }
        }
        if self.current_world == name {
            self.current_world = new;
        }
        true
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
    fn worlds_can_be_copied_and_renamed() {
        let dir = temp("copy");
        let mut state = storage(&dir);
        state.add_cube();
        let copy = state.duplicate_world(MAIN_WORLD).expect("copy");
        assert_eq!(copy, "Main-copy.world");
        assert!(state.rename_world(&copy, "Level 1"));
        assert!(dir.join("Level 1.world").exists());
        assert!(!state.rename_world("Level 1.world", "../escape"));
        assert!(!state.rename_world("Level 1.world", "main"));
        assert!(!state.rename_world(MAIN_WORLD, "Other"));
        state.open_world("Level 1.world");
        assert!(state.rename_world("Level 1.world", "Level 2"));
        assert_eq!(state.current_world, "Level 2.world");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn worlds_move_between_folders_and_survive_a_restart() {
        let dir = temp("folders");
        let mut state = storage(&dir);
        state.add_folder();
        let world = state.add_world().expect("world");
        assert!(state.move_world(&world, Some("Folder1")));
        assert!(!state.move_world(MAIN_WORLD, Some("Folder1")));
        assert!(state.rename_world("Folder1/World2.world", "Cave"));
        let mut again = storage(&dir);
        again.open_world("Folder1/Cave.world");
        assert_eq!(again.current_world, "Folder1/Cave.world");
        again.remove_folder("Folder1");
        assert_eq!(again.folders, ["Folder1"]);
        assert!(again.move_world("Folder1/Cave.world", None));
        again.remove_folder("Folder1");
        assert!(again.folders.is_empty());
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
