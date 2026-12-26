//! Uitgangen van Sterklicht: Art-Net en sACN (E1.31) over het netwerk, en
//! USB-DMX-adapters (uDMX, Enttec DMX USB Pro, Open DMX, NX-DMX, UMX2) rechtstreeks.
//!
//! De netwerkpakketten worden hier zelf opgebouwd. Dat zijn kleine, goed
//! vastgelegde formaten, en zo zijn er geen extra bibliotheken nodig die later
//! kunnen verouderen. Elk formaat heeft tests die de bytes controleren.

pub mod artnet;
pub mod artrdm;
pub mod nodes;
pub mod rdm;
pub mod sacn;
pub mod timecode;
pub mod umx2;
pub mod usb;
mod usb_list;

pub use artnet::ArtNetOutput;
pub use sacn::SacnOutput;
pub use usb::{UsbDmxOutput, UsbKind};
