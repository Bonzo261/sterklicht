//! Virtuele tape onder de faders van het paneel op de tablet.
//!
//! Een stuk tape zit op een of meer faders naast elkaar. Je schrijft erop met
//! je vinger (lijnen) of typt per fader een tekst. De tape hoort bij de plek op
//! het paneel, niet bij de submaster: net als echte tape blijft hij zitten als
//! er iets anders op de fader komt.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

/// Fadernummer van de grandmaster.
pub const GRANDMASTER: u32 = 0;
/// Hoogste fader waar tape op kan.
const MAX_FADER: u32 = 99;
/// Zoveel faders kan één stuk hooguit beslaan (één bladzijde van het paneel).
const MAX_SPAN: u32 = 8;
/// Langste getypte tekst per fader.
const MAX_TEXT: usize = 24;
/// Meer punten dan dit past niet op een stuk; houdt het showbestand klein.
const MAX_POINTS: usize = 6000;
/// Breedte van één fader en hoogte van de tape in de eenheden van [`Stroke`].
pub const UNIT: u16 = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TapeColor {
    #[default]
    White,
    Yellow,
    Red,
    Green,
    Blue,
}

/// Kleur van de stift.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    #[default]
    Black,
    Red,
    Blue,
    White,
}

/// Eén haal met de stift: x, y, x, y, … Een fader is [`UNIT`] breed, de tape
/// [`UNIT`] hoog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    #[serde(default)]
    pub ink: Ink,
    pub points: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tape {
    /// Eerste en laatste fader ([`GRANDMASTER`] alleen los).
    pub from: u32,
    pub to: u32,
    #[serde(default)]
    pub color: TapeColor,
    /// Stift van de getypte tekst.
    #[serde(default)]
    pub ink: Ink,
    /// Getypte tekst per fader, vanaf `from`; leeg = niets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Stroke>,
}

/// Alle tape van een show, op volgorde van fader.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tapes(Vec<Tape>);

impl Tapes {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Het stuk dat op fader `from` begint.
    pub fn get(&self, from: u32) -> Option<&Tape> {
        self.0.iter().find(|t| t.from == from)
    }

    /// Plakt een stuk, of vervangt het stuk dat op dezelfde fader begint.
    pub fn store(&mut self, mut tape: Tape) -> Result<(), String> {
        let (from, to) = (tape.from, tape.to);
        let range_ok = if from == GRANDMASTER {
            to == GRANDMASTER
        } else {
            from <= to && to <= MAX_FADER && to - from < MAX_SPAN
        };
        if !range_ok {
            return Err(tr(
                "de tape past niet op deze faders",
                "the tape does not fit these faders",
            )
            .into());
        }
        if self.0.iter().any(|t| t.from != from && t.from <= to && from <= t.to) {
            return Err(tr(
                "hier zit al een ander stuk tape",
                "there is already another piece of tape here",
            )
            .into());
        }
        tape.texts.truncate((to - from + 1) as usize);
        for text in &mut tape.texts {
            *text = text.trim().chars().take(MAX_TEXT).collect();
        }
        while tape.texts.last().is_some_and(|t| t.is_empty()) {
            tape.texts.pop();
        }
        let width = (to - from + 1) as u16 * UNIT;
        tape.strokes.retain_mut(|s| {
            s.points.truncate(s.points.len() / 2 * 2);
            for (i, p) in s.points.iter_mut().enumerate() {
                *p = (*p).min(if i % 2 == 0 { width } else { UNIT });
            }
            !s.points.is_empty()
        });
        if tape.strokes.iter().map(|s| s.points.len() / 2).sum::<usize>() > MAX_POINTS {
            return Err(tr(
                "de tape is vol; veeg iets uit of plak een nieuw stuk",
                "the tape is full; erase something or stick a new piece",
            )
            .into());
        }
        self.0.retain(|t| t.from != from);
        self.0.push(tape);
        self.0.sort_by_key(|t| t.from);
        Ok(())
    }

    /// Trekt het stuk los dat op fader `from` begint.
    pub fn remove(&mut self, from: u32) -> Result<(), String> {
        let before = self.0.len();
        self.0.retain(|t| t.from != from);
        if self.0.len() == before {
            return Err(tr("hier zit geen tape", "there is no tape here").into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tape(from: u32, to: u32) -> Tape {
        Tape {
            from,
            to,
            color: TapeColor::Yellow,
            ink: Ink::Black,
            texts: Vec::new(),
            strokes: Vec::new(),
        }
    }

    #[test]
    fn plakken_en_lostrekken() {
        let mut t = Tapes::default();
        t.store(tape(6, 8)).unwrap();
        t.store(tape(1, 5)).unwrap();
        t.store(tape(0, 0)).unwrap();
        assert!(t.store(tape(3, 4)).is_err(), "daar zit al tape");
        assert!(t.store(tape(1, 6)).is_err(), "langer maken over een ander stuk");
        t.store(tape(1, 2)).unwrap();
        assert_eq!(t.get(1).unwrap().to, 2);
        t.remove(6).unwrap();
        assert!(t.remove(6).is_err());
        for (a, b) in [(0, 1), (5, 4), (92, 100), (10, 18)] {
            assert!(t.store(tape(a, b)).is_err(), "{a}-{b}");
        }
        let text = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Tapes>(&text).unwrap(), t);
    }

    #[test]
    fn schrijven_blijft_op_de_tape() {
        let mut t = Tapes::default();
        let mut a = tape(2, 3);
        a.texts = vec![" Sax ".into(), "  ".into(), "weg".into()];
        a.strokes = vec![
            Stroke { ink: Ink::Red, points: vec![100, 200, 9000, 9000, 5] },
            Stroke { ink: Ink::Red, points: vec![7] },
        ];
        t.store(a.clone()).unwrap();
        let got = t.get(2).unwrap();
        assert_eq!(got.texts, ["Sax"]);
        assert_eq!(got.strokes.len(), 1);
        assert_eq!(got.strokes[0].points, [100, 200, 2000, 1000]);
        a.strokes = vec![Stroke { ink: Ink::Red, points: vec![1; MAX_POINTS * 2 + 2] }];
        assert!(t.store(a).is_err());
    }
}
