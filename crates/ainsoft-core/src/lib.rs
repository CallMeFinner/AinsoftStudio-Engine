//! Engine core: scene graph, transforms, and materials.
//!
//! No rendering or UI code lives here, so this crate stays testable
//! on any machine without a GPU.

pub mod material;
pub mod scene;
pub mod transform;

pub use material::Material;
pub use scene::{Node, NodeId, Scene, SCENE_FORMAT_VERSION};
pub use transform::Transform;
