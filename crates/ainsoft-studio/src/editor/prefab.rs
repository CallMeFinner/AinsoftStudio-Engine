//! Prefabs: a saved object (with its children) that can be placed again
//! in any world. Placed copies are independent of the file.

use std::path::PathBuf;

use ainsoft_core::{NodeKind, Scene};

use super::{hierarchy, write_scene, EditorState};

impl EditorState {
    fn prefab_dir(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|d| d.join("prefabs"))
    }

    pub(crate) fn list_prefabs(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .prefab_dir()
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".prefab").map(str::to_string))
            .collect();
        names.sort();
        names
    }

    /// Saves the selection as a new prefab named after the primary object.
    pub(crate) fn save_prefab(&mut self) {
        let picked: Vec<_> = self
            .targets()
            .into_iter()
            .filter(|id| {
                self.scene
                    .node(*id)
                    .is_some_and(|n| n.kind != NodeKind::Ground)
            })
            .collect();
        let (Some(dir), false) = (self.prefab_dir(), picked.is_empty()) else {
            self.notice = Some(("Select an object to save as a prefab".into(), true));
            return;
        };
        let mut stem: String = self
            .picked_group()
            .or(self.selected)
            .and_then(|id| self.scene.node(id))
            .map_or("Prefab", |n| n.name.as_str())
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
            .take(40)
            .collect();
        if stem.trim().is_empty() {
            stem = "Prefab".into();
        }
        let mut prefab = Scene::new(stem.clone());
        // A whole folder selected is saved as a folder.
        let tops = match self.picked_group() {
            Some(folder) => vec![folder],
            None => hierarchy::roots(&self.scene, &picked),
        };
        for root in tops {
            hierarchy::copy_subtree(&self.scene, root, &mut prefab, None);
        }
        let name = (1..)
            .map(|i| match i {
                1 => stem.clone(),
                i => format!("{stem} {i}"),
            })
            .find(|n| !dir.join(format!("{n}.prefab")).exists())
            .expect("unbounded range");
        let result = std::fs::create_dir_all(&dir)
            .and_then(|()| write_scene(&prefab, &dir.join(format!("{name}.prefab"))));
        self.notice = Some(match result {
            Ok(()) => (format!("Saved prefab {name}"), false),
            Err(error) => (format!("Saving prefab failed: {error}"), true),
        });
    }

    /// Places a prefab at a free spot, as one undo step.
    pub(crate) fn place_prefab(&mut self, name: &str) {
        if !self.is_editing() {
            return;
        }
        let loaded = self
            .prefab_dir()
            .ok_or_else(|| "no writable folder".to_string())
            .and_then(|d| {
                std::fs::read_to_string(d.join(format!("{name}.prefab"))).map_err(|e| e.to_string())
            })
            .and_then(|text| Scene::from_json(&text).map_err(|e| e.to_string()));
        let prefab = match loaded {
            Ok(prefab) => prefab,
            Err(error) => {
                self.notice = Some((format!("Prefab {name} did not load: {error}"), true));
                return;
            }
        };
        let shapes = prefab
            .nodes()
            .iter()
            .filter(|n| !matches!(n.kind, NodeKind::Ground | NodeKind::Group))
            .count();
        if !self.has_room(shapes) {
            return;
        }
        let Some(anchor) = prefab
            .nodes()
            .iter()
            .find(|n| n.kind != NodeKind::Group)
            .map(|n| n.transform.position)
        else {
            return;
        };
        self.begin_action();
        let mut spot = self.free_spot();
        spot.y = anchor.y;
        let mut placed = Vec::new();
        let tops: Vec<_> = prefab.children_of(None).map(|n| n.id).collect();
        for root in tops {
            for (_, new) in hierarchy::copy_subtree(&prefab, root, &mut self.scene, None) {
                let Some(node) = self.scene.node(new) else {
                    continue;
                };
                let (kind, old_name) = (node.kind, node.name.clone());
                // Rename before checking, so the node does not clash with itself.
                if let Some(node) = self.scene.node_mut(new) {
                    node.name.clear();
                }
                let fresh = self.unused_name(&old_name);
                if let Some(node) = self.scene.node_mut(new) {
                    node.name = fresh;
                    if kind != NodeKind::Group {
                        node.transform.position =
                            ainsoft_core::clamp_position(node.transform.position + (spot - anchor));
                        placed.push(new);
                    }
                }
            }
        }
        if placed.len() > 1 {
            self.set_multi(true);
        }
        self.select_all_of(placed);
        self.end_action();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_prefab_can_be_placed_again() {
        let dir = std::env::temp_dir().join(format!("ainsoft-prefab-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut st = EditorState::default();
        st.open_storage(dir.clone());
        st.add_cube();
        st.save_prefab();
        let names = st.list_prefabs();
        assert_eq!(names.len(), 1);
        let count = st.scene.nodes().len();
        st.place_prefab(&names[0]);
        assert_eq!(st.scene.nodes().len(), count + 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
