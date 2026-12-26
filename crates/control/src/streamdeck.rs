//! Elgato Stream Deck via USB (HID), zonder de Elgato-software.
//!
//! Een achtergrondthread zoekt elke 2 seconden naar een Stream Deck. Is er
//! een, dan meldt hij het model ([`DeckMsg::Connected`]) en daarna elke
//! knop die ingedrukt of losgelaten wordt. Beelden en helderheid gaan via
//! [`DeckCmd`] naar dezelfde thread, zodat er maar één plek met het apparaat
//! praat. Wordt de Stream Deck losgetrokken, dan meldt de thread
//! [`DeckMsg::Disconnected`] en zoekt hij opnieuw.
//!
//! Werkt met elk model met knopschermpjes (Original/MK1, MK.2, Mini, XL,
//! Neo, Plus); de knopbeelden tekent [`crate::deckface`].

use std::sync::mpsc::{self, Sender};
use std::thread;

use image::RgbImage;

#[cfg(not(target_os = "android"))]
use crate::streamdeck_usb::run;

/// Op Android is er nooit een Stream Deck: opdrachten gaan nergens heen.
#[cfg(target_os = "android")]
fn run(_events: Sender<DeckMsg>, cmds: mpsc::Receiver<DeckCmd>) {
    for _ in cmds {}
}

/// Model en indeling van een verbonden Stream Deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckModel {
    /// Naam voor op het scherm, bijv. "Stream Deck Original".
    pub name: String,
    pub keys: u8,
    pub cols: u8,
    pub rows: u8,
    /// Breedte (= hoogte) van een knopbeeld in pixels.
    pub image_size: u32,
}

/// Wat de Stream Deck-thread meldt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckMsg {
    Connected(DeckModel),
    Disconnected,
    /// Knop `index` (vanaf 0, links boven, rij voor rij) ingedrukt of losgelaten.
    Key {
        index: u8,
        pressed: bool,
    },
    /// Er is een Stream Deck, maar Sterklicht kan hem niet openen.
    Problem(String),
}

/// Opdrachten voor de Stream Deck.
#[derive(Debug, Clone)]
pub enum DeckCmd {
    /// Beeld voor één knop (vierkant, wordt zo nodig geschaald).
    Image { key: u8, image: RgbImage },
    /// Helderheid in procent (0–100).
    Brightness(u8),
}

/// Welke knoppen zijn veranderd tussen twee keer lezen.
pub fn changes(before: &[bool], now: &[bool]) -> Vec<(u8, bool)> {
    now.iter()
        .enumerate()
        .filter(|(i, s)| before.get(*i).copied().unwrap_or(false) != **s)
        .map(|(i, s)| (i as u8, *s))
        .collect()
}

/// Start de Stream Deck-thread. Geeft het kanaal voor beelden en helderheid.
pub fn start_streamdeck(events: Sender<DeckMsg>) -> Sender<DeckCmd> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("streamdeck".into())
        .spawn(move || run(events, rx))
        .expect("kan de Stream Deck-thread niet starten");
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_veranderde_knoppen() {
        let before = [false, true, false];
        let now = [true, true, false];
        assert_eq!(changes(&before, &now), vec![(0, true)]);
        assert_eq!(changes(&now, &before), vec![(0, false)]);
        assert!(changes(&now, &now).is_empty());
    }
}
