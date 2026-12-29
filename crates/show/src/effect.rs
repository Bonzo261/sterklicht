//! Effecten: een golf die over een rij lampen loopt, op intensiteit, kleur,
//! positie of zoom/iris.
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
use std::sync::Arc;

use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

use crate::file::Show;
use crate::fixture::{Attribute, FULL};
use crate::media::Media;
use crate::values::{align_pixels, has_pixels, level_of, put, set, Levels, Values};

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

/// Een kleur (0..=255 per kanaal).
pub type Rgb = [u8; 3];

/// Wat een effect doet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    /// Een golf op één waarde: intensiteit, zoom of iris.
    Level { attribute: Attribute, wave: Wave },
    /// Kleur draait door het spectrum.
    Rainbow,
    /// Kleuren na elkaar: springen (`smooth` uit) of vloeiend overgaan.
    Colors { colors: Vec<Rgb>, smooth: bool },
    /// Moving heads draaien rondjes om hun positie.
    Circle,
    /// Liggende acht.
    Eight,
    /// Heen en weer op pan.
    PanSwing,
    /// Heen en weer op tilt.
    TiltSwing,
    /// Stappen-chase: vaste standen na elkaar, één stap per tel.
    Steps {
        steps: Vec<Step>,
        #[serde(default)]
        mode: StepMode,
        /// Eén keer doorlopen en dan op de laatste stap blijven.
        #[serde(default)]
        once: bool,
        /// Overvloeien naar de volgende stap, in % van de staptijd.
        #[serde(default)]
        crossfade: f64,
    },
    /// Een foto, GIF of video over de lampen: elke lamp (of pixel) krijgt de kleur
    /// van het beeld op zijn plek op het toneel.
    Media {
        /// Id van het beeld in de show.
        media: u32,
        #[serde(default)]
        area: Area,
        #[serde(default)]
        view: View,
        #[serde(default)]
        motion: Motion,
        /// Eén keer afspelen en dan op het laatste beeld blijven.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once: bool,
    },
}

/// Waar het beeld overheen ligt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    /// Precies om de lampen van het effect.
    #[default]
    Lamps,
    /// Over het hele toneel.
    Stage,
}

/// Van welke kant het beeld op de lampen kijkt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// Bovenaanzicht: de bovenkant van het beeld is achter op het toneel.
    #[default]
    Top,
    /// Vanuit de zaal: de bovenkant van het beeld is hoog.
    Front,
}

/// Hoe het beeld over de lampen schuift, één keer rond per rondje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Still,
    Left,
    Right,
    Up,
    Down,
}

/// Eén stand in een stappen-chase. Waarden kunnen naar een preset verwijzen:
/// pas je de preset aan, dan verandert de chase mee.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Step {
    #[serde(deserialize_with = "values_any_key")]
    pub values: Values,
}

/// Lampnummers als sleutel: binnen een getagd enum geeft serde_json ze als
/// tekst door ("1"), dus zowel tekst als getal accepteren.
fn values_any_key<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Values, D::Error> {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Key(u32);
    impl<'de> Deserialize<'de> for Key {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl serde::de::Visitor<'_> for V {
                type Value = Key;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str(tr("een lampnummer", "a fixture number"))
                }
                fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Key, E> {
                    u32::try_from(v).map(Key).map_err(E::custom)
                }
                fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Key, E> {
                    v.parse().map(Key).map_err(E::custom)
                }
            }
            d.deserialize_any(V)
        }
    }
    let m = BTreeMap::<Key, BTreeMap<Attribute, crate::values::Value>>::deserialize(d)?;
    Ok(m.into_iter().map(|(k, v)| (k.0, v)).collect())
}

/// In welke volgorde de stappen komen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepMode {
    #[default]
    Forward,
    Backward,
    /// Heen en terug.
    Bounce,
    Random,
}

impl StepMode {
    /// Welke stap er op tel `k` is (bij `n` stappen). Bij `once` blijft de
    /// chase na één keer op zijn laatste stap staan.
    pub fn index(self, k: i64, n: usize, once: bool, seed: u64) -> usize {
        if n <= 1 {
            return 0;
        }
        let n_i = n as i64;
        let k = k.max(0);
        match self {
            StepMode::Forward => (if once { k.min(n_i - 1) } else { k % n_i }) as usize,
            StepMode::Backward => (n_i - 1 - if once { k.min(n_i - 1) } else { k % n_i }) as usize,
            StepMode::Bounce => {
                let period = 2 * n_i - 2;
                let m = if once { k.min(period) } else { k % period };
                (if m < n_i { m } else { period - m }) as usize
            }
            StepMode::Random => {
                // Elke ronde alle stappen in een willekeurige volgorde; nooit twee
                // keer dezelfde stap achter elkaar (ook niet over de rondegrens).
                if n == 2 {
                    return (k % 2) as usize;
                }
                let k = if once { k.min(n_i - 1) } else { k };
                let perm = |r: i64| -> Vec<usize> {
                    let mut v: Vec<usize> = (0..n).collect();
                    for i in (1..n).rev() {
                        let j =
                            (noise(seed, r * 1000 + i as i64) * (i + 1) as f64) as usize % (i + 1);
                        v.swap(i, j);
                    }
                    v
                };
                let r = k / n_i;
                let mut here = perm(r);
                if r > 0 && here[0] == perm(r - 1)[n - 1] {
                    here.swap(0, 1);
                }
                here[(k % n_i) as usize]
            }
        }
    }
}

/// De kant-en-klare effecten in het menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Pulse,
    Chase,
    Strobe,
    Hit,
    Flicker,
    Lightning,
    Ramp,
    Rainbow,
    ColorSwitch,
    ColorWave,
    Circle,
    Eight,
    PanSwing,
    TiltSwing,
    ZoomPulse,
    IrisPulse,
    Steps,
}

/// Uiterste uitslag van een positie-effect op grootte 100%: een kwart van
/// het bereik, zodat een moving head niet ineens het publiek in zwaait.
pub const POSITION_LIMIT: f64 = 0.25;

/// Meeste stappen in een chase.
pub const MAX_STEPS: usize = 64;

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
    pub kind: Kind,
    /// Rondjes per minuut.
    pub bpm: f64,
    /// Op de maat van de muziek: zoveel tellen duurt een rondje (bij een
    /// stappen-chase: een stap). Dan telt `bpm` niet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beats: Option<f64>,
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
    /// Lampen met pixels als één lamp behandelen. Anders loopt een effect op
    /// kleur of intensiteit over de pixels.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

/// Een plek in de rij van een effect: een lamp, of één pixel daarvan (vanaf 1).
type Spot = (u32, Option<u16>);

fn default_fade() -> f64 {
    1.0
}

pub const MIN_BPM: f64 = 1.0;
pub const MAX_BPM: f64 = 600.0;
/// Een video van tien minuten, op een kwart van zijn snelheid.
pub const MIN_BPM_MEDIA: f64 = 0.025;
/// Zoveel tellen mag een rondje duren.
pub const MIN_BEATS: f64 = 0.25;
pub const MAX_BEATS: f64 = 64.0;

impl Effect {
    /// Een kant-en-klaar effect met gewone beginwaarden.
    pub fn new(id: u32, fixtures: Vec<u32>, preset: Preset) -> Effect {
        let level = |attribute: Attribute, wave: Wave| Kind::Level { attribute, wave };
        let (kind, bpm, size, spread) = match preset {
            Preset::Pulse => (level(Attribute::Dimmer, Wave::Sine), 20.0, 60.0, 100.0),
            Preset::Chase => (level(Attribute::Dimmer, Wave::Chase), 60.0, 100.0, 100.0),
            Preset::Strobe => (level(Attribute::Dimmer, Wave::Square), 60.0, 100.0, 100.0),
            Preset::Hit => (level(Attribute::Dimmer, Wave::RampDown), 120.0, 100.0, 0.0),
            Preset::Flicker => (level(Attribute::Dimmer, Wave::Flicker), 120.0, 50.0, 100.0),
            Preset::Lightning => (level(Attribute::Dimmer, Wave::Lightning), 6.0, 100.0, 0.0),
            Preset::Ramp => (level(Attribute::Dimmer, Wave::Ramp), 30.0, 100.0, 100.0),
            Preset::Rainbow => (Kind::Rainbow, 6.0, 100.0, 100.0),
            Preset::ColorSwitch => (
                Kind::Colors { colors: vec![[255, 0, 0], [0, 64, 255]], smooth: false },
                30.0,
                100.0,
                0.0,
            ),
            Preset::ColorWave => (
                Kind::Colors { colors: vec![[0, 40, 255], [150, 0, 255]], smooth: true },
                6.0,
                100.0,
                100.0,
            ),
            Preset::Circle => (Kind::Circle, 15.0, 40.0, 0.0),
            Preset::Eight => (Kind::Eight, 10.0, 40.0, 0.0),
            Preset::PanSwing => (Kind::PanSwing, 10.0, 60.0, 0.0),
            Preset::TiltSwing => (Kind::TiltSwing, 10.0, 60.0, 0.0),
            Preset::ZoomPulse => (level(Attribute::Zoom, Wave::Sine), 30.0, 60.0, 0.0),
            Preset::IrisPulse => (level(Attribute::Iris, Wave::Sine), 30.0, 60.0, 0.0),
            Preset::Steps => (
                Kind::Steps {
                    steps: Vec::new(),
                    mode: StepMode::Forward,
                    once: false,
                    crossfade: 0.0,
                },
                60.0,
                100.0,
                0.0,
            ),
        };
        Effect {
            id,
            name: preset.label().into(),
            fixtures,
            kind,
            bpm,
            beats: None,
            size,
            spread,
            order: Order::Selection,
            groups: 0,
            fade: default_fade(),
            whole: false,
        }
    }

    /// Een foto, GIF of video. Bewegend beeld speelt op zijn eigen snelheid.
    pub fn with_media(id: u32, fixtures: Vec<u32>, media: &Media) -> Effect {
        let moving = media.frames.count() > 1;
        Effect {
            name: media.name.clone(),
            kind: Kind::Media {
                media: media.id,
                area: Area::Lamps,
                view: View::Top,
                motion: Motion::Still,
                once: false,
            },
            bpm: if moving { 60.0 / media.frames.seconds() } else { 6.0 },
            size: 100.0,
            ..Effect::new(id, fixtures, Preset::Rainbow)
        }
    }

    /// Kan dit effect over losse pixels lopen (kleur en intensiteit)?
    fn on_pixels(&self) -> bool {
        !self.whole
            && match &self.kind {
                Kind::Level { attribute, .. } => *attribute == Attribute::Dimmer,
                Kind::Rainbow | Kind::Colors { .. } | Kind::Media { .. } => true,
                _ => false,
            }
    }

    /// Met welke attributen een lamp mee kan doen.
    fn fits(&self, controls: &[Attribute]) -> bool {
        let has = |a: Attribute| controls.contains(&a);
        match &self.kind {
            Kind::Level { attribute, .. } => controls.contains(attribute),
            Kind::Rainbow | Kind::Colors { .. } | Kind::Media { .. } => {
                (has(Attribute::Red) && has(Attribute::Green) && has(Attribute::Blue))
                    || (has(Attribute::Cyan) && has(Attribute::Magenta) && has(Attribute::Yellow))
            }
            Kind::Circle | Kind::Eight => has(Attribute::Pan) && has(Attribute::Tilt),
            Kind::PanSwing => has(Attribute::Pan),
            Kind::TiltSwing => has(Attribute::Tilt),
            Kind::Steps { .. } => true,
        }
    }

    /// Stopt dit effect na één keer?
    pub fn once(&self) -> bool {
        matches!(self.kind, Kind::Steps { once: true, .. } | Kind::Media { once: true, .. })
    }

    /// Waar het rondje begint op een tel: een puls is op de tel op zijn felst.
    pub fn beat_offset(&self) -> f64 {
        match self.kind {
            Kind::Level { wave: Wave::Sine, .. } => 0.5,
            _ => 0.0,
        }
    }

    /// Waarden binnen de grenzen houden.
    pub fn clamp(&mut self) {
        let slowest = if matches!(self.kind, Kind::Media { .. }) { MIN_BPM_MEDIA } else { MIN_BPM };
        self.bpm = if self.bpm.is_finite() { self.bpm.clamp(slowest, MAX_BPM) } else { 60.0 };
        self.beats = self.beats.filter(|b| b.is_finite()).map(|b| b.clamp(MIN_BEATS, MAX_BEATS));
        self.size = if self.size.is_finite() { self.size.clamp(0.0, 100.0) } else { 100.0 };
        self.spread = if self.spread.is_finite() { self.spread.clamp(0.0, 100.0) } else { 0.0 };
        self.fade = if self.fade.is_finite() { self.fade.clamp(0.0, 30.0) } else { 0.0 };
        self.groups = self.groups.min(64);
        if let Kind::Colors { colors, .. } = &mut self.kind {
            colors.truncate(8);
            if colors.is_empty() {
                colors.push([255, 255, 255]);
            }
        }
        if let Kind::Steps { steps, crossfade, .. } = &mut self.kind {
            steps.truncate(MAX_STEPS);
            *crossfade = if crossfade.is_finite() { crossfade.clamp(0.0, 100.0) } else { 0.0 };
            // Alleen lampen van het effect.
            for st in steps.iter_mut() {
                st.values.retain(|f, _| self.fixtures.contains(f));
            }
        }
        let mut seen = Vec::new();
        self.fixtures.retain(|f| {
            let new = !seen.contains(f);
            seen.push(*f);
            new
        });
    }

    /// Per lamp: hoeveel later hij is dan de eerste (0..1 van een rondje),
    /// en het aantal "plekken" in de rij (voor het looplicht).
    fn offsets(&self, show: &Show) -> (BTreeMap<Spot, f64>, usize) {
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
    fn ordered(&self, show: &Show) -> Vec<(Spot, f64)> {
        // De x op het toneel per plek (alleen nodig bij een volgorde op het toneel).
        let stage = &show.stage;
        let by_x = !matches!(self.order, Order::Selection | Order::Reverse);
        let mut list: Vec<Spot> = Vec::new();
        let mut xs: Vec<Option<f32>> = Vec::new();
        for f in &self.fixtures {
            let place = stage.places.get(f);
            let mode = if self.on_pixels() { show.patch.get(*f).map(|r| r.mode) } else { None };
            match mode.map_or(0, |m| m.pixel_count()) {
                0 => {
                    list.push((*f, None));
                    xs.push(place.map(|p| p.x));
                }
                n => {
                    list.extend((1..=n).map(|i| (*f, Some(i))));
                    if by_x {
                        let offsets = mode.map(|m| m.pixel_offsets()).unwrap_or_default();
                        xs.extend(offsets.iter().map(|o| place.map(|p| p.at_offset(*o).0)));
                    }
                }
            }
        }
        let n = list.len();
        let by_index = |rev: bool| -> Vec<(Spot, f64)> {
            list.iter()
                .enumerate()
                .map(|(i, f)| (*f, if rev { (n - 1 - i) as f64 } else { i as f64 }))
                .collect()
        };
        // Sorteersleutel per lamp; lampen zonder plek komen achteraan op volgorde.
        let keyed = |key: &dyn Fn(f32) -> f32| -> Vec<(Spot, f64)> {
            let mut v: Vec<(usize, Spot, Option<f32>)> =
                list.iter().enumerate().map(|(i, f)| (i, *f, xs[i].map(key))).collect();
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
            let mut last_pixel = false;
            for (k, (_, f, x)) in v.iter().enumerate() {
                // Pixels in een strip zitten vlak naast elkaar.
                let near = if last_pixel && f.1.is_some() { 0.001 } else { 0.05 };
                if k > 0 {
                    let same = matches!((last, x), (Some(a), Some(b)) if (a - b).abs() < near);
                    if !same {
                        pos += 1.0;
                    }
                }
                last = *x;
                last_pixel = f.1.is_some();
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
            Wave::Sine => tr("Puls", "Pulse"),
            Wave::Ramp => tr("Zaagtand", "Sawtooth"),
            Wave::RampDown => tr("Zaagtand omlaag", "Sawtooth down"),
            Wave::Square => tr("Knipper", "Strobe"),
            Wave::Chase => tr("Looplicht", "Chase"),
            Wave::Flicker => tr("Flikker", "Flicker"),
            Wave::Lightning => tr("Bliksem", "Lightning"),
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

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Preset::Pulse => tr("Puls", "Pulse"),
            Preset::Chase => tr("Looplicht", "Chase"),
            Preset::Strobe => tr("Knipper", "Strobe"),
            Preset::Hit => tr("Klap", "Hit"),
            Preset::Flicker => tr("Flikker", "Flicker"),
            Preset::Lightning => tr("Bliksem", "Lightning"),
            Preset::Ramp => tr("Zaagtand", "Sawtooth"),
            Preset::Rainbow => tr("Regenboog", "Rainbow"),
            Preset::ColorSwitch => tr("Kleurwissel", "Colour change"),
            Preset::ColorWave => tr("Kleurgolf", "Colour wave"),
            Preset::Circle => tr("Cirkel", "Circle"),
            Preset::Eight => tr("Acht", "Figure 8"),
            Preset::PanSwing => tr("Zwaai pan", "Pan swing"),
            Preset::TiltSwing => tr("Zwaai tilt", "Tilt swing"),
            Preset::ZoomPulse => tr("Zoom-puls", "Zoom pulse"),
            Preset::IrisPulse => tr("Iris-puls", "Iris pulse"),
            Preset::Steps => tr("Stappen-chase", "Step chase"),
        }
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

/// Een lamp in een effect, met wat bij elk frame gelijk blijft.
#[derive(Debug)]
struct Lamp {
    fixture: u32,
    controls: Arc<[Attribute]>,
    /// De hele lamp (`None`) of zijn pixels, met hoeveel later ze zijn.
    spots: Vec<(Option<u16>, f64)>,
}

/// Wat een effect elk frame nodig heeft en alleen verandert als de show of het
/// effect verandert: welke lampen meedoen, en waar ze in de rij of het beeld
/// staan.
#[derive(Debug)]
struct Plan {
    effect: Effect,
    used: bool,
    layout: Layout,
}

#[derive(Debug)]
enum Layout {
    Row { lamps: Vec<Lamp>, slots: usize },
    Picture(Picture),
}

/// Onthoudt de [`Plan`]nen van lopende effecten, zodat niet elk frame alles
/// opnieuw wordt opgezocht en gesorteerd.
#[derive(Debug, Default)]
pub struct Cache {
    rev: u64,
    plans: Vec<Plan>,
}

impl Cache {
    fn plan(&mut self, show: &Show, e: &Effect) -> &Layout {
        let i = match self.plans.iter().position(|p| p.effect == *e) {
            Some(i) => i,
            None => {
                let layout = match &e.kind {
                    Kind::Media { area, view, .. } => {
                        Layout::Picture(Picture::new(show, e, *area, *view))
                    }
                    _ => row(show, e),
                };
                self.plans.push(Plan { effect: e.clone(), used: true, layout });
                self.plans.len() - 1
            }
        };
        self.plans[i].used = true;
        &self.plans[i].layout
    }
}

/// De lampen die mee kunnen doen, met hun plek in de rij.
fn row(show: &Show, e: &Effect) -> Layout {
    let (offsets, slots) = e.offsets(show);
    let mut lamps: Vec<Lamp> = Vec::new();
    // Pixels van dezelfde lamp staan achter elkaar.
    let mut last = None;
    for ((f, pixel), off) in offsets {
        if last != Some(f) {
            last = Some(f);
            let Some(patched) = show.patch.get(f) else { continue };
            let controls = patched.mode.controls();
            if e.fits(&controls) {
                lamps.push(Lamp { fixture: f, controls: controls.into(), spots: Vec::new() });
            }
        }
        if let Some(l) = lamps.last_mut().filter(|l| l.fixture == f) {
            l.spots.push((pixel, off));
        }
    }
    Layout::Row { lamps, slots }
}

/// Zet de effecten over de uitvoer. Lampen die niet mee kunnen doen (geen
/// kleur, geen pan/tilt), slaat hij over. `rev` is het nummer van de show: bij
/// een ander nummer wordt alles in `cache` opnieuw opgezocht.
pub fn apply(show: &Show, rev: u64, cache: &mut Cache, out: &mut Levels, running: &[Running]) {
    if cache.rev != rev {
        cache.plans.clear();
        cache.rev = rev;
    }
    for p in &mut cache.plans {
        p.used = false;
    }
    apply_all(show, cache, out, running);
    cache.plans.retain(|p| p.used);
}

fn apply_all(show: &Show, cache: &mut Cache, out: &mut Levels, running: &[Running]) {
    for r in running {
        let e = r.effect;
        if r.amount <= 0.0 || e.size <= 0.0 {
            continue;
        }
        let depth = e.size / 100.0 * r.amount.clamp(0.0, 1.0);
        if let Kind::Steps { steps, mode, once, crossfade } = &e.kind {
            apply_steps(show, out, e, steps, *mode, *once, *crossfade, r.phase, depth);
            continue;
        }
        let (lamps, slots) = match cache.plan(show, e) {
            Layout::Row { lamps, slots } => (lamps, *slots),
            Layout::Picture(picture) => {
                if let Kind::Media { media, motion, once, .. } = &e.kind {
                    if let Some(m) = show.media.iter().find(|m| m.id == *media) {
                        let end = if *once { r.phase.min(1.0 - 1e-9) } else { r.phase };
                        picture.apply(out, m, *motion, end, depth);
                    }
                }
                continue;
            }
        };
        let mut dark = false;
        for (lamp, i) in lamps.iter().flat_map(|l| (0..l.spots.len()).map(move |i| (l, i))) {
            let (f, controls, (pixel, off)) = (lamp.fixture, &lamp.controls, lamp.spots[i]);
            // De kleur van alle pixels gaat er in één keer in.
            if let (Some(_), Kind::Rainbow | Kind::Colors { .. }) = (pixel, &e.kind) {
                if i == 0 {
                    let colors = lamp.spots.iter().filter_map(|(n, off)| {
                        let p = r.phase - off;
                        let rgb = match &e.kind {
                            Kind::Colors { colors, smooth } => color_at(colors, p, *smooth),
                            _ => hue(p.rem_euclid(1.0)),
                        };
                        n.map(|n| (n, rgb))
                    });
                    blend_pixels(out.entry(f).or_default(), controls, colors, depth);
                }
                continue;
            }
            if i == 0 {
                dark = out.get(&f).and_then(|a| a.get(&Attribute::Dimmer)).is_none_or(|v| *v == 0);
            }
            let p = r.phase - off;
            let cycle = p.floor() as i64;
            let attrs = out.entry(f).or_default();
            if let Some(n) = pixel {
                let k = f as u64 * 7919 + n as u64 * 104_729 + e.id as u64;
                // Kleur is hierboven al gedaan.
                if let Kind::Level { wave, .. } = &e.kind {
                    let w =
                        wave.value(p, slots, if wave.random() { k } else { e.id as u64 }, cycle);
                    pixel_intensity(attrs, n, w, depth, dark);
                }
                continue;
            }
            let base = |attrs: &BTreeMap<Attribute, u16>, a: &Attribute| -> Option<u16> {
                attrs.get(a).copied().or_else(|| {
                    show.patch
                        .get(f)?
                        .mode
                        .channels
                        .iter()
                        .find(|c| c.attribute.base() == a && !c.fine)
                        .map(|c| c.default)
                })
            };
            match &e.kind {
                Kind::Level { attribute, wave } => {
                    let seed =
                        if wave.random() { f as u64 * 7919 + e.id as u64 } else { e.id as u64 };
                    let w = wave.value(p, slots, seed, cycle);
                    let b = base(attrs, attribute);
                    attrs.insert(attribute.clone(), intensity(b, w, depth));
                }
                Kind::Rainbow => {
                    let rgb = hue(p.rem_euclid(1.0));
                    blend_color(attrs, controls, rgb, depth, None);
                }
                Kind::Colors { colors, smooth } => {
                    let rgb = color_at(colors, p, *smooth);
                    blend_color(attrs, controls, rgb, depth, None);
                }
                Kind::Steps { .. } | Kind::Media { .. } => {}
                Kind::Circle | Kind::Eight | Kind::PanSwing | Kind::TiltSwing => {
                    let a = std::f64::consts::TAU * p;
                    let (dp, dt) = match e.kind {
                        Kind::Circle => (Some(a.sin()), Some(a.cos())),
                        Kind::Eight => (Some(a.sin()), Some((2.0 * a).sin() * 0.5)),
                        Kind::PanSwing => (Some(a.sin()), None),
                        _ => (None, Some(a.sin())),
                    };
                    let amp = POSITION_LIMIT * depth * FULL as f64;
                    for (attr, d) in [(Attribute::Pan, dp), (Attribute::Tilt, dt)] {
                        let Some(d) = d else { continue };
                        if !controls.contains(&attr) {
                            continue;
                        }
                        let b = base(attrs, &attr).unwrap_or(FULL / 2 + 1) as f64;
                        let v = (b + amp * d).round().clamp(0.0, FULL as f64) as u16;
                        attrs.insert(attr, v);
                    }
                }
            }
        }
    }
}

/// Plaatsen van de lampen langs één as van het beeld: het begin en de lengte
/// van het vak, en hoe breed het stukje beeld per lamp is (0..1).
fn axis(values: impl Iterator<Item = f32>, fixed: Option<f32>) -> (f64, f64, f64) {
    let mut v: Vec<f32> = values.collect();
    v.sort_by(f32::total_cmp);
    // Op (bijna) dezelfde plek telt als één plek.
    v.dedup_by(|a, b| (*a - *b).abs() < 0.001);
    let (Some(first), Some(last)) = (v.first(), v.last()) else { return (0.0, 1.0, 1.0) };
    let (min, len) = (*first as f64, (*last - *first) as f64);
    // Rond de buitenste lampen een halve tussenruimte: vier lampen krijgen zo
    // elk een kwart van het beeld.
    let gap = if v.len() > 1 { len / (v.len() - 1) as f64 } else { 0.0 };
    let (start, size) = match fixed {
        Some(size) => (0.0, size.max(0.1) as f64),
        // Eén plek: het midden van het beeld.
        None if gap == 0.0 => (min - 0.5, 1.0),
        None => (min - gap / 2.0, len + gap),
    };
    // Hooguit een kwart van het beeld door elkaar gemengd, anders wordt het grauw.
    let part = if gap > 0.0 { (gap / size).min(0.25) } else { 0.25 };
    (start, size, part)
}

/// Waar de lampen van een effect in een foto of GIF zitten.
#[derive(Debug)]
struct Picture {
    /// Per lamp: waar zijn plekken in `spots` beginnen, en of dat pixels zijn.
    lamps: Vec<(u32, Vec<Attribute>, usize, bool)>,
    spots: Vec<(f32, f32)>,
    /// Alleen wat op het toneel staat doet mee.
    whole: bool,
    /// Begin en lengte van het vak, en het stukje beeld per lamp (zie [`axis`]).
    x: (f64, f64, f64),
    y: (f64, f64, f64),
}

impl Picture {
    /// Staat geen enkele lamp van het effect op het toneel, dan hangen ze naast
    /// elkaar in de volgorde van kiezen.
    fn new(show: &Show, e: &Effect, area: Area, view: View) -> Picture {
        let stage = &show.stage;
        let unplaced = !e.fixtures.iter().any(|f| stage.places.contains_key(f));
        // Per lamp: hoe de kleur erin gaat, en de plek van elke pixel.
        let mut lamps = Vec::new();
        let mut spots: Vec<(f32, f32)> = Vec::new();
        for (i, &f) in e.fixtures.iter().enumerate() {
            let Some(patched) = show.patch.get(f) else { continue };
            let controls = patched.mode.controls();
            if !e.fits(&controls) {
                continue;
            }
            let place = match stage.places.get(&f) {
                Some(p) => *p,
                None if unplaced => {
                    let x = stage.width * (i as f32 + 0.5) / e.fixtures.len() as f32;
                    crate::stage::Place {
                        x,
                        y: 0.0,
                        height: 5.0,
                        rotation: 0.0,
                        tilt: None,
                        on: None,
                    }
                }
                None => continue,
            };
            let spot = |o: [f32; 2]| {
                let (x, y) = place.at_offset(o);
                (x, if view == View::Front { place.height } else { y })
            };
            let first = spots.len();
            if e.on_pixels() && patched.mode.pixel_count() > 0 {
                spots.extend(patched.mode.pixel_offsets().into_iter().map(spot));
                lamps.push((f, controls, first, true));
            } else {
                spots.push(spot([0.0, 0.0]));
                lamps.push((f, controls, first, false));
            }
        }
        let whole = area == Area::Stage;
        let top = match view {
            View::Top => stage.depth,
            View::Front => spots.iter().map(|s| s.1).fold(1.0, f32::max),
        };
        let x = axis(spots.iter().map(|s| s.0), whole.then_some(stage.width));
        let y = axis(spots.iter().map(|s| s.1), whole.then_some(top));
        Picture { lamps, spots, whole, x, y }
    }

    /// Zet het beeld van dit moment over de lampen.
    fn apply(&self, out: &mut Levels, media: &Media, motion: Motion, phase: f64, depth: f64) {
        let Picture { lamps, spots, whole, x: (x0, width, du), y: (y0, height, dv) } = self;
        let p = phase.rem_euclid(1.0);
        let (mu, mv) = match motion {
            Motion::Still => (0.0, 0.0),
            Motion::Left => (p, 0.0),
            Motion::Right => (-p, 0.0),
            Motion::Up => (0.0, p),
            Motion::Down => (0.0, -p),
        };
        // Ontbreekt het videobestand, dan houden de lampen hun eigen kleur.
        let Some(shot) = media.frames.shot(media.frames.at(p)) else { return };
        for (n, (f, controls, first, pixels)) in lamps.iter().enumerate() {
            let end = lamps.get(n + 1).map_or(spots.len(), |l| l.2);
            let attrs = out.entry(*f).or_default();
            let colors = spots[*first..end].iter().enumerate().filter_map(|(i, (x, y))| {
                let u = (*x as f64 - x0) / width;
                let v = 1.0 - (*y as f64 - y0) / height;
                // Buiten het toneel: niet meedoen.
                if *whole && (!(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v)) {
                    return None;
                }
                let at = (u + mu, v + mv);
                let rgb = shot.color(at, (*du, *dv), motion != Motion::Still);
                Some((i as u16 + 1, rgb))
            });
            if *pixels {
                blend_pixels(attrs, controls, colors, depth);
            } else {
                for (_, rgb) in colors {
                    blend_color(attrs, controls, rgb, depth, None);
                }
            }
        }
    }
}

/// Een stappen-chase: de stap van nu, eventueel overvloeiend vanuit de
/// vorige. Een lamp zonder intensiteit in een stap staat in die stap uit;
/// andere waarden die een stap niet heeft, blijven zoals ze waren.
#[allow(clippy::too_many_arguments)]
fn apply_steps(
    show: &Show,
    out: &mut Levels,
    e: &Effect,
    steps: &[Step],
    mode: StepMode,
    once: bool,
    crossfade: f64,
    phase: f64,
    depth: f64,
) {
    let n = steps.len();
    if n == 0 {
        return;
    }
    let k = phase.floor() as i64;
    let seed = e.id as u64 * 104_729;
    let cur = mode.index(k, n, once, seed);
    let prev = if k > 0 { mode.index(k - 1, n, once, seed) } else { cur };
    let frac = phase - phase.floor();
    let t = if crossfade > 0.0 { (frac / (crossfade / 100.0)).clamp(0.0, 1.0) } else { 1.0 };
    let mut cur_v = show.palettes.resolve_all(&steps[cur].values);
    let mut prev_v = show.palettes.resolve_all(&steps[prev].values);
    let has_dimmer: Vec<u32> = e
        .fixtures
        .iter()
        .copied()
        .filter(|f| {
            steps
                .iter()
                .any(|s| s.values.get(f).is_some_and(|a| a.contains_key(&Attribute::Dimmer)))
        })
        .collect();
    for &f in &e.fixtures {
        let Some(patched) = show.patch.get(f) else { continue };
        if let (Some(x), Some(y)) = (cur_v.get_mut(&f), prev_v.get_mut(&f)) {
            align_pixels(x, y);
        }
        let mut attrs_used: Vec<Attribute> = Vec::new();
        for v in [&cur_v, &prev_v] {
            if let Some(a) = v.get(&f) {
                for k in a.keys() {
                    if !attrs_used.contains(k) {
                        attrs_used.push(k.clone());
                    }
                }
            }
        }
        if has_dimmer.contains(&f) && !attrs_used.contains(&Attribute::Dimmer) {
            attrs_used.push(Attribute::Dimmer);
        }
        let attrs = out.entry(f).or_default();
        // Pixels die al een eigen kleur hebben, gaan mee met de kleur van de stap.
        for a in attrs.keys().filter(|a| a.pixel().is_some() && a.is_color_mix()) {
            if attrs_used.contains(a.base()) && !attrs_used.contains(a) {
                attrs_used.push(a.clone());
            }
        }
        // Pixels eerst: de kleur van de lamp is hun uitgangspunt.
        attrs_used.sort_by_key(|a| a.pixel().is_none());
        for a in attrs_used {
            let base = level_of(attrs, &a)
                .or_else(|| {
                    patched
                        .mode
                        .channels
                        .iter()
                        .find(|c| c.attribute.base() == a.base() && !c.fine)
                        .map(|c| c.default)
                })
                .unwrap_or(0) as f64;
            let in_step = |v: &Levels| -> f64 {
                match v.get(&f).and_then(|x| level_of(x, &a)) {
                    Some(x) => x as f64,
                    None if a == Attribute::Dimmer => 0.0,
                    None => base,
                }
            };
            let (pv, cv) = (in_step(&prev_v), in_step(&cur_v));
            let v = pv + (cv - pv) * t;
            let v = base + (v - base) * depth;
            attrs.insert(a, v.round().clamp(0.0, FULL as f64) as u16);
        }
    }
}

/// Kleur op een plek in het spectrum (0..1), volle verzadiging.
fn hue(h: f64) -> [f64; 3] {
    let x = h * 6.0;
    let c = |k: f64| (((x + k).rem_euclid(6.0) - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    [c(0.0), c(4.0), c(2.0)]
}

/// De kleur uit een rij op fase `p`: springen of vloeiend overgaan.
fn color_at(colors: &[Rgb], p: f64, smooth: bool) -> [f64; 3] {
    let n = colors.len().max(1);
    let c = |i: usize| {
        let k = colors.get(i % n).copied().unwrap_or([255, 255, 255]);
        [k[0] as f64 / 255.0, k[1] as f64 / 255.0, k[2] as f64 / 255.0]
    };
    let x = p.rem_euclid(1.0) * n as f64;
    let i = x.floor() as usize;
    if !smooth {
        return c(i);
    }
    let f = x - i as f64;
    let s = 0.5 - 0.5 * (std::f64::consts::PI * f).cos();
    let (a, b) = (c(i), c(i + 1));
    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s]
}

/// Mengt de effectkleur over de kleur die de lamp al heeft (`depth` 0..=1).
/// RGB-lampen krijgen rood/groen/blauw (wit en amber gaan mee omlaag, zodat
/// de kleur verzadigd blijft); CMY-lampen het omgekeerde.
fn blend_color(
    attrs: &mut BTreeMap<Attribute, u16>,
    controls: &[Attribute],
    rgb: [f64; 3],
    depth: f64,
    pixel: Option<u16>,
) {
    let mut set = |a: Attribute, target: f64| {
        if !controls.contains(&a) {
            return;
        }
        let mix = |b: u16| blend(b, target, depth);
        let Some(n) = pixel else {
            let v = mix(attrs.get(&a).copied().unwrap_or(0));
            return put(attrs, a, v);
        };
        // Een pixel zonder eigen kleur begint bij die van de lamp.
        let a = a.at_pixel(n);
        if let Some(x) = attrs.get_mut(&a) {
            *x = mix(*x);
        } else {
            let v = mix(level_of(attrs, &a).unwrap_or(0));
            attrs.insert(a, v);
        }
    };
    if controls.contains(&Attribute::Red) {
        set(Attribute::Red, rgb[0]);
        set(Attribute::Green, rgb[1]);
        set(Attribute::Blue, rgb[2]);
        set(Attribute::White, 0.0);
        set(Attribute::Amber, 0.0);
        set(Attribute::Uv, 0.0);
    } else {
        set(Attribute::Cyan, 1.0 - rgb[0]);
        set(Attribute::Magenta, 1.0 - rgb[1]);
        set(Attribute::Yellow, 1.0 - rgb[2]);
    }
}

/// Welk deel van rood/groen/blauw een kleurkanaal krijgt.
type Part = fn([f64; 3]) -> f64;

/// Als [`blend_color`], voor de pixels van een lamp samen. Hebben ze nog geen
/// eigen waarden (bijna altijd), dan komt het hele rijtje er in één keer in;
/// dat scheelt veel bij lange strips.
fn blend_pixels(
    attrs: &mut BTreeMap<Attribute, u16>,
    controls: &[Attribute],
    colors: impl Iterator<Item = (u16, [f64; 3])>,
    depth: f64,
) {
    if has_pixels(attrs) {
        for (n, rgb) in colors {
            blend_color(attrs, controls, rgb, depth, Some(n));
        }
        return;
    }
    // Kleur, wat de lamp nu heeft, en welk deel van rood/groen/blauw erin gaat.
    use Attribute::*;
    let mixes: &[(Attribute, Part)] = if controls.contains(&Red) {
        &[
            (Red, |c| c[0]),
            (Green, |c| c[1]),
            (Blue, |c| c[2]),
            (White, |_| 0.0),
            (Amber, |_| 0.0),
            (Uv, |_| 0.0),
        ]
    } else {
        &[(Cyan, |c| 1.0 - c[0]), (Magenta, |c| 1.0 - c[1]), (Yellow, |c| 1.0 - c[2])]
    };
    let mixes: Vec<_> = mixes
        .iter()
        .filter(|(a, _)| controls.contains(a))
        .map(|(a, part)| (a, attrs.get(a).copied().unwrap_or(0), part))
        .collect();
    let mut new: BTreeMap<Attribute, u16> = colors
        .flat_map(|(n, rgb)| {
            mixes.iter().map(move |(a, b, part)| (a.at_pixel(n), blend(*b, part(rgb), depth)))
        })
        .collect();
    attrs.append(&mut new);
}

/// Een waarde `depth` (0..=1) op weg naar `target` (0..=1).
fn blend(b: u16, target: f64, depth: f64) -> u16 {
    let (b, full) = (b as f64, FULL as f64);
    (b + (target * full - b) * depth).round().clamp(0.0, full) as u16
}

/// Intensiteit van één pixel, binnen die van de lamp. Staat de lamp uit, dan
/// gaat hij aan tot de sterkte van het effect.
fn pixel_intensity(attrs: &mut BTreeMap<Attribute, u16>, n: u16, w: f64, depth: f64, dark: bool) {
    let key = Attribute::Dimmer.at_pixel(n);
    let (w, depth) = (w.clamp(0.0, 1.0), depth.clamp(0.0, 1.0));
    let own = level_of(attrs, &key).unwrap_or(FULL) as f64;
    let v = if dark {
        attrs.insert(Attribute::Dimmer, intensity(None, 1.0, depth));
        own * w
    } else {
        own * (1.0 - depth * (1.0 - w))
    };
    set(attrs, key, v.round().clamp(0.0, FULL as f64) as u16);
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

    fn apply(show: &Show, out: &mut Levels, running: &[Running]) {
        super::apply(show, 0, &mut Cache::default(), out, running);
    }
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
        let e = Effect::new(1, vec![1, 2, 3, 4], Preset::Chase);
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
        let mut e = Effect::new(1, vec![1, 2, 3], Preset::Pulse);
        e.spread = 0.0;
        e.size = 100.0;
        let l = run(&e, 0.3);
        assert_eq!(dim(&l, 1), dim(&l, 2));
        assert_eq!(dim(&l, 2), dim(&l, 3));
    }

    #[test]
    fn puls_draait_om_de_basiswaarde() {
        let show = test_show();
        let mut e = Effect::new(1, vec![1], Preset::Pulse);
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
        let mut e = Effect::new(1, vec![1], Preset::Strobe);
        e.size = 100.0;
        let show = test_show();
        let mut out = Levels::new();
        out.entry(1).or_default().insert(Attribute::Dimmer, FULL);
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.75, amount: 0.5 }]);
        assert_eq!(crate::values::to_percent(dim(&out, 1)), 50);
    }

    #[test]
    fn om_de_twee_lampen_samen() {
        let mut e = Effect::new(1, vec![1, 2, 3, 4], Preset::Chase);
        e.groups = 2;
        let l = run(&e, 0.1);
        assert_eq!(dim(&l, 1), FULL);
        assert_eq!(dim(&l, 3), FULL);
        assert_eq!(dim(&l, 2), 0);
        assert_eq!(dim(&l, 4), 0);
    }

    /// Twee strips van 4 pixels: 7 (x = 2) en 8 (x = 5, andersom gehangen).
    fn strip_show() -> Show {
        let mut show = test_show();
        let t = crate::fixture::strip_type(4, "RGB", 100).unwrap();
        for (number, x, rotation) in [(7u32, 2.0, 0.0), (8, 5.0, 180.0)] {
            let _ = show.patch.add_type(t.clone());
            let strip = crate::patch::PatchedFixture {
                options: Default::default(),
                number,
                label: String::new(),
                type_key: t.key.clone(),
                mode: t.modes[0].name.clone(),
                universe: 1,
                address: 100 + number as u16 * 12,
            };
            show.patch.add(strip, 1).unwrap();
            let place = serde_json::json!({ "x": x, "y": 1.0, "rotation": rotation });
            show.stage.place(number, serde_json::from_value(place).unwrap()).unwrap();
        }
        show
    }

    #[test]
    fn looplicht_over_de_pixels() {
        let show = strip_show();
        let lit = |e: &Effect, phase: f64| -> Vec<(u32, u16)> {
            let mut out = Levels::new();
            apply(&show, &mut out, &[Running { effect: e, phase, amount: 1.0 }]);
            let mut lit = Vec::new();
            for (f, attrs) in &out {
                assert_eq!(attrs[&Attribute::Dimmer], FULL, "de lamp zelf gaat aan");
                for (a, v) in attrs.iter().filter(|(a, _)| a.pixel().is_some()) {
                    if *v > 0 {
                        lit.push((*f, a.pixel().unwrap()));
                    }
                }
            }
            lit
        };
        let mut e = Effect::new(1, vec![7, 8], Preset::Chase);
        assert_eq!(lit(&e, 0.01), [(7, 1)]);
        assert_eq!(lit(&e, 0.51), [(8, 1)], "na strip 7 komt strip 8");
        // Op het toneel: strip 8 hangt andersom, dus links zit pixel 4.
        e.order = Order::LeftRight;
        assert_eq!(lit(&e, 0.51), [(8, 4)]);
        assert_eq!(lit(&e, 0.99), [(8, 1)]);
        // Als hele lamp: geen losse pixels.
        e.whole = true;
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.01, amount: 1.0 }]);
        assert_eq!((out[&7][&Attribute::Dimmer], out[&8][&Attribute::Dimmer]), (FULL, 0));
        assert!(!crate::values::has_pixels(&out[&7]));
    }

    #[test]
    fn kleureffect_per_pixel() {
        let show = strip_show();
        let e = Effect::new(1, vec![7], Preset::Rainbow);
        let mut out = Levels::new();
        out.entry(7).or_default().insert(Attribute::Dimmer, FULL / 2);
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        let red = |n: u16| out[&7][&Attribute::Red.at_pixel(n)];
        assert_eq!(red(1), FULL);
        assert!(red(2) != red(1) && red(3) != red(1), "elke pixel een andere kleur");
        assert_eq!(out[&7][&Attribute::Dimmer], FULL / 2, "de intensiteit blijft");
    }

    #[test]
    fn volgorde_op_het_toneel() {
        let mut show = test_show();
        for (f, x) in [(1u32, 6.0f32), (2, 2.0), (3, 4.0)] {
            show.stage.places.insert(
                f,
                crate::stage::Place { x, y: 1.0, height: 5.0, rotation: 0.0, tilt: None, on: None },
            );
        }
        let mut e = Effect::new(1, vec![1, 2, 3], Preset::Chase);
        e.order = Order::LeftRight;
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.05, amount: 1.0 }]);
        assert_eq!(dim(&out, 2), FULL, "lamp 2 staat het meest links");
        assert_eq!(dim(&out, 1), 0);
    }

    #[test]
    fn lamp_zonder_dimmer_overgeslagen() {
        let show = test_show();
        let mut e = Effect::new(1, vec![999], Preset::Chase);
        e.clamp();
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        assert!(out.is_empty());
    }

    fn with_moving_head() -> Show {
        let mut show = test_show();
        let json = r#"{"name":"MH","availableChannels":{
          "Pan":{"capability":{"type":"Pan"}},"Tilt":{"capability":{"type":"Tilt"}},
          "Dimmer":{"capability":{"type":"Intensity"}}},
          "modes":[{"name":"3ch","channels":["Pan","Tilt","Dimmer"]}]}"#;
        let t = crate::ofl::parse(json, "test/mh").unwrap();
        show.patch.types.push(t);
        show.patch
            .add(
                crate::PatchedFixture {
                    options: Default::default(),
                    number: 10,
                    label: String::new(),
                    type_key: "test/mh".into(),
                    mode: "3ch".into(),
                    universe: 1,
                    address: 100,
                },
                1,
            )
            .unwrap();
        show
    }

    #[test]
    fn regenboog_op_rgb_en_niet_op_dimmers() {
        let show = test_show();
        let mut e = Effect::new(1, vec![1, 5], Preset::Rainbow);
        e.spread = 0.0;
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        assert!(!out.contains_key(&1), "dimmer heeft geen kleur");
        assert_eq!(out[&5][&Attribute::Red], FULL);
        assert_eq!(out[&5][&Attribute::Green], 0);
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 1.0 / 3.0, amount: 1.0 }]);
        assert_eq!(out[&5][&Attribute::Green], FULL, "een derde verder: groen");
    }

    #[test]
    fn kleurwissel_springt_en_kleurgolf_mengt() {
        let show = test_show();
        let e = Effect::new(1, vec![5], Preset::ColorSwitch);
        let at = |e: &Effect, p: f64| {
            let mut out = Levels::new();
            apply(&show, &mut out, &[Running { effect: e, phase: p, amount: 1.0 }]);
            (out[&5][&Attribute::Red], out[&5][&Attribute::Blue])
        };
        assert_eq!(at(&e, 0.1), (FULL, 0));
        assert_eq!(at(&e, 0.6).0, 0, "tweede helft: blauw");
        let mut g = Effect::new(1, vec![5], Preset::ColorWave);
        g.kind = Kind::Colors { colors: vec![[255, 0, 0], [0, 0, 255]], smooth: true };
        let (r, b) = at(&g, 0.25);
        assert!(r > 30000 && r < 35000 && b > 30000 && b < 35000, "halverwege: paars ({r}, {b})");
    }

    #[test]
    fn half_kleur_over_de_basiskleur() {
        let show = test_show();
        let mut e = Effect::new(1, vec![5], Preset::ColorSwitch);
        e.kind = Kind::Colors { colors: vec![[0, 0, 0]], smooth: false };
        e.size = 50.0;
        let mut out = Levels::new();
        out.entry(5).or_default().insert(Attribute::Red, FULL);
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.0, amount: 1.0 }]);
        assert_eq!(crate::values::to_percent(out[&5][&Attribute::Red]), 50);
    }

    #[test]
    fn cirkel_om_de_positie_en_begrensd() {
        let show = with_moving_head();
        let mut e = Effect::new(1, vec![10, 5], Preset::Circle);
        e.size = 100.0;
        let mid = FULL / 2 + 1;
        let at = |p: f64| {
            let mut out = Levels::new();
            apply(&show, &mut out, &[Running { effect: &e, phase: p, amount: 1.0 }]);
            assert!(!out.contains_key(&5), "RGB-lamp heeft geen pan/tilt");
            (out[&10][&Attribute::Pan] as i64, out[&10][&Attribute::Tilt] as i64)
        };
        let max = (POSITION_LIMIT * FULL as f64).round() as i64;
        let (p0, t0) = at(0.0);
        assert_eq!(p0, mid as i64);
        assert!((t0 - mid as i64 - max).abs() <= 1, "begint bovenaan");
        let (p1, _) = at(0.25);
        assert!((p1 - mid as i64 - max).abs() <= 1, "kwart rondje: rechts");
        for k in 0..40 {
            let (pp, tt) = at(k as f64 / 40.0);
            assert!((pp - mid as i64).abs() <= max + 1 && (tt - mid as i64).abs() <= max + 1);
        }
    }

    #[test]
    fn zoom_puls_alleen_bij_zoom() {
        let show = with_moving_head();
        let e = Effect::new(1, vec![10, 5], Preset::ZoomPulse);
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 0.5, amount: 1.0 }]);
        assert!(out.is_empty(), "geen van beide heeft zoom");
    }

    fn chase(steps: Vec<Step>) -> Effect {
        let mut e = Effect::new(1, vec![1, 2, 3], Preset::Steps);
        e.kind = Kind::Steps { steps, mode: StepMode::Forward, once: false, crossfade: 0.0 };
        e
    }

    fn step(f: u32, pct: f64) -> Step {
        let mut values = Values::new();
        values
            .entry(f)
            .or_default()
            .insert(Attribute::Dimmer, crate::Value::Raw(crate::values::from_percent(pct)));
        Step { values }
    }

    #[test]
    fn stappen_na_elkaar_en_de_rest_uit() {
        let show = test_show();
        let e = chase(vec![step(1, 100.0), step(2, 100.0), step(3, 50.0)]);
        let at = |p: f64| {
            let mut out = Levels::new();
            out.entry(1).or_default().insert(Attribute::Dimmer, FULL);
            apply(&show, &mut out, &[Running { effect: &e, phase: p, amount: 1.0 }]);
            [1u32, 2, 3].map(|f| crate::values::to_percent(out[&f][&Attribute::Dimmer]))
        };
        assert_eq!(at(0.5), [100, 0, 0]);
        assert_eq!(at(1.5), [0, 100, 0], "stap 2: lamp 1 uit, ook al stond hij aan");
        assert_eq!(at(2.5), [0, 0, 50]);
        assert_eq!(at(3.5), [100, 0, 0], "weer vooraan");
    }

    #[test]
    fn stappen_overvloeien() {
        let show = test_show();
        let mut e = chase(vec![step(1, 100.0), step(1, 0.0)]);
        if let Kind::Steps { crossfade, .. } = &mut e.kind {
            *crossfade = 50.0;
        }
        let mut out = Levels::new();
        apply(&show, &mut out, &[Running { effect: &e, phase: 1.25, amount: 1.0 }]);
        assert_eq!(
            crate::values::to_percent(out[&1][&Attribute::Dimmer]),
            50,
            "halverwege de fade"
        );
    }

    #[test]
    fn stappen_uit_json_van_de_browser() {
        let json = r#"{"type":"steps","steps":[{"values":{"2":{"dimmer":65535},"3":{"dimmer":{"preset":4}}}}],"mode":"bounce"}"#;
        let k: Kind = serde_json::from_str(json).unwrap();
        let Kind::Steps { steps, mode, .. } = k else { panic!() };
        assert_eq!(mode, StepMode::Bounce);
        assert_eq!(steps[0].values[&2][&Attribute::Dimmer], crate::values::Value::Raw(FULL));
        assert_eq!(
            steps[0].values[&3][&Attribute::Dimmer],
            crate::values::Value::Preset { preset: 4 }
        );
    }

    #[test]
    fn stapvolgordes() {
        let idx =
            |m: StepMode, once: bool| (0..8).map(|k| m.index(k, 4, once, 9)).collect::<Vec<_>>();
        assert_eq!(idx(StepMode::Forward, false), [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(idx(StepMode::Backward, false), [3, 2, 1, 0, 3, 2, 1, 0]);
        assert_eq!(idx(StepMode::Bounce, false), [0, 1, 2, 3, 2, 1, 0, 1]);
        assert_eq!(idx(StepMode::Forward, true), [0, 1, 2, 3, 3, 3, 3, 3]);
        let r: Vec<usize> = (0..200).map(|k| StepMode::Random.index(k, 4, false, 9)).collect();
        assert!(r.windows(2).all(|w| w[0] != w[1]), "nooit twee keer dezelfde: {r:?}");
        assert!(r.iter().all(|i| *i < 4));
    }

    #[test]
    fn stap_met_preset_verandert_mee() {
        let mut show = test_show();
        let mut lv = Levels::new();
        lv.entry(5).or_default().insert(Attribute::Red, FULL);
        show.palettes.presets.push(crate::Preset {
            id: 7,
            name: "Rood".into(),
            kind: crate::PresetKind::Color,
            values: lv,
        });
        let mut values = Values::new();
        values.entry(5).or_default().insert(Attribute::Red, crate::Value::Preset { preset: 7 });
        let mut e = chase(vec![Step { values }]);
        e.fixtures = vec![5];
        let get = |show: &Show| {
            let mut out = Levels::new();
            apply(show, &mut out, &[Running { effect: &e, phase: 0.2, amount: 1.0 }]);
            out[&5][&Attribute::Red]
        };
        assert_eq!(get(&show), FULL);
        show.palettes.presets[0].values.get_mut(&5).unwrap().insert(Attribute::Red, 100);
        assert_eq!(get(&show), 100);
    }

    #[test]
    fn grenzen() {
        let mut e = Effect::new(1, vec![1, 1, 2], Preset::Pulse);
        e.bpm = f64::NAN;
        e.size = 500.0;
        e.clamp();
        assert_eq!(e.fixtures, [1, 2]);
        assert_eq!(e.bpm, 60.0);
        assert_eq!(e.size, 100.0);
    }

    /// Een beeld van 8 × 4: links rood, rechts blauw.
    fn with_image(mut show: Show) -> Show {
        let frames = std::sync::Arc::new(crate::media::tests::half_half());
        show.media.push(Media { id: 1, name: "Test".into(), frames, embed: false });
        show
    }

    fn play(show: &Show, e: &Effect, phase: f64) -> Levels {
        let mut out = Levels::new();
        apply(show, &mut out, &[Running { effect: e, phase, amount: 1.0 }]);
        out
    }

    #[test]
    fn beeld_over_strips() {
        let show = with_image(strip_show());
        let mut e = Effect::with_media(1, vec![7, 8], &show.media[0]);
        let red = |l: &Levels, f: u32, n: u16| l[&f][&Attribute::Red.at_pixel(n)] == FULL;
        let blue = |l: &Levels, f: u32, n: u16| l[&f][&Attribute::Blue.at_pixel(n)] == FULL;
        let l = play(&show, &e, 0.0);
        // Strip 7 hangt links: rood. Strip 8 rechts, ook al hangt hij andersom.
        assert!((1..=4).all(|n| red(&l, 7, n) && blue(&l, 8, n)), "{l:?}");
        // Een half beeld geschoven: omgekeerd.
        let Kind::Media { motion, .. } = &mut e.kind else { unreachable!() };
        *motion = Motion::Left;
        let l = play(&show, &e, 0.5);
        assert!((1..=4).all(|n| blue(&l, 7, n) && red(&l, 8, n)), "{l:?}");
        // Niet per pixel: elke strip één kleur.
        e.whole = true;
        let l = play(&show, &e, 0.0);
        assert_eq!(l[&7][&Attribute::Red], FULL);
        assert!(!crate::values::has_pixels(&l[&7]));
    }

    #[test]
    fn beeld_over_het_hele_toneel() {
        let mut show = with_image(strip_show());
        let mut e = Effect::with_media(1, vec![7, 8], &show.media[0]);
        let Kind::Media { area, .. } = &mut e.kind else { unreachable!() };
        *area = Area::Stage;
        // Het toneel is 10 m breed: beide strips op x = 2 en x = 4 zijn links.
        show.stage.places.get_mut(&8).unwrap().x = 4.0;
        let l = play(&show, &e, 0.0);
        assert_eq!(l[&8][&Attribute::Red.at_pixel(1)], FULL);
        // Naast het toneel doet een lamp niet mee.
        show.stage.places.get_mut(&8).unwrap().x = 12.0;
        assert!(play(&show, &e, 0.0)[&8].is_empty());
    }

    #[test]
    fn beeld_op_lampen_zonder_plek_en_zonder_beeld() {
        let mut show = with_image(strip_show());
        show.stage.places.clear();
        let e = Effect::with_media(1, vec![7, 8], &show.media[0]);
        let l = play(&show, &e, 0.0);
        assert_eq!(l[&7][&Attribute::Red.at_pixel(1)], FULL);
        assert_eq!(l[&8][&Attribute::Blue.at_pixel(4)], FULL);
        // Zit het beeld niet (meer) in de show, dan gebeurt er niets.
        show.media.clear();
        assert!(play(&show, &e, 0.0).is_empty());
    }

    #[test]
    fn cache_volgt_de_show_en_het_effect() {
        let mut show = test_show();
        let mut cache = Cache::default();
        let numbers: Vec<u32> = show.patch.fixtures.iter().map(|f| f.number).collect();
        let mut e = Effect::new(1, numbers, Preset::Chase);
        let mut same = |show: &Show, rev: u64, e: &Effect| {
            let (mut kept, mut fresh) = (Levels::new(), Levels::new());
            let r = [Running { effect: e, phase: 0.3, amount: 1.0 }];
            super::apply(show, rev, &mut cache, &mut kept, &r);
            apply(show, &mut fresh, &r);
            assert_eq!(kept, fresh);
            assert_eq!(cache.plans.len(), 1, "oude plannen gaan weg");
            fresh
        };
        let first = same(&show, 1, &e);
        assert_eq!(same(&show, 1, &e), first);
        e.order = Order::Reverse;
        assert_ne!(same(&show, 1, &e), first);
        let gone = show.patch.fixtures.pop().unwrap().number;
        assert!(!same(&show, 2, &e).contains_key(&gone));
    }

    #[test]
    fn pixels_samen_gelijk_aan_een_voor_een() {
        let white = BTreeMap::from([
            (Attribute::Dimmer, FULL),
            (Attribute::Red, 40_000),
            (Attribute::White, 9_000),
        ]);
        let rgbw = [Attribute::Red, Attribute::Green, Attribute::Blue, Attribute::White];
        let cmy = [Attribute::Cyan, Attribute::Magenta, Attribute::Yellow];
        for controls in [&rgbw[..], &cmy[..]] {
            let colors = (1..=20u16).map(|n| (n, hue(n as f64 / 20.0)));
            let (mut together, mut single) = (white.clone(), white.clone());
            blend_pixels(&mut together, controls, colors.clone(), 0.7);
            for (n, rgb) in colors {
                blend_color(&mut single, controls, rgb, 0.7, Some(n));
            }
            assert_eq!(together, single);
        }
    }
}
