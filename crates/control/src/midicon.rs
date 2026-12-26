//! Elation MIDIcon (de eerste, met 8 faders, 32 knoppen en 12 pads).
//!
//! De indeling komt uit de officiële handleiding ("MIDI Messages"). Het
//! paneel stuurt alles als noot of CC; de **pagina** zit in het MIDI-kanaal:
//!
//! | Element | MIDI | Kanaal |
//! | --- | --- | --- |
//! | Faders 1–8 | CC 1–8 | playbackpagina |
//! | Knoppen a/b/c onder playback 1–8 | noot 29–52 (per playback a, b, c) | playbackpagina |
//! | Knoppen 1–32 (rechts) | noot 53–84 | geheugenpagina |
//! | Pads 1–12 | noot 1–12 | 1 |
//! | Wielen 1–3: omhoog / omlaag / indrukken | noot 13–21 | 1 |
//! | Knoppen S1–S6 | noot 22–27 | 1 |
//! | Master | CC 9 | 1 |
//! | Blackout (knop) | noot 89 (noot 28 = stand van blackout, niet gebruikt) | 1 |
//! | Playbackpagina omhoog / omlaag | noot 85 / 86, nieuwe pagina = kanaal van CC 10 | 1 |
//! | Geheugenpagina omhoog / omlaag | noot 87 / 88, nieuwe pagina = kanaal van CC 11 | 1 |
//!
//! Terug naar het paneel (kanaal 1): lampjes boven de playbacks = noot 31, 34,
//! …, 52; lampjes van de pads = noot 1–12; lampje blackout = noot 89; het
//! playbackdisplay en -kanaal = CC 10 op het kanaal van de pagina; het
//! geheugendisplay = CC 11. Zodra het paneel één lampbericht krijgt, laat het
//! de lampjes aan de software over.

use std::io;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::Duration;

use crate::midi_ports::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use serde::{Deserialize, Serialize};

use crate::midi::pick_port;
use crate::surface::from_7bit;

/// Aantal pagina's (MIDI-kanalen).
pub const PAGES: u8 = 16;

/// Eén bedieningselement van de MIDIcon. Nummers vanaf 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "lowercase")]
pub enum McElement {
    /// Fader 0–7.
    Fader(u8),
    /// De masterfader.
    Master,
    /// Knop a (bovenste rij) onder playback 0–7.
    A(u8),
    /// Knop b (middelste rij) onder playback 0–7.
    B(u8),
    /// Knop c (onderste rij) onder playback 0–7.
    C(u8),
    /// Knop 0–31 rechtsboven.
    Memory(u8),
    /// Pad 0–11 rechtsonder.
    Pad(u8),
    /// Knop S1–S6 (0–5) bovenaan.
    Shortcut(u8),
    /// Wiel 0–2 (draaien).
    Wheel(u8),
    /// Wiel 0–2 indrukken.
    WheelPush(u8),
    /// De blackoutknop.
    Blackout,
}

impl McElement {
    /// Bestaat dit element?
    pub fn valid(self) -> bool {
        match self {
            McElement::Fader(i) | McElement::A(i) | McElement::B(i) | McElement::C(i) => i < 8,
            McElement::Memory(i) => i < 32,
            McElement::Pad(i) => i < 12,
            McElement::Shortcut(i) => i < 6,
            McElement::Wheel(i) | McElement::WheelPush(i) => i < 3,
            McElement::Master | McElement::Blackout => true,
        }
    }

    /// Heeft dit element een stand (fader of wiel)?
    pub fn is_level(self) -> bool {
        matches!(self, McElement::Fader(_) | McElement::Master | McElement::Wheel(_))
    }
}

/// Wat de MIDIcon meldt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McEvent {
    /// Fader `index` op `level` (0..=255), op playbackpagina `page` (0..16).
    Fader { index: u8, page: u8, level: u8 },
    /// Masterfader op `level` (0..=255).
    Master { level: u8 },
    /// Knop ingedrukt of losgelaten. `page` is de pagina die bij de knop hoort
    /// (playback voor a/b/c, geheugen voor 1–32, anders 0).
    Button { element: McElement, page: u8, pressed: bool },
    /// Wiel `index` één tik omhoog (+1) of omlaag (−1).
    Wheel { index: u8, step: i8 },
    /// Het paneel zegt welke playbackpagina nu geldt.
    PlaybackPage(u8),
    /// Het paneel zegt welke geheugenpagina nu geldt.
    MemoryPage(u8),
    /// Paginaknop ingedrukt: playback (`memory: false`) of geheugen, omhoog of omlaag.
    PageButton { memory: bool, up: bool },
}

/// Vertaalt een MIDI-bericht van de MIDIcon. Andere berichten geven `None`.
pub fn decode(msg: &[u8]) -> Option<McEvent> {
    let [status, number, value] = *msg else { return None };
    let ch = status & 0x0f;
    match status & 0xf0 {
        0xB0 => match number {
            1..=8 => Some(McEvent::Fader { index: number - 1, page: ch, level: from_7bit(value) }),
            9 => Some(McEvent::Master { level: from_7bit(value) }),
            10 => Some(McEvent::PlaybackPage(ch)),
            11 => Some(McEvent::MemoryPage(ch)),
            _ => None,
        },
        0x90 | 0x80 => {
            let pressed = status & 0xf0 == 0x90 && value > 0;
            let button = |element, page| Some(McEvent::Button { element, page, pressed });
            match number {
                1..=12 => button(McElement::Pad(number - 1), 0),
                13..=21 => {
                    let wheel = (number - 13) / 3;
                    match (number - 13) % 3 {
                        2 => button(McElement::WheelPush(wheel), 0),
                        // Een tik telt bij het indrukken van de "noot".
                        d if pressed => {
                            Some(McEvent::Wheel { index: wheel, step: if d == 0 { 1 } else { -1 } })
                        }
                        _ => None,
                    }
                }
                22..=27 => button(McElement::Shortcut(number - 22), 0),
                29..=52 => {
                    let i = (number - 29) / 3;
                    let el = match (number - 29) % 3 {
                        0 => McElement::A(i),
                        1 => McElement::B(i),
                        _ => McElement::C(i),
                    };
                    button(el, ch)
                }
                53..=84 => button(McElement::Memory(number - 53), ch),
                85..=88 if pressed => Some(McEvent::PageButton {
                    memory: number >= 87,
                    up: number == 85 || number == 87,
                }),
                89 => button(McElement::Blackout, 0),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Terugkoppeling naar de MIDIcon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McFeedback {
    /// Lampje boven playback 0–7.
    PlaybackLed { index: u8, lit: bool },
    /// Lampje van pad 0–11.
    PadLed { index: u8, lit: bool },
    /// Lampje van blackout.
    BlackoutLed(bool),
    /// Playbackpagina (0..16): display en kanaal van faders en knoppen a/b/c.
    PlaybackPage(u8),
    /// Geheugenpagina (0..16): display en kanaal van knoppen 1–32.
    MemoryPage(u8),
}

/// Maakt het MIDI-bericht voor terugkoppeling, of `None` als het element niet bestaat.
pub fn encode(fb: McFeedback) -> Option<[u8; 3]> {
    let note = |n: u8, lit: bool| [0x90, n, if lit { 127 } else { 0 }];
    Some(match fb {
        McFeedback::PlaybackLed { index, lit } if index < 8 => note(31 + 3 * index, lit),
        McFeedback::PadLed { index, lit } if index < 12 => note(1 + index, lit),
        McFeedback::BlackoutLed(lit) => note(89, lit),
        McFeedback::PlaybackPage(p) if p < PAGES => [0xB0 | p, 10, 0],
        McFeedback::MemoryPage(p) if p < PAGES => [0xB0 | p, 11, 0],
        _ => return None,
    })
}

/// Wat de MIDIcon-thread meldt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McMsg {
    Connected(String),
    Disconnected,
    Event(McEvent),
}

/// Een verbonden MIDIcon.
pub struct Midicon {
    name: String,
    _input: MidiInputConnection<()>,
    output: MidiOutputConnection,
}

impl Midicon {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn send(&mut self, fb: McFeedback) -> io::Result<()> {
        match encode(fb) {
            Some(msg) => self.output.send(&msg).map_err(|e| io::Error::other(e.to_string())),
            None => Ok(()),
        }
    }
}

/// Gedeelde toegang tot de verbonden MIDIcon (of niets).
pub type SharedMidicon = Arc<Mutex<Option<Midicon>>>;

/// Welke MIDI-poort de MIDIcon is (een deel van de naam). Leeg = zoek naar
/// "MIDIcon". Op sommige systemen heet hij "USB Audio Device"; dan kies je
/// de poort in Beheer.
pub type SharedPort = Arc<RwLock<String>>;

/// Het deel van de poortnaam waarop gezocht wordt.
pub fn wanted_port(setting: &str) -> String {
    let s = setting.trim();
    if s.is_empty() {
        "MIDIcon".to_string()
    } else {
        s.to_string()
    }
}

fn connect(wanted: &str, events: Sender<McMsg>) -> Option<Midicon> {
    let input = MidiInput::new("Sterklicht MIDIcon in").ok()?;
    let in_ports = input.ports();
    let in_names: Vec<String> =
        in_ports.iter().map(|p| input.port_name(p).unwrap_or_default()).collect();
    let in_port = in_ports.get(pick_port(&in_names, wanted)?)?.clone();

    let output = MidiOutput::new("Sterklicht MIDIcon uit").ok()?;
    let out_ports = output.ports();
    let out_names: Vec<String> =
        out_ports.iter().map(|p| output.port_name(p).unwrap_or_default()).collect();
    let out_port = out_ports.get(pick_port(&out_names, wanted)?)?.clone();

    let name = input.port_name(&in_port).unwrap_or_else(|_| wanted.to_string());
    let input_conn = input
        .connect(
            &in_port,
            "sterklicht-midicon-in",
            move |_, msg, _| {
                if let Some(ev) = decode(msg) {
                    let _ = events.send(McMsg::Event(ev));
                }
            },
            (),
        )
        .map_err(|e| log::warn!("MIDIcon-ingang niet te openen: {e}"))
        .ok()?;
    let output_conn = output
        .connect(&out_port, "sterklicht-midicon-out")
        .map_err(|e| log::warn!("MIDIcon-uitgang niet te openen: {e}"))
        .ok()?;
    Some(Midicon { name, _input: input_conn, output: output_conn })
}

/// Start de thread die de MIDIcon zoekt en verbonden houdt. Verandert de
/// gekozen poort, dan wordt opnieuw gezocht.
pub fn start_midicon(port: SharedPort, events: Sender<McMsg>) -> SharedMidicon {
    let shared: SharedMidicon = Arc::new(Mutex::new(None));
    let device = shared.clone();
    thread::Builder::new()
        .name("midicon".into())
        .spawn(move || {
            let mut connected: Option<String> = None;
            let mut lister: Option<MidiInput> = None;
            let mut wait = Duration::from_secs(1);
            loop {
                if lister.is_none() {
                    match MidiInput::new("Sterklicht MIDIcon zoeken") {
                        Ok(i) => {
                            lister = Some(i);
                            wait = Duration::from_secs(1);
                        }
                        Err(_) => {
                            thread::sleep(wait);
                            wait = (wait * 2).min(Duration::from_secs(60));
                            continue;
                        }
                    }
                }
                let wanted = wanted_port(&port.read().map(|p| p.clone()).unwrap_or_default());
                let names: Vec<String> = lister
                    .as_ref()
                    .map(|l| l.ports().iter().filter_map(|p| l.port_name(p).ok()).collect())
                    .unwrap_or_default();
                let present = pick_port(&names, &wanted).is_some();
                if connected.is_some() && (!present || connected.as_deref() != Some(&wanted)) {
                    if let Ok(mut d) = device.lock() {
                        *d = None;
                    }
                    connected = None;
                    log::info!("MIDIcon losgekoppeld");
                    if events.send(McMsg::Disconnected).is_err() {
                        return;
                    }
                }
                if connected.is_none() && present {
                    if let Some(dev) = connect(&wanted, events.clone()) {
                        let name = dev.name().to_string();
                        if let Ok(mut d) = device.lock() {
                            *d = Some(dev);
                        }
                        connected = Some(wanted);
                        log::info!("MIDIcon verbonden: {name}");
                        if events.send(McMsg::Connected(name)).is_err() {
                            return;
                        }
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("kan de MIDIcon-thread niet starten");
    shared
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faders_en_master() {
        assert_eq!(decode(&[0xB0, 1, 127]), Some(McEvent::Fader { index: 0, page: 0, level: 255 }));
        assert_eq!(decode(&[0xB3, 8, 0]), Some(McEvent::Fader { index: 7, page: 3, level: 0 }));
        assert_eq!(decode(&[0xB0, 9, 127]), Some(McEvent::Master { level: 255 }));
        assert_eq!(decode(&[0xB4, 10, 0]), Some(McEvent::PlaybackPage(4)));
        assert_eq!(decode(&[0xB2, 11, 0]), Some(McEvent::MemoryPage(2)));
        assert_eq!(decode(&[0xB0, 64, 127]), None);
    }

    #[test]
    fn playbackknoppen_a_b_c() {
        let b = |element, page, pressed| Some(McEvent::Button { element, page, pressed });
        assert_eq!(decode(&[0x90, 29, 127]), b(McElement::A(0), 0, true));
        assert_eq!(decode(&[0x90, 30, 127]), b(McElement::B(0), 0, true));
        assert_eq!(decode(&[0x91, 31, 127]), b(McElement::C(0), 1, true));
        assert_eq!(decode(&[0x90, 52, 0]), b(McElement::C(7), 0, false));
        assert_eq!(decode(&[0x80, 50, 64]), b(McElement::A(7), 0, false));
    }

    #[test]
    fn rechterkant_pads_wielen_en_s_knoppen() {
        let b = |element, page| Some(McEvent::Button { element, page, pressed: true });
        assert_eq!(decode(&[0x92, 53, 127]), b(McElement::Memory(0), 2));
        assert_eq!(decode(&[0x90, 84, 127]), b(McElement::Memory(31), 0));
        assert_eq!(decode(&[0x90, 1, 127]), b(McElement::Pad(0), 0));
        assert_eq!(decode(&[0x90, 12, 127]), b(McElement::Pad(11), 0));
        assert_eq!(decode(&[0x90, 22, 127]), b(McElement::Shortcut(0), 0));
        assert_eq!(decode(&[0x90, 27, 127]), b(McElement::Shortcut(5), 0));
        assert_eq!(decode(&[0x90, 89, 127]), b(McElement::Blackout, 0));
        assert_eq!(decode(&[0x90, 28, 127]), None, "stand van blackout, niet de knop");
        assert_eq!(decode(&[0x90, 13, 127]), Some(McEvent::Wheel { index: 0, step: 1 }));
        assert_eq!(decode(&[0x90, 14, 127]), Some(McEvent::Wheel { index: 0, step: -1 }));
        assert_eq!(decode(&[0x80, 14, 0]), None, "loslaten telt niet als tik");
        assert_eq!(decode(&[0x90, 15, 127]), b(McElement::WheelPush(0), 0));
        assert_eq!(decode(&[0x90, 19, 127]), Some(McEvent::Wheel { index: 2, step: 1 }));
        assert_eq!(decode(&[0x90, 21, 127]), b(McElement::WheelPush(2), 0));
        assert_eq!(decode(&[0x90, 85, 127]), Some(McEvent::PageButton { memory: false, up: true }));
        assert_eq!(decode(&[0x90, 88, 127]), Some(McEvent::PageButton { memory: true, up: false }));
        assert_eq!(decode(&[0x90, 88, 0]), None);
        assert_eq!(decode(&[0xF8]), None);
    }

    #[test]
    fn lampjes_en_displays() {
        assert_eq!(encode(McFeedback::PlaybackLed { index: 0, lit: true }), Some([0x90, 31, 127]));
        assert_eq!(encode(McFeedback::PlaybackLed { index: 7, lit: false }), Some([0x90, 52, 0]));
        assert_eq!(encode(McFeedback::PadLed { index: 11, lit: true }), Some([0x90, 12, 127]));
        assert_eq!(encode(McFeedback::BlackoutLed(true)), Some([0x90, 89, 127]));
        assert_eq!(encode(McFeedback::PlaybackPage(2)), Some([0xB2, 10, 0]));
        assert_eq!(encode(McFeedback::MemoryPage(15)), Some([0xBF, 11, 0]));
        assert_eq!(encode(McFeedback::PlaybackPage(16)), None);
        assert_eq!(encode(McFeedback::PadLed { index: 12, lit: true }), None);
    }

    #[test]
    fn elk_element_heeft_een_noot_of_cc() {
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..=127u8 {
            for status in [0x90u8, 0xB0] {
                if let Some(McEvent::Button { element, .. }) = decode(&[status, n, 127]) {
                    assert!(element.valid(), "{element:?}");
                    seen.insert(element);
                }
            }
        }
        // 8×3 playbackknoppen, 32 geheugen, 12 pads, 6 S-knoppen, 3 wielen indrukken, blackout.
        assert_eq!(seen.len(), 24 + 32 + 12 + 6 + 3 + 1);
    }

    #[test]
    fn element_als_json() {
        let j = serde_json::to_string(&McElement::Pad(3)).unwrap();
        assert_eq!(j, r#"{"kind":"pad","index":3}"#);
        let m: McElement = serde_json::from_str(r#"{"kind":"master"}"#).unwrap();
        assert_eq!(m, McElement::Master);
        assert_eq!(wanted_port(" "), "MIDIcon");
        assert_eq!(wanted_port("USB Audio"), "USB Audio");
    }
}
