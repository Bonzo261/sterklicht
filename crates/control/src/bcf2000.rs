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
}
