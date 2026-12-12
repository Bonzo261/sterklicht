//! Netwerkuitgangen van Sterklicht: Art-Net en sACN (E1.31).
//!
//! De pakketten worden hier zelf opgebouwd. Dat zijn kleine, goed vastgelegde
//! formaten, en zo zijn er geen extra bibliotheken nodig die later kunnen
//! verouderen. Elk formaat heeft tests die de bytes controleren.

pub mod artnet;
pub mod nodes;
pub mod sacn;

pub use artnet::ArtNetOutput;
pub use sacn::SacnOutput;
