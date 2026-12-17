//! Library side of the `gcs` CLI, so its builders can be tested.

pub use gc_studio::{cart as build, font};
pub mod calib;
pub mod fetchcal;
pub mod demo;
pub mod hello;
pub mod img;

/// Booting carts for the unit tests: the console's BIOS when its dumps are found, otherwise
/// the open BIOS (shared with gc-studio's tests).
#[cfg(test)]
#[path = "../../gc-studio/tests/boot/mod.rs"]
mod test_boot;
