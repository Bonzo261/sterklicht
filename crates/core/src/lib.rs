//! Kern van Sterklicht.
//!
//! De DMX-gegevens en de uitvoerlus. Patch, programmer en cuelijst staan in
//! `sterklicht-show` en leveren hun waarden via een [`Renderer`].

pub mod dmx;
pub mod engine;

pub use dmx::{DmxError, DmxState, Universe, CHANNELS};
pub use engine::{
    replace_outputs, DmxOutput, Gate, OutputEngine, OutputStatus, PendingOutputs, Renderer,
    Sending, SharedState, DEFAULT_FPS,
};
