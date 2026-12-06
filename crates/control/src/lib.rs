//! Bedieningspanelen van Sterklicht.
//!
//! - [`surface`]: de abstractielaag die voor elk paneel hetzelfde is;
//! - [`bcf2000`]: de vertaling van de Behringer BCF2000;
//! - [`midi`]: de MIDI-verbinding met automatisch herverbinden.
//!
//! Later komen hier drivers bij, zoals de Stream Deck.

pub mod bcf2000;
pub mod midi;
pub mod surface;

pub use bcf2000::Bcf2000Map;
pub use midi::{start_bcf2000, SharedSurface, SurfaceMsg};
pub use surface::{ControlEvent, Feedback, Layout, Surface};
