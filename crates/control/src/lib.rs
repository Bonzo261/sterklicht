//! Bedieningspanelen van Sterklicht.
//!
//! - [`surface`]: de abstractielaag die voor elk paneel hetzelfde is;
//! - [`bcf2000`]: de vertaling van de Behringer BCF2000;
//! - [`midi`]: de MIDI-verbinding met automatisch herverbinden;
//! - [`generic`]: andere MIDI-apparaten (functies kies je met "leren");
//! - [`midicon`]: Elation MIDIcon (vaste indeling uit de handleiding);
//! - [`mtc`], [`msc`] en [`osc`]: tijdcode en opdrachten van andere programma's;
//! - [`sound_input`]: een geluidsingang openen, voor de twee hieronder;
//! - [`ltc`]: tijdcode als geluidssignaal;
//! - [`beat`]: tempo en maat uit muziek halen;
//! - [`streamdeck`]: Elgato Stream Deck via USB, zonder de Elgato-software;
//! - [`deckface`]: de knopbeelden voor de Stream Deck.

pub mod bcf2000;
pub mod beat;
pub mod deckface;
pub mod generic;
pub mod ltc;
pub mod midi;
pub mod midicon;
pub mod msc;
pub mod mtc;
pub mod osc;
pub mod sound_input;
pub mod streamdeck;
#[cfg(not(target_os = "android"))]
mod streamdeck_usb;
pub mod surface;

#[cfg(not(target_os = "android"))]
use midir as midi_ports;
#[cfg(target_os = "android")]
#[path = "no_midi.rs"]
mod midi_ports;

pub use bcf2000::{bcl_messages, bcl_reply, Bcf2000Map};
pub use deckface::KeyFace;
pub use generic::{start_midi_inputs, MidiInMsg, SharedSkip};
pub use midi::{start_bcf2000, SharedMap, SharedSurface, SurfaceMsg};
pub use midicon::{
    start_midicon, McElement, McEvent, McFeedback, McMsg, SharedMidicon, SharedPort,
};
pub use streamdeck::{start_streamdeck, DeckCmd, DeckModel, DeckMsg};
pub use surface::{ControlEvent, Feedback, Layout, Surface};
