//! Renderer: wgpu pipelines plus quality/backend policy.
//!
//! Policy (tiers, backend choice) stays plain, testable logic;
//! GPU pipelines live beside it: camera, mesh geometry,
//! and the Step 5 grid/primitives scene.

pub mod backend;
pub mod camera;
pub mod fps;
pub mod mesh;
pub mod picking;
pub mod primitives;
pub mod quality;
pub mod scene_renderer;

pub use backend::{choose_backend, Backend, BackendRequest, DeviceClass};
pub use fps::FpsCounter;
pub use quality::QualityTier;
pub use scene_renderer::{SceneRenderer, DEPTH_FORMAT};
