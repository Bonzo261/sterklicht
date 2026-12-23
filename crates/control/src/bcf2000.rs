//! Behringer BCF2000: vertaling tussen MIDI en de abstractielaag.
//!
//! Uitgangspunt is de fabrieksindeling van de BCF2000 (preset 1), op MIDI-kanaal 1:
//!
//! | Element | MIDI | Index in Sterklicht |
//! | --- | --- | --- |
//! | Draaiknoppen 1–8 | CC 1–8 | encoder 0–7 |
//! | Indrukken draaiknoppen 1–8 | CC 33–40 | knop 16–23 |
//! | Bovenste knoppenrij 1–8 | CC 65–72 | knop 0–7 |
//! | Onderste knoppenrij 1–8 | CC 73–80 | knop 8–15 |
//! | Faders 1–8 | CC 81–88 | fader 0–7 |
//!
//! De BCF2000 beweegt een motorfader en zet een knoplampje als hij dezelfde
//! CC terugkrijgt. Staat het paneel op een andere preset, dan kan de indeling
//! hier worden aangepast via [`Bcf2000Map`].

use crate::surface::{from_7bit, to_7bit, ControlEvent, Feedback, Layout};
use sterklicht_lang::tr;

/// Welke CC-nummers de BCF2000 gebruikt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bcf2000Map {
    /// MIDI-kanaal, 0 = kanaal 1.
    pub channel: u8,
    pub encoders: u8,
    pub encoder_push: u8,
    pub top_row: u8,
    pub bottom_row: u8,
    pub faders: u8,
}

impl Default for Bcf2000Map {
    fn default() -> Self {
        Self { channel: 0, encoders: 1, encoder_push: 33, top_row: 65, bottom_row: 73, faders: 81 }
    }
}

/// Elementen van de BCF2000 zoals Sterklicht ze ziet.
pub const LAYOUT: Layout = Layout { faders: 8, encoders: 8, buttons: 24 };

fn in_block(cc: u8, first: u8) -> Option<u8> {
    (first..first + 8).contains(&cc).then(|| cc - first)
}

impl Bcf2000Map {
    /// Controleert of de blokken van 8 binnen 0–127 vallen en elkaar niet overlappen.
    pub fn check(&self) -> Result<(), String> {
        if self.channel > 15 {
            return Err(tr(
                "Het MIDI-kanaal gaat van 1 tot 16.",
                "The MIDI channel goes from 1 to 16.",
            )
            .into());
        }
        let blocks = [
            ("Faders", self.faders),
            (tr("Draaiknoppen", "Encoders"), self.encoders),
            (tr("Draaiknoppen indrukken", "Encoder push"), self.encoder_push),
            (tr("Bovenste knoppen", "Upper buttons"), self.top_row),
            (tr("Onderste knoppen", "Lower buttons"), self.bottom_row),
        ];
        for (name, first) in blocks {
            if first > 120 {
                return Err(tr!(
                    "{name}: het eerste CC-nummer mag hoogstens 120 zijn (8 op een rij)." => "{name}: the first CC number can be at most 120 (8 in a row)."
                ));
            }
        }
        for (i, (a, fa)) in blocks.iter().enumerate() {
            for (b, fb) in &blocks[i + 1..] {
                if fa.abs_diff(*fb) < 8 {
                    return Err(
                        tr!("{a} en {b} gebruiken dezelfde CC-nummers." => "{a} and {b} use the same CC numbers."),
                    );
                }
            }
        }
        Ok(())
    }

    /// Vertaalt een MIDI-bericht van het paneel. Andere berichten geven `None`.
    pub fn decode(&self, msg: &[u8]) -> Option<ControlEvent> {
        let [status, cc, value] = *msg else { return None };
        if status != 0xB0 | (self.channel & 0x0f) {
            return None;
        }
        if let Some(i) = in_block(cc, self.faders) {
            return Some(ControlEvent::Fader { index: i, level: from_7bit(value) });
        }
        if let Some(i) = in_block(cc, self.encoders) {
            return Some(ControlEvent::Encoder { index: i, level: from_7bit(value) });
        }
        let pressed = value >= 64;
        if let Some(i) = in_block(cc, self.top_row) {
            return Some(ControlEvent::Button { index: i, pressed });
        }
        if let Some(i) = in_block(cc, self.bottom_row) {
            return Some(ControlEvent::Button { index: 8 + i, pressed });
        }
        if let Some(i) = in_block(cc, self.encoder_push) {
            return Some(ControlEvent::Button { index: 16 + i, pressed });
        }
        None
    }

    /// Maakt het MIDI-bericht voor terugkoppeling, of `None` als het element niet bestaat.
    pub fn encode(&self, fb: Feedback) -> Option<[u8; 3]> {
        let status = 0xB0 | (self.channel & 0x0f);
        let (cc, value) = match fb {
            Feedback::Fader { index, level } if index < 8 => (self.faders + index, to_7bit(level)),
            Feedback::Encoder { index, level } if index < 8 => {
                (self.encoders + index, to_7bit(level))
            }
            Feedback::Button { index, lit } => {
                let cc = match index {
                    0..=7 => self.top_row + index,
                    8..=15 => self.bottom_row + index - 8,
                    16..=23 => self.encoder_push + index - 16,
                    _ => return None,
                };
                (cc, if lit { 127 } else { 0 })
            }
            _ => return None,
        };
        Some([status, cc, value])
    }
}

/// Fabrikant-ID van Behringer in SysEx.
const BEHRINGER: [u8; 3] = [0x00, 0x20, 0x32];
/// Model-ID van de BCF2000.
const MODEL_BCF2000: u8 = 0x14;

impl Bcf2000Map {
    /// De BCL-tekst (Behringer-presettaal) die deze indeling op het paneel zet en
    /// bewaart onder preset `store` (1–32). Knoppen zijn drukknoppen: 127 bij
    /// indrukken, 0 bij loslaten. Zo maakt het niet uit hoe de preset eerst stond.
    pub fn bcl_preset(&self, store: u8) -> Vec<String> {
        let ch = (self.channel & 0x0f) + 1;
        let mut l: Vec<String> = vec!["$rev F1".into(), "$preset".into()];
        l.push("  .name 'Sterklicht'".into());
        l.push("  .init".into());
        for i in 0..8u8 {
            l.push(format!("$encoder {}", i + 1));
            l.push(format!("  .easypar CC {ch} {} 0 127 absolute", self.encoders + i));
            l.push("  .showvalue on".into());
            l.push("  .mode 1dot".into());
        }
        // Knoppen 1-8 = indrukken draaiknoppen, 33-40 bovenste rij, 41-48 onderste rij.
        for (first_button, first_cc) in
            [(1u8, self.encoder_push), (33, self.top_row), (41, self.bottom_row)]
        {
            for i in 0..8u8 {
                l.push(format!("$button {}", first_button + i));
                l.push(format!("  .easypar CC {ch} {} 127 0 toggleoff", first_cc + i));
                l.push("  .showvalue off".into());
            }
        }
        for i in 0..8u8 {
            l.push(format!("$fader {}", i + 1));
            l.push(format!("  .easypar CC {ch} {} 0 127 absolute", self.faders + i));
            l.push("  .showvalue on".into());
            l.push("  .motor on".into());
        }
        l.push(format!("$store {}", store.clamp(1, 32)));
        l.push("$end".into());
        l
    }

    /// Dezelfde preset als SysEx-berichten ("Send BCL message", commando 0x20),
    /// één bericht per regel, genummerd vanaf 0.
    pub fn bcl_sysex(&self, store: u8) -> Vec<Vec<u8>> {
        bcl_messages(&self.bcl_preset(store))
    }
}

/// Verpakt BCL-regels als SysEx voor de BCF2000 (apparaat-ID 7F = elk paneel).
pub fn bcl_messages(lines: &[String]) -> Vec<Vec<u8>> {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let mut m = vec![0xF0];
            m.extend_from_slice(&BEHRINGER);
            m.extend_from_slice(&[
                0x7F,
                MODEL_BCF2000,
                0x20,
                ((i >> 7) & 0x7f) as u8,
                (i & 0x7f) as u8,
            ]);
            m.extend(line.bytes().filter(|b| (0x20..0x80).contains(b)));
            m.push(0xF7);
            m
        })
        .collect()
}

/// Antwoord van de BCF2000 op een BCL-regel: (regelnummer, foutcode; 0 = goed).
pub fn bcl_reply(msg: &[u8]) -> Option<(usize, u8)> {
    match msg {
        [0xF0, 0x00, 0x20, 0x32, _, MODEL_BCF2000, 0x21, hi, lo, err, 0xF7] => {
            Some((((*hi as usize) << 7) | *lo as usize, *err))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faders_81_tot_88() {
        let m = Bcf2000Map::default();
        assert_eq!(m.decode(&[0xB0, 81, 127]), Some(ControlEvent::Fader { index: 0, level: 255 }));
        assert_eq!(m.decode(&[0xB0, 88, 0]), Some(ControlEvent::Fader { index: 7, level: 0 }));
        assert_eq!(m.decode(&[0xB0, 89, 10]), None);
    }

    #[test]
    fn knoppen_en_draaiknoppen() {
        let m = Bcf2000Map::default();
        assert_eq!(
            m.decode(&[0xB0, 65, 127]),
            Some(ControlEvent::Button { index: 0, pressed: true })
        );
        assert_eq!(
            m.decode(&[0xB0, 80, 0]),
            Some(ControlEvent::Button { index: 15, pressed: false })
        );
        assert_eq!(
            m.decode(&[0xB0, 33, 127]),
            Some(ControlEvent::Button { index: 16, pressed: true })
        );
        assert_eq!(m.decode(&[0xB0, 8, 64]), Some(ControlEvent::Encoder { index: 7, level: 129 }));
    }

    #[test]
    fn ander_kanaal_of_bericht_wordt_genegeerd() {
        let m = Bcf2000Map::default();
        assert_eq!(m.decode(&[0xB1, 81, 127]), None, "MIDI-kanaal 2");
        assert_eq!(m.decode(&[0x90, 60, 100]), None, "noot");
        assert_eq!(m.decode(&[0xF8]), None, "klok");
    }

    #[test]
    fn terugkoppeling_gebruikt_dezelfde_cc() {
        let m = Bcf2000Map::default();
        assert_eq!(m.encode(Feedback::Fader { index: 2, level: 255 }), Some([0xB0, 83, 127]));
        assert_eq!(m.encode(Feedback::Button { index: 9, lit: true }), Some([0xB0, 74, 127]));
        assert_eq!(m.encode(Feedback::Button { index: 17, lit: false }), Some([0xB0, 34, 0]));
        assert_eq!(m.encode(Feedback::Fader { index: 8, level: 1 }), None);
        assert_eq!(m.encode(Feedback::Button { index: 24, lit: true }), None);
    }

    #[test]
    fn alles_wat_binnenkomt_kan_terug() {
        let m = Bcf2000Map::default();
        for cc in 0..=127u8 {
            if let Some(ev) = m.decode(&[0xB0, cc, 127]) {
                let fb = match ev {
                    ControlEvent::Fader { index, level } => Feedback::Fader { index, level },
                    ControlEvent::Encoder { index, level } => Feedback::Encoder { index, level },
                    ControlEvent::Button { index, pressed } => {
                        Feedback::Button { index, lit: pressed }
                    }
                };
                assert_eq!(m.encode(fb), Some([0xB0, cc, 127]), "CC {cc}");
            }
        }
    }

    #[test]
    fn bcl_preset_zet_fabrieksindeling() {
        let m = Bcf2000Map::default();
        let l = m.bcl_preset(1);
        assert_eq!(l.first().map(String::as_str), Some("$rev F1"));
        assert!(l.contains(&"  .easypar CC 1 81 0 127 absolute".to_string()));
        assert!(l.contains(&"  .easypar CC 1 72 127 0 toggleoff".to_string()));
        assert!(l.contains(&"  .easypar CC 1 33 127 0 toggleoff".to_string()));
        assert_eq!(&l[l.len() - 2..], &["$store 1".to_string(), "$end".to_string()]);
        let sx = m.bcl_sysex(1);
        assert_eq!(sx.len(), l.len());
        assert_eq!(
            &sx[0],
            &[
                0xF0, 0, 0x20, 0x32, 0x7F, 0x14, 0x20, 0, 0, b'$', b'r', b'e', b'v', b' ', b'F',
                b'1', 0xF7
            ]
        );
        assert_eq!(&sx[130][7..9], &[1, 2], "regelnummer 130 = 1*128 + 2");
        assert!(sx.iter().all(|m| m[1..m.len() - 1].iter().all(|b| *b < 0x80)));
    }

    #[test]
    fn indeling_controleren() {
        assert_eq!(Bcf2000Map::default().check(), Ok(()));
        let bonne = Bcf2000Map {
            channel: 9,
            faders: 1,
            encoders: 41,
            encoder_push: 33,
            top_row: 21,
            bottom_row: 11,
        };
        assert_eq!(bonne.check(), Ok(()));
        assert_eq!(
            bonne.decode(&[0xB9, 1, 127]),
            Some(ControlEvent::Fader { index: 0, level: 255 })
        );
        assert_eq!(
            bonne.decode(&[0xB9, 21, 127]),
            Some(ControlEvent::Button { index: 0, pressed: true })
        );
        assert_eq!(
            bonne.decode(&[0xB9, 11, 0]),
            Some(ControlEvent::Button { index: 8, pressed: false })
        );
        assert!(Bcf2000Map { top_row: 5, ..bonne }.check().is_err());
        assert!(Bcf2000Map { faders: 121, ..bonne }.check().is_err());
        assert!(Bcf2000Map { channel: 16, ..bonne }.check().is_err());
    }

    #[test]
    fn bcl_antwoord_lezen() {
        assert_eq!(bcl_reply(&[0xF0, 0, 0x20, 0x32, 0, 0x14, 0x21, 1, 2, 0, 0xF7]), Some((130, 0)));
        assert_eq!(bcl_reply(&[0xB0, 81, 0]), None);
    }
}
