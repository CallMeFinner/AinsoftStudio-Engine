//! Renderer: wgpu pipelines plus quality/backend policy.
//!
//! Policy (tiers, backend choice) stays plain, testable logic;
//! GPU pipelines live beside it, starting with the Step 2
//! triangle.

pub mod backend;
pub mod fps;
pub mod quality;
pub mod triangle;

pub use backend::{choose_backend, Backend, BackendRequest, DeviceClass};
pub use fps::FpsCounter;
pub use quality::QualityTier;
pub use triangle::TriangleRenderer;
