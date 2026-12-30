//! Reusable native game-engine primitives for fixed-timestep Rust applications.
//!
//! The crate is independent of game rules and content. Its public modules provide:
//! - native windows and a fixed-tick application loop in [`app`];
//! - `wgpu` rendering and CPU vector geometry in [`graphics`];
//! - keyboard, mouse, and gamepad snapshots in [`input`];
//! - generated FM music, sound effects, mixing, and native output in [`audio`];
//! - animation, particles, collision, platforming, state stacks, and diagnostics.
//!
//! Run `cargo run -p syringa-p --example minimal` for a standalone example that
//! generates FM samples, presents three vector frames, and exits. Offline vector and
//! audio examples are also available in this crate's module documentation.

pub mod animation;
pub mod app;
pub mod audio;
pub mod diagnostics;
pub mod graphics;
pub mod input;
pub mod particles;
pub mod physics;
pub mod platform;
pub mod state;
pub mod time;

/// Stable crate identifier displayed by applications and diagnostics.
pub const ENGINE_NAME: &str = "syringa-p";
