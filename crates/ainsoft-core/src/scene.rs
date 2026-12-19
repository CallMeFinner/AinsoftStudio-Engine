use glam::Mat4;
use serde::{Deserialize, Serialize};

use crate::{Material, Transform};

/// Bump when the JSON layout changes; loaders reject newer versions
/// instead of silently misreading them.
pub const SCENE_FORMAT_VERSION: u32 = 1;

/// Stable node handle. Ids are never reused inside one scene, so a
/// stale selection in the editor cannot point at a different node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub parent: Option<NodeId>,
    pub transform: Transform,
    pub material: Material,
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format_version: u32,
    pub name: String,
    nodes: Vec<Node>,
    next_id: u64,
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: SCENE_FORMAT_VERSION,
            name: name.into(),
            nodes: Vec::new(),
            next_id: 1,
        }
    }

    /// Starter scene shown on first launch: ground, cube, sphere.
    pub fn starter() -> Self {
        let mut scene = Self::new("Untitled");
        scene.add_node("Ground", None, Transform::default());
        scene.add_node(
            "Cube",
            None,
            Transform::from_position(glam::Vec3::new(0.0, 0.5, 0.0)),
        );
        scene.add_node(
            "Sphere",
            None,
            Transform::from_position(glam::Vec3::new(2.0, 0.5, 0.0)),
        );
        scene
    }

    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        parent: Option<NodeId>,
        transform: Transform,
    ) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(Node {
            id,
            name: name.into(),
            parent,
            transform,
            material: Material::default(),
            visible: true,
        });
        id
    }

    /// Removes a node and its whole subtree.
    pub fn remove_node(&mut self, id: NodeId) -> bool {
        if self.node(id).is_none() {
            return false;
        }
        let mut doomed = vec![id];
        let mut index = 0;
        while index < doomed.len() {
            let parent = doomed[index];
            for node in &self.nodes {
                if node.parent == Some(parent) && !doomed.contains(&node.id) {
                    doomed.push(node.id);
                }
            }
            index += 1;
        }
        self.nodes.retain(|node| !doomed.contains(&node.id));
        true
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn children_of(&self, parent: Option<NodeId>) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(move |node| node.parent == parent)
    }

    /// World matrix by walking the parent chain. A missing parent is
    /// treated as root so a damaged scene still renders something.
    pub fn world_matrix(&self, id: NodeId) -> Option<Mat4> {
        let node = self.node(id)?;
        let local = node.transform.to_matrix();
        match node.parent {
            Some(parent) => Some(match self.world_matrix(parent) {
                Some(parent_world) => parent_world * local,
                None => local,
            }),
            None => Some(local),
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, SceneError> {
        let scene: Scene = serde_json::from_str(text)?;
        if scene.format_version > SCENE_FORMAT_VERSION {
            return Err(SceneError::UnsupportedVersion(scene.format_version));
        }
        Ok(scene)
    }
}

#[derive(Debug)]
pub enum SceneError {
    Json(serde_json::Error),
    UnsupportedVersion(u32),
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(f, "scene JSON error: {error}"),
            Self::UnsupportedVersion(version) => write!(
                f,
                "scene format v{version} is newer than supported v{SCENE_FORMAT_VERSION}"
            ),
        }
    }
}

impl std::error::Error for SceneError {}

impl From<serde_json::Error> for SceneError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn starter_scene_has_three_root_nodes() {
        let scene = Scene::starter();
        assert_eq!(scene.children_of(None).count(), 3);
    }

    #[test]
    fn remove_node_removes_subtree() {
        let mut scene = Scene::new("Test");
        let parent = scene.add_node("Parent", None, Transform::default());
        let child = scene.add_node("Child", Some(parent), Transform::default());
        scene.add_node("Grandchild", Some(child), Transform::default());
        scene.add_node("Sibling", None, Transform::default());

        assert!(scene.remove_node(parent));
        assert_eq!(scene.nodes().len(), 1);
        assert_eq!(scene.nodes()[0].name, "Sibling");
        assert!(!scene.remove_node(parent));
    }

    #[test]
    fn ids_are_never_reused() {
        let mut scene = Scene::new("Test");
        let first = scene.add_node("A", None, Transform::default());
        scene.remove_node(first);
        let second = scene.add_node("B", None, Transform::default());
        assert_ne!(first, second);
    }

    #[test]
    fn world_matrix_combines_parents() {
        let mut scene = Scene::new("Test");
        let parent = scene.add_node(
            "Parent",
            None,
            Transform::from_position(Vec3::new(1.0, 0.0, 0.0)),
        );
        let child = scene.add_node(
            "Child",
            Some(parent),
            Transform::from_position(Vec3::new(0.0, 3.0, 0.0)),
        );
        let world = scene.world_matrix(child).expect("child exists");
        assert_eq!(world.transform_point3(Vec3::ZERO), Vec3::new(1.0, 3.0, 0.0));
    }

    #[test]
    fn json_round_trip_preserves_scene() {
        let scene = Scene::starter();
        let restored = Scene::from_json(&scene.to_json().expect("serialize")).expect("parse");
        assert_eq!(scene, restored);
    }

    #[test]
    fn newer_format_version_is_rejected() {
        let mut scene = Scene::new("Test");
        scene.format_version = SCENE_FORMAT_VERSION + 1;
        let json = scene.to_json().expect("serialize");
        assert!(matches!(
            Scene::from_json(&json),
            Err(SceneError::UnsupportedVersion(_))
        ));
    }
}
