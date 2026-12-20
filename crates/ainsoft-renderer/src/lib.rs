//! Renderer: wgpu pipelines plus quality/backend policy.
//!
//! Policy (tiers, backend choice) stays plain, testable logic;
//! GPU pipelines live beside it: camera, mesh geometry,
//! and the Step 3 cube (Step 2 triangle retired).

pub mod backend;
pub mod camera;
pub mod cube;
pub mod fps;
pub mod mesh;
pub mod quality;

pub use backend::{choose_backend, Backend, BackendRequest, DeviceClass};
pub use cube::{CubeRenderer, DEPTH_FORMAT};
pub use fps::FpsCounter;
pub use quality::QualityTier;
