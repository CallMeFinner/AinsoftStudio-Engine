//! Engine core: scene graph, transforms, and materials.
//!
//! No rendering or UI code lives here, so this crate stays testable
//! on any machine without a GPU.

pub mod material;
pub mod pack;
pub mod scene;
pub mod transform;

/// Re-exported so editor/renderer code uses the exact glam
/// version the scene types are built with.
pub use glam;
pub use material::Material;
pub use scene::{clamp_position, MAX_COORDINATE};
pub use scene::{BodyType, Node, NodeId, NodeKind, PhysicsSettings, Scene, SCENE_FORMAT_VERSION};
pub use transform::Transform;
