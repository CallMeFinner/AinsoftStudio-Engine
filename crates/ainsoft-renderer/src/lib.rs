//! Renderer policy: quality tiers and graphics-backend choice.
//!
//! The actual GPU work (wgpu) lives in the studio app for Step 1.
//! This crate holds the decisions as plain, testable logic so tier
//! and backend rules can be verified without a phone or a GPU.

pub mod backend;
pub mod fps;
pub mod quality;

pub use backend::{choose_backend, Backend, BackendRequest, DeviceClass};
pub use fps::FpsCounter;
pub use quality::QualityTier;
