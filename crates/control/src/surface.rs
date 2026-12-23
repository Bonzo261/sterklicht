//! De abstractielaag: elk bedieningspaneel spreekt dezelfde taal.
//!
//! Een paneel meldt wat er gebeurt ("fader 3 staat op 70%", "knop 9
//! ingedrukt") als [`ControlEvent`], en krijgt terugkoppeling ("zet motorfader 3
//! op 50%", "knop 9 aan") als [`Feedback`]. De rest van Sterklicht weet niet
//! welk paneel het is. Een nieuw paneel, zoals later een Stream Deck, is
//! alleen een nieuwe driver die deze twee typen vertaalt.

use std::io;
use sterklicht_lang::tr;

/// Iets wat de gebruiker op een paneel doet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEvent {
    /// Fader `index` (vanaf 0) staat op `level` (0 t/m 255).
    Fader { index: u8, level: u8 },
    /// Draaiknop `index` (vanaf 0) staat op `level` (0 t/m 255).
    Encoder { index: u8, level: u8 },
    /// Knop `index` (vanaf 0) is ingedrukt of losgelaten.
    Button { index: u8, pressed: bool },
}

/// Terugkoppeling naar een paneel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feedback {
    /// Motorfader `index` naar `level` (0 t/m 255).
    Fader { index: u8, level: u8 },
    /// Lichtkrans van draaiknop `index` op `level` (0 t/m 255).
    Encoder { index: u8, level: u8 },
    /// Lampje van knop `index` aan of uit.
    Button { index: u8, lit: bool },
}

/// Hoeveel bedieningselementen een paneel heeft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub faders: u8,
    pub encoders: u8,
    pub buttons: u8,
}

/// Een aangesloten bedieningspaneel.
pub trait Surface: Send {
    /// Naam voor op het scherm, bijv. "BCF2000".
    fn name(&self) -> String;
    /// Welke elementen dit paneel heeft.
    fn layout(&self) -> Layout;
    /// Stuur terugkoppeling naar het paneel.
    fn send(&mut self, feedback: Feedback) -> io::Result<()>;
    /// Zet de indeling die Sterklicht verwacht op het paneel zelf (als het
    /// paneel dat kan). Duurt een paar seconden.
    fn program(&mut self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            tr("dit paneel kan niet worden ingesteld", "this panel cannot be set up"),
        ))
    }
}

/// Zet een 7-bits MIDI-waarde (0..=127) om naar 0..=255.
pub fn from_7bit(v: u8) -> u8 {
    ((v.min(127) as u16 * 255 + 63) / 127) as u8
}

/// Zet 0..=255 om naar een 7-bits MIDI-waarde (0..=127).
pub fn to_7bit(level: u8) -> u8 {
    ((level as u16 * 127 + 127) / 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omrekenen_7bit_klopt_aan_de_randen() {
        assert_eq!(from_7bit(0), 0);
        assert_eq!(from_7bit(127), 255);
        assert_eq!(to_7bit(0), 0);
        assert_eq!(to_7bit(255), 127);
    }

    #[test]
    fn heen_en_terug_geeft_dezelfde_midi_waarde() {
        for v in 0..=127u8 {
            assert_eq!(to_7bit(from_7bit(v)), v, "waarde {v}");
        }
    }
}
