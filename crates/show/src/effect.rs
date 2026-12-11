//! Effecten: een golf die over een rij lampen loopt.
//!
//! Elke lamp krijgt dezelfde beweging, maar een eindje later dan zijn buurman
//! (de *spreiding*). Het effect draait om de basiswaarde uit de cue of de
//! programmer: een puls op een lamp van 60% zakt rond 60%. Staat de lamp op 0,
//! dan nemen intensiteitseffecten vol als bovenkant, zodat een looplicht op
//! lampen die uit staan gewoon zichtbaar is.
//!
//! Dit bestand rekent alleen: de tijd (fase) houdt de lichttafel zelf bij, zodat
//! een andere snelheid niet tot een sprong leidt.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::file::Show;
use crate::fixture::{Attribute, FULL};
use crate::values::Levels;

/// De vorm van de beweging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    /// Zacht op en neer (puls, ademen).
    Sine,
    /// Langzaam aan, dan ineens uit.
    Ramp,
    /// Ineens aan, dan langzaam uit.
    RampDown,
    /// Aan/uit, helft van de tijd.
    Square,
    /// Eén lamp (of groepje) tegelijk aan: looplicht.
    Chase,
    /// Onregelmatig, per lamp anders: vuur, kaarslicht.
    Flicker,
    /// Korte harde flitsen op willekeurige momenten: onweer.
    Lightning,
}

/// In welke volgorde de golf over de lampen loopt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// Zoals de lampen gekozen zijn.
    #[default]
    Selection,
    /// Andersom.
    Reverse,
    /// Van links naar rechts op het toneel (zoals het publiek kijkt).
    LeftRight,
    RightLeft,
    /// Van de zijkanten naar het midden.
    OutsideIn,
    InsideOut,
}

/// Een effect op een rij lampen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    /// De lampen, in de volgorde van kiezen.
    pub fixtures: Vec<u32>,
    pub attribute: Attribute,
    pub wave: Wave,
    /// Rondjes per minuut.
    pub bpm: f64,
    /// Uitslag, 0..=100 %.
    pub size: f64,
    /// Hoeveel de lampen op elkaar achterlopen, 0..=100 %.
    pub spread: f64,
    #[serde(default)]
    pub order: Order,
    /// Om de zoveel lampen samen (0 of 1 = elke lamp los).
    #[serde(default)]
    pub groups: u32,
    /// Aanzwellen en wegzakken bij starten en stoppen, in seconden.
    #[serde(default = "default_fade")]
    pub fade: f64,
}

fn default_fade() -> f64 {
    1.0
}

pub const MIN_BPM: f64 = 1.0;
pub const MAX_BPM: f64 = 600.0;

impl Effect {
    /// Een effect met gewone beginwaarden.
    pub fn new(id: u32, fixtures: Vec<u32>, wave: Wave) -> Effect {
        let (bpm, size, spread) = match wave {
            Wave::Sine => (20.0, 60.0, 100.0),
            Wave::Chase => (60.0, 100.0, 100.0),
            Wave::Flicker => (120.0, 50.0, 100.0),
            Wave::Lightning => (6.0, 100.0, 0.0),
            Wave::Square => (60.0, 100.0, 100.0),
            Wave::Ramp | Wave::RampDown => (30.0, 100.0, 100.0),
        };
        Effect {
            id,
            name: wave.label().into(),
            fixtures,
            attribute: Attribute::Dimmer,
            wave,
            bpm,
            size,
            spread,
            order: Order::Selection,
            groups: 0,
            fade: default_fade(),
        }
    }

    /// Waarden binnen de grenzen houden.
    pub fn clamp(&mut self) {
        self.bpm = if self.bpm.is_finite() { self.bpm.clamp(MIN_BPM, MAX_BPM) } else { 60.0 };
        self.size = if self.size.is_finite() { self.size.clamp(0.0, 100.0) } else { 100.0 };
        self.spread = if self.spread.is_finite() { self.spread.clamp(0.0, 100.0) } else { 0.0 };
        self.fade = if self.fade.is_finite() { self.fade.clamp(0.0, 30.0) } else { 0.0 };
        self.groups = self.groups.min(64);
        let mut seen = Vec::new();
        self.fixtures.retain(|f| {
            let new = !seen.contains(f);
            seen.push(*f);
            new
        });
    }

    /// Per lamp: hoeveel later hij is dan de eerste (0..1 van een rondje),
    /// en het aantal "plekken" in de rij (voor het looplicht).
    fn offsets(&self, show: &Show) -> (BTreeMap<u32, f64>, usize) {
        let ordered = self.ordered(show);
        let n = ordered.len();
        let slots = if self.groups > 1 { (self.groups as usize).min(n.max(1)) } else { n };
        let mut out = BTreeMap::new();
        for (f, pos) in ordered {
            let slot =
                if self.groups > 1 { (pos.round() as usize) % slots } else { pos.round() as usize };
            let slot = slot as f64;
            let off = if slots > 0 { self.spread / 100.0 * slot / slots as f64 } else { 0.0 };
            out.insert(f, off);
        }
        (out, slots.max(1))
    }

    /// De lampen met hun plek in de rij (0, 1, 2 …; gelijke plekken mogen).
    fn ordered(&self, show: &Show) -> Vec<(u32, f64)> {
        let list: Vec<u32> = self.fixtures.clone();
        let n = list.len();
        let by_index = |rev: bool| -> Vec<(u32, f64)> {
            list.iter()
                .enumerate()
                .map(|(i, f)| (*f, if rev { (n - 1 - i) as f64 } else { i as f64 }))
                .collect()
        };
        let stage = &show.stage;
        // Sorteersleutel per lamp; lampen zonder plek komen achteraan op volgorde.
        let keyed = |key: &dyn Fn(f32) -> f32| -> Vec<(u32, f64)> {
            let mut v: Vec<(usize, u32, Option<f32>)> = list
                .iter()
                .enumerate()
                .map(|(i, f)| (i, *f, stage.places.get(f).map(|p| key(p.x))))
                .collect();
            v.sort_by(|a, b| match (a.2, b.2) {
                (Some(x), Some(y)) => x.total_cmp(&y).then(a.0.cmp(&b.0)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.0.cmp(&b.0),
            });
            // Lampen op (bijna) dezelfde plek doen hetzelfde.
            let mut out = Vec::new();
            let mut pos = 0.0;
            let mut last: Option<f32> = None;
            for (k, (_, f, x)) in v.iter().enumerate() {
                if k > 0 {
                    let same = matches!((last, x), (Some(a), Some(b)) if (a - b).abs() < 0.05);
                    if !same {
                        pos += 1.0;
                    }
                }
                last = *x;
                out.push((*f, pos));
            }
            out
        };
        let centre = stage.width / 2.0;
        match self.order {
            Order::Selection => by_index(false),
            Order::Reverse => by_index(true),
            Order::LeftRight => keyed(&|x| x),
            Order::RightLeft => keyed(&|x| -x),
            Order::OutsideIn => keyed(&|x| -(x - centre).abs()),
            Order::InsideOut => keyed(&|x| (x - centre).abs()),
        }
    }
}

impl Wave {
    pub fn label(self) -> &'static str {
        match self {
            Wave::Sine => "Puls",
            Wave::Ramp => "Zaagtand",
            Wave::RampDown => "Zaagtand omlaag",
            Wave::Square => "Knipper",
            Wave::Chase => "Looplicht",
            Wave::Flicker => "Flikker",
            Wave::Lightning => "Bliksem",
        }
    }

    /// De golf op fase `p` (0..1), als 0..=1. `slots` is het aantal plekken in
    /// de rij (looplicht: één plek tegelijk aan). `seed` maakt willekeurige
    /// golven per lamp anders; `cycle` is het hoeveelste rondje.
    pub fn value(self, p: f64, slots: usize, seed: u64, cycle: i64) -> f64 {
        let p = p.rem_euclid(1.0);
        match self {
            Wave::Sine => 0.5 - 0.5 * (std::f64::consts::TAU * p).cos(),
            Wave::Ramp => p,
            Wave::RampDown => 1.0 - p,
            Wave::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Wave::Chase => {
                if p < 1.0 / slots.max(1) as f64 {
                    1.0
                } else {
                    0.0
                }
            }
            Wave::Flicker => {
                // Vloeiende ruis: 8 willekeurige punten per rondje, glad verbonden.
                let t = p * 8.0;
                let i = t.floor();
                let f = t - i;
                let k = cycle.wrapping_mul(8).wrapping_add(i as i64);
                let a = noise(seed, k);
                let b = noise(seed, k.wrapping_add(1));
                let s = f * f * (3.0 - 2.0 * f);
                a + (b - a) * s
            }
            Wave::Lightning => {
                // Per rondje een kans van 1 op 2 op een flits, op een willekeurig
                // moment, met soms een naflits.
                if noise(seed, cycle * 3) > 0.5 {
                    return 0.0;
                }
                let at = noise(seed, cycle * 3 + 1) * 0.7;
                let d = p - at;
                if (0.0..0.03).contains(&d) {
                    1.0
                } else if (0.06..0.08).contains(&d) && noise(seed, cycle * 3 + 2) < 0.6 {
                    0.7
                } else {
                    0.0
                }
            }
        }
    }

    /// Lopen de lampen standaard los van elkaar (willekeurig per lamp)?
    pub fn random(self) -> bool {
        matches!(self, Wave::Flicker | Wave::Lightning)
    }
}

/// Willekeurig getal 0..1, steeds hetzelfde voor dezelfde invoer.
fn noise(seed: u64, k: i64) -> f64 {
    let mut z = seed ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Een lopend effect: het effect, hoe ver het is (in rondjes) en hoe sterk
/// het nu meedoet (0..=1, voor aanzwellen en wegzakken).
#[derive(Debug, Clone, PartialEq)]
pub struct Running<'a> {
    pub effect: &'a Effect,
    pub phase: f64,
    pub amount: f64,
}

/// Zet de effecten over de uitvoer. Lampen die het attribuut niet hebben,
/// slaat hij over.
pub fn apply(show: &Show, out: &mut Levels, running: &[Running]) {
    for r in running {
        let e = r.effect;
        if r.amount <= 0.0 || e.size <= 0.0 {
            continue;
        }
        let (offsets, slots) = e.offsets(show);
        for (f, off) in offsets {
            let Some(patched) = show.patch.get(f) else { continue };
            if !patched.mode.controls().contains(&e.attribute) {
                continue;
            }
            let p = r.phase - off;
            let cycle = p.floor() as i64;
            let seed = if e.wave.random() { f as u64 * 7919 + e.id as u64 } else { e.id as u64 };
            let w = e.wave.value(p, slots, seed, cycle);
            let attrs = out.entry(f).or_default();
            let base = attrs.get(&e.attribute).copied();
            let v = intensity(base, w, e.size / 100.0 * r.amount);
            attrs.insert(e.attribute.clone(), v);
        }
    }
}

/// Intensiteit. Met een basiswaarde zakt de golf daar `depth` (0..=1) onder;
/// zonder (of op 0) gaat hij van 0 tot `depth` × vol.
fn intensity(base: Option<u16>, w: f64, depth: f64) -> u16 {
    let depth = depth.clamp(0.0, 1.0);
    let w = w.clamp(0.0, 1.0);
    let v = match base {
        Some(b) if b > 0 => b as f64 * (1.0 - depth * (1.0 - w)),
        _ => FULL as f64 * depth * w,
    };
    v.round().clamp(0.0, FULL as f64) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programmer::tests::test_show;

    fn run(e: &Effect, phase: f64) -> Levels {
        let show = test_show();
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: e, phase, amount: 1.0 }]);
        out
    }

    fn dim(l: &Levels, f: u32) -> u16 {
        l[&f][&Attribute::Dimmer]
    }

    #[test]
    fn golfvormen() {
        assert_eq!(Wave::Sine.value(0.0, 1, 0, 0), 0.0);
        assert!((Wave::Sine.value(0.5, 1, 0, 0) - 1.0).abs() < 1e-9);
        assert!((Wave::Sine.value(1.25, 1, 0, 0) - 0.5).abs() < 1e-9);
        assert_eq!(Wave::Square.value(0.2, 1, 0, 0), 1.0);
        assert_eq!(Wave::Square.value(0.7, 1, 0, 0), 0.0);
        assert_eq!(Wave::Chase.value(0.2, 4, 0, 0), 1.0);
        assert_eq!(Wave::Chase.value(0.3, 4, 0, 0), 0.0);
        for k in 0..200 {
            let v = Wave::Flicker.value(k as f64 / 37.0, 1, 5, k / 37);
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn looplicht_loopt_door_de_rij() {
        let e = Effect::new(1, vec![1, 2, 3, 4], Wave::Chase);
        // Kwart rondje verder = volgende lamp.
        for step in 0..4 {
            let l = run(&e, step as f64 * 0.25 + 0.01);
            for (i, f) in [1u32, 2, 3, 4].iter().enumerate() {
                let on = dim(&l, *f) == FULL;
                assert_eq!(on, i == step, "stap {step}, lamp {f}");
            }
        }
    }

    #[test]
    fn spreiding_nul_is_allemaal_tegelijk() {
        let mut e = Effect::new(1, vec![1, 2, 3], Wave::Sine);
        e.spread = 0.0;
        e.size = 100.0;
        let l = run(&e, 0.3);
        assert_eq!(dim(&l, 1), dim(&l, 2));
        assert_eq!(dim(&l, 2), dim(&l, 3));
    }

    #[test]
    fn puls_draait_om_de_basiswaarde() {
        let show = test_show();
        let mut e = Effect::new(1, vec![1], Wave::Sine);
        e.size = 50.0;
        let base = crate::values::from_percent(60.0);
        let mut out = Levels::new();
        out.entry(1).or_default().insert(Attribute::Dimmer, base);
        let mut low = out.clone();
        apply(&show, &mut low, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        let mut high = out.clone();
        apply(&show, &mut high, &[Running { effect: &e, phase: 0.5, amount: 1.0 }]);
        assert_eq!(dim(&high, 1), base, "bovenkant = basiswaarde");
        assert_eq!(crate::values::to_percent(dim(&low, 1)), 30, "50% eronder");
    }

    #[test]
    fn half_aangezwollen_is_half_zo_groot() {
        let mut e = Effect::new(1, vec![1], Wave::Square);
        e.size = 100.0;
        let show = test_show();
        let mut out = Levels::new();
        out.entry(1).or_default().insert(Attribute::Dimmer, FULL);
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.75, amount: 0.5 }]);
        assert_eq!(crate::values::to_percent(dim(&out, 1)), 50);
    }

    #[test]
    fn om_de_twee_lampen_samen() {
        let mut e = Effect::new(1, vec![1, 2, 3, 4], Wave::Chase);
        e.groups = 2;
        let l = run(&e, 0.1);
        assert_eq!(dim(&l, 1), FULL);
        assert_eq!(dim(&l, 3), FULL);
        assert_eq!(dim(&l, 2), 0);
        assert_eq!(dim(&l, 4), 0);
    }

    #[test]
    fn volgorde_op_het_toneel() {
        let mut show = test_show();
        for (f, x) in [(1u32, 6.0f32), (2, 2.0), (3, 4.0)] {
            show.stage
                .places
                .insert(f, crate::stage::Place { x, y: 1.0, height: 5.0, rotation: 0.0, on: None });
        }
        let mut e = Effect::new(1, vec![1, 2, 3], Wave::Chase);
        e.order = Order::LeftRight;
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.05, amount: 1.0 }]);
        assert_eq!(dim(&out, 2), FULL, "lamp 2 staat het meest links");
        assert_eq!(dim(&out, 1), 0);
    }

    #[test]
    fn lamp_zonder_dimmer_overgeslagen() {
        let show = test_show();
        let mut e = Effect::new(1, vec![999], Wave::Chase);
        e.clamp();
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        assert!(out.is_empty());
    }

    #[test]
    fn grenzen() {
        let mut e = Effect::new(1, vec![1, 1, 2], Wave::Sine);
        e.bpm = f64::NAN;
        e.size = 500.0;
        e.clamp();
        assert_eq!(e.fixtures, [1, 2]);
        assert_eq!(e.bpm, 60.0);
        assert_eq!(e.size, 100.0);
    }
}
