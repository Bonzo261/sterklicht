//! Kern van Sterklicht.
//!
//! Fase 1 bevat alleen de DMX-gegevens en de uitvoerlus. Patch, programmer en
//! cuelijst volgen in fase 3.

pub mod dmx;
pub mod engine;

pub use dmx::{DmxError, DmxState, Universe, CHANNELS};
pub use engine::{DmxOutput, OutputEngine, OutputStatus, SharedState, DEFAULT_FPS};
