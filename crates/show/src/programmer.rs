//! De programmer: hier zet je armaturen klaar voordat je een cue opslaat.
//!
//! Waarden in de programmer gaan altijd voor de cuelijst ("LTP"): wat je hier
//! zet, zie je meteen op het toneel. Met `clear` gaat de programmer leeg en
//! neemt de cuelijst het weer over.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::command::{self, Action, Command, Item};
use crate::file::Show;
use crate::fixture::{Attribute, Mode};
use crate::palette::PresetKind;
use crate::values::{from_percent, overlay, put, Value, Values};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Programmer {
    /// Geselecteerde armaturen, in de volgorde van selecteren.
    pub selection: Vec<u32>,
    pub values: Values,
    /// Volgende/vorige lamp: alleen de lamp op deze plek in de selectie
    /// doet mee (`None` = de hele selectie).
    pub single: Option<usize>,
    /// Highlight: de lampen waar je aan werkt vol in open wit (alleen
    /// zichtbaar, komt niet in cues).
    pub highlight: bool,
    /// Solo: alleen de lampen waar je aan werkt branden, de rest is uit
    /// (alleen zichtbaar, komt niet in cues).
    pub solo: bool,
    /// Gekozen pixels (vanaf 1) van de geselecteerde bars en strips: kleur en
    /// intensiteit gaan dan alleen daarheen. Leeg = de hele lamp.
    pub pixels: Vec<u16>,
}

impl Programmer {
    /// Waar een wijziging van `attr` bij deze lamp terechtkomt: de lamp als
    /// geheel, of de gekozen pixels.
    fn targets(&self, mode: &Mode, attr: &Attribute) -> Vec<Attribute> {
        if !mode.has(attr) {
            return Vec::new();
        }
        if self.pixels.is_empty() || attr.pixel().is_some() || !attr.per_pixel() {
            return vec![attr.clone()];
        }
        let n = mode.pixel_count();
        self.pixels.iter().filter(|p| (1..=n).contains(*p)).map(|p| attr.at_pixel(*p)).collect()
    }

    /// Kies pixels (leeg = weer de hele lamp).
    pub fn select_pixels(&mut self, mut pixels: Vec<u16>) {
        pixels.retain(|p| (1..=512).contains(p));
        pixels.sort_unstable();
        pixels.dedup();
        self.pixels = pixels;
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Alles leeg (selectie en waarden).
    pub fn clear(&mut self) {
        self.selection.clear();
        self.values.clear();
        self.pixels.clear();
        self.single = None;
        self.highlight = false;
        self.solo = false;
    }

    /// De lampen waar je nu aan werkt: de hele selectie, of met
    /// volgende/vorige één lamp daaruit.
    pub fn active(&self) -> Vec<u32> {
        match self.single {
            Some(i) if i < self.selection.len() => vec![self.selection[i]],
            _ => self.selection.clone(),
        }
    }

    /// Volgende (`1`) of vorige (`-1`) lamp uit de selectie; `0` = weer allemaal.
    /// Na de laatste komt de eerste weer.
    pub fn step(&mut self, dir: i32) -> Option<u32> {
        let n = self.selection.len();
        if dir == 0 || n == 0 {
            self.single = None;
            return None;
        }
        let i = match self.single.filter(|i| *i < n) {
            None if dir > 0 => 0,
            None => n - 1,
            Some(i) if dir > 0 => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
        };
        self.single = Some(i);
        Some(self.selection[i])
    }

    /// Fan: zet een attribuut over de lampen uitgespreid, van `from` bij de
    /// eerste tot `to` bij de laatste (in de volgorde van selecteren).
    /// Lampen zonder dat attribuut tellen niet mee. Geeft het aantal lampen.
    pub fn fan(&mut self, show: &Show, attr: &Attribute, from: u16, to: u16) -> usize {
        // Met gekozen pixels loopt de fan over die pixels, lamp na lamp.
        let list: Vec<(u32, Attribute)> = self
            .active()
            .into_iter()
            .filter_map(|f| show.patch.get(f).map(|r| (f, self.targets(r.mode, attr))))
            .flat_map(|(f, t)| t.into_iter().map(move |a| (f, a)))
            .collect();
        let n = list.len();
        for (i, (f, a)) in list.into_iter().enumerate() {
            let t = if n < 2 { 0.5 } else { i as f64 / (n - 1) as f64 };
            let v = from as f64 + (to as f64 - from as f64) * t;
            let v = v.round().clamp(0.0, u16::MAX as f64) as u16;
            put(self.values.entry(f).or_default(), a, Value::Raw(v));
        }
        n
    }

    /// Selecteer precies deze armaturen (onbekende nummers vallen weg).
    pub fn select(&mut self, show: &Show, fixtures: &[u32]) {
        self.single = None;
        self.pixels.clear();
        self.selection.clear();
        for f in fixtures {
            if show.patch.get(*f).is_some() && !self.selection.contains(f) {
                self.selection.push(*f);
            }
        }
    }

    /// Eén armatuur aan of uit de selectie.
    pub fn toggle(&mut self, show: &Show, fixture: u32) {
        self.single = None;
        self.pixels.clear();
        if let Some(i) = self.selection.iter().position(|f| *f == fixture) {
            self.selection.remove(i);
        } else if show.patch.get(fixture).is_some() {
            self.selection.push(fixture);
        }
    }

    /// Zet een attribuut van de hele selectie. Armaturen zonder dat attribuut
    /// worden overgeslagen. Geeft het aantal armaturen dat is aangepast.
    pub fn set(&mut self, show: &Show, attr: &Attribute, value: Value) -> usize {
        let mut n = 0;
        for f in &self.active() {
            let Some(r) = show.patch.get(*f) else { continue };
            let targets = self.targets(r.mode, attr);
            if targets.is_empty() {
                continue;
            }
            for a in targets {
                put(self.values.entry(*f).or_default(), a, value);
            }
            n += 1;
        }
        n
    }

    /// Zet een attribuut van één armatuur (bijv. vanaf een fader in de lijst).
    pub fn set_one(&mut self, show: &Show, fixture: u32, attr: &Attribute, value: Value) -> bool {
        let Some(r) = show.patch.get(fixture) else { return false };
        if !r.mode.has(attr) {
            return false;
        }
        put(self.values.entry(fixture).or_default(), attr.clone(), value);
        true
    }

    /// Haalt een attribuut (of alles, bij `None`) van de selectie uit de programmer.
    pub fn release(&mut self, attr: Option<&Attribute>) {
        let pixels = self.pixels.clone();
        for f in &self.active() {
            if let Some(map) = self.values.get_mut(f) {
                map.retain(|k, _| {
                    let same = attr.is_none_or(|a| k == a || k.base() == a);
                    let chosen =
                        pixels.is_empty() || k.pixel().is_some_and(|p| pixels.contains(&p));
                    !(same && chosen)
                });
            }
        }
        self.values.retain(|_, m| !m.is_empty());
    }

    /// Past een preset toe op de selectie (alleen armaturen die erin staan).
    pub fn apply_preset(&mut self, show: &Show, id: u32) -> Result<usize, String> {
        let p = show
            .palettes
            .preset(id)
            .ok_or_else(|| tr!("preset {id} bestaat niet" => "preset {id} does not exist"))?;
        let mut n = 0;
        for f in &self.active() {
            let (Some(attrs), Some(r)) = (p.values.get(f), show.patch.get(*f)) else { continue };
            let value = Value::Preset { preset: id };
            let entry: std::collections::BTreeMap<_, _> = if self.pixels.is_empty() {
                attrs.keys().map(|a| (a.clone(), value)).collect()
            } else {
                // De kleur van de lamp uit de preset, alleen op de gekozen pixels.
                attrs
                    .keys()
                    .filter(|a| a.pixel().is_none() && a.per_pixel())
                    .flat_map(|a| self.targets(r.mode, a))
                    .map(|a| (a, value))
                    .collect()
            };
            if entry.is_empty() {
                continue;
            }
            overlay(self.values.entry(*f).or_default(), &entry);
            n += 1;
        }
        self.values.retain(|_, m| !m.is_empty());
        if n == 0 {
            return Err(
                tr!("preset {id} heeft geen waarden voor de geselecteerde armaturen" => "preset {id} has no values for the selected fixtures"),
            );
        }
        Ok(n)
    }

    /// Zet kleur, positie en beam van de selectie op de beginwaarden.
    pub fn home(&mut self, show: &Show) {
        for f in &self.active() {
            let Some(r) = show.patch.get(*f) else { continue };
            let entry = self.values.entry(*f).or_default();
            for a in r.mode.controls() {
                if a != Attribute::Dimmer {
                    let v = r.mode.default_of(&a);
                    put(entry, a, Value::Raw(v));
                }
            }
        }
        self.values.retain(|_, m| !m.is_empty());
    }

    /// Voert een commando van de commandoregel uit. Geeft een korte melding terug.
    pub fn run(&mut self, show: &Show, input: &str) -> Result<String, String> {
        match command::parse(input)? {
            Command::Clear => {
                self.clear();
                Ok(tr("Programmer leeg", "Programmer cleared").into())
            }
            Command::Apply { selection, action } => {
                if !selection.is_empty() {
                    let list = expand(show, &selection)?;
                    if list.is_empty() {
                        return Err(tr(
                            "geen gepatchte armaturen in deze selectie",
                            "no patched fixtures in this selection",
                        )
                        .into());
                    }
                    self.selection = list;
                    self.pixels.clear();
                    self.single = None;
                }
                if self.selection.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                let n = self.active().len();
                match action {
                    None => {
                        Ok(tr!("{n} armatuur/armaturen geselecteerd" => "{n} fixture(s) selected"))
                    }
                    Some(Action::Level(p)) => {
                        let v = Value::Raw(from_percent(p));
                        self.set(show, &Attribute::Dimmer, v);
                        Ok(tr!("{n} op {p}%" => "{n} at {p}%"))
                    }
                    Some(Action::Preset(id)) => {
                        let done = self.apply_preset(show, id)?;
                        let name =
                            show.palettes.preset(id).map(|p| p.name.clone()).unwrap_or_default();
                        Ok(
                            tr!("Preset {id} ({name}) op {done} armatuur/armaturen" => "Preset {id} ({name}) on {done} fixture(s)"),
                        )
                    }
                    Some(Action::Home) => {
                        self.home(show);
                        Ok(tr!("{n} naar de beginstand" => "{n} to default"))
                    }
                }
            }
        }
    }

    /// Waarden van een soort uit de programmer, uitgerekend, voor een preset.
    pub fn levels_for(&self, show: &Show, kind: PresetKind) -> crate::values::Levels {
        let all = show.palettes.resolve_all(&self.values);
        let only: Option<&[u32]> =
            if self.selection.is_empty() { None } else { Some(&self.selection) };
        crate::palette::Preset::take(kind, &all, only)
    }
}

/// Zet een selectie om naar armatuurnummers (alleen gepatchte armaturen).
pub fn expand(show: &Show, items: &[(bool, Item)]) -> Result<Vec<u32>, String> {
    let mut out: Vec<u32> = Vec::new();
    for (add, item) in items {
        let list: Vec<u32> = match item {
            Item::Fixture(n) => {
                if show.patch.get(*n).is_none() {
                    return Err(
                        tr!("armatuur {n} is niet gepatcht" => "fixture {n} is not patched"),
                    );
                }
                vec![*n]
            }
            Item::Range(a, b) => show
                .patch
                .fixtures
                .iter()
                .map(|f| f.number)
                .filter(|n| (a..=b).contains(&n))
                .collect(),
            Item::Group(g) => {
                let group = show
                    .palettes
                    .group(*g)
                    .ok_or_else(|| tr!("groep {g} bestaat niet" => "group {g} does not exist"))?;
                group.fixtures.iter().copied().filter(|n| show.patch.get(*n).is_some()).collect()
            }
        };
        if *add {
            for n in list {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        } else {
            out.retain(|n| !list.contains(n));
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::patch::PatchedFixture;

    pub(crate) fn test_show() -> Show {
        let mut show = Show::default();
        // 1-4 dimmers, 5-6 RGB
        for n in 1..=4 {
            show.patch
                .add(
                    PatchedFixture {
                        options: Default::default(),
                        number: n,
                        label: String::new(),
                        type_key: "sterklicht/dimmer".into(),
                        mode: "1-kanaals".into(),
                        universe: 1,
                        address: n as u16,
                    },
                    1,
                )
                .unwrap();
        }
        for n in 5..=6 {
            show.patch
                .add(
                    PatchedFixture {
                        options: Default::default(),
                        number: n,
                        label: String::new(),
                        type_key: "sterklicht/rgb".into(),
                        mode: "3-kanaals".into(),
                        universe: 1,
                        address: 10 + (n as u16 - 5) * 3,
                    },
                    1,
                )
                .unwrap();
        }
        show
    }

    #[test]
    fn commando_zet_intensiteit() {
        let show = test_show();
        let mut p = Programmer::default();
        p.run(&show, "1 thru 10 - 2 @ 50").unwrap();
        assert_eq!(p.selection, [1, 3, 4, 5, 6]);
        assert_eq!(p.values[&5][&Attribute::Dimmer], Value::Raw(from_percent(50.0)));
        assert!(!p.values.contains_key(&2));
        p.run(&show, "@ vol").unwrap();
        assert_eq!(p.values[&1][&Attribute::Dimmer], Value::Raw(u16::MAX));
        assert!(p.run(&show, "9 @ 5").unwrap_err().contains("niet gepatcht"));
        p.run(&show, "clear").unwrap();
        assert!(p.is_empty() && p.selection.is_empty());
        assert!(p.run(&show, "@ 5").unwrap_err().contains("selecteer eerst"));
    }

    #[test]
    fn kleur_alleen_op_armaturen_die_het_kunnen() {
        let show = test_show();
        let mut p = Programmer::default();
        p.select(&show, &[1, 5, 6, 99]);
        assert_eq!(p.selection, [1, 5, 6]);
        assert_eq!(p.set(&show, &Attribute::Red, Value::Raw(0)), 2);
        assert!(!p.values.contains_key(&1));
        p.release(Some(&Attribute::Red));
        assert!(p.is_empty());
    }

    #[test]
    fn groepen_en_presets_op_de_commandoregel() {
        let mut show = test_show();
        show.palettes.store_group(1, "RGB".into(), vec![6, 5]).unwrap();
        let mut p = Programmer::default();
        p.run(&show, "g 1").unwrap();
        assert_eq!(p.selection, [6, 5]);
        p.set(&show, &Attribute::Green, Value::Raw(0));
        let lv = p.levels_for(&show, PresetKind::Color);
        show.palettes.store_preset(1, "Magenta".into(), PresetKind::Color, lv, false).unwrap();
        let mut p2 = Programmer::default();
        p2.run(&show, "5 thru 6 + 1 p 1").unwrap();
        assert_eq!(p2.values[&5][&Attribute::Green], Value::Preset { preset: 1 });
        assert!(!p2.values.contains_key(&1));
        assert!(p2.run(&show, "1 p 1").unwrap_err().contains("geen waarden"));
        assert!(p2.run(&show, "p 9").unwrap_err().contains("bestaat niet"));
    }

    #[test]
    fn home_zet_beginwaarden_behalve_intensiteit() {
        let show = test_show();
        let mut p = Programmer::default();
        p.run(&show, "5 home").unwrap();
        assert_eq!(p.values[&5][&Attribute::Red], Value::Raw(u16::MAX));
        assert!(!p.values[&5].contains_key(&Attribute::Dimmer));
    }

    #[test]
    fn losse_pixels_kleuren() {
        let mut show = test_show();
        let t = crate::fixture::strip_type(4, "RGB", 100).unwrap();
        let (type_key, mode) = (t.key.clone(), t.modes[0].name.clone());
        show.patch.add_type(t).unwrap();
        let strip = PatchedFixture {
            options: Default::default(),
            number: 7,
            label: String::new(),
            type_key,
            mode,
            universe: 1,
            address: 100,
        };
        show.patch.add(strip, 1).unwrap();
        let (red, full) = (Attribute::Red, u16::MAX);
        let mut p = Programmer::default();
        p.select(&show, &[5, 7]);
        p.select_pixels(vec![3, 1, 3, 9]);
        assert_eq!(p.set(&show, &red, Value::Raw(5)), 1, "alleen de strip heeft pixels");
        let keys = |p: &Programmer| p.values[&7].keys().map(|a| a.key()).collect::<Vec<_>>();
        assert_eq!(keys(&p), ["px1:red", "px3:red"], "pixel 9 bestaat niet");
        assert!(!p.values.contains_key(&5));
        assert_eq!(p.fan(&show, &red, 0, full), 2);
        assert_eq!(p.values[&7][&red.at_pixel(3)], Value::Raw(full));
        // Een preset op alleen deze pixels blijft een verwijzing.
        let lv = crate::values::Levels::from([(7, [(red.clone(), 1234)].into())]);
        show.palettes.store_preset(1, "R".into(), PresetKind::Color, lv, false).unwrap();
        p.apply_preset(&show, 1).unwrap();
        let out = show.palettes.resolve_all(&p.values);
        assert_eq!(out[&7][&red.at_pixel(3)], 1234);
        p.select_pixels(vec![3]);
        p.release(Some(&red));
        assert_eq!(keys(&p), ["px1:red"]);
        // De hele lamp kleuren wist de losse pixels.
        p.select_pixels(vec![]);
        p.set(&show, &red, Value::Raw(1));
        assert_eq!(keys(&p), ["red"]);
        p.select_pixels(vec![1]);
        p.toggle(&show, 5);
        assert!(p.pixels.is_empty(), "nieuwe selectie: weer hele lampen");
    }

    #[test]
    fn volgende_vorige_en_fan() {
        let show = test_show();
        let mut p = Programmer::default();
        p.select(&show, &[1, 2, 3, 5]);
        assert_eq!(p.step(1), Some(1));
        assert_eq!(p.step(1), Some(2));
        p.set(&show, &Attribute::Dimmer, Value::Raw(100));
        assert_eq!(p.values.keys().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(p.step(-1), Some(1));
        assert_eq!(p.step(-1), Some(5));
        assert_eq!(p.step(1), Some(1));
        assert_eq!(p.step(0), None);
        assert_eq!(p.active(), [1, 2, 3, 5]);
        // Fan over de hele selectie: 0 bij de eerste, vol bij de laatste.
        assert_eq!(p.fan(&show, &Attribute::Dimmer, 0, u16::MAX), 4);
        assert_eq!(p.values[&1][&Attribute::Dimmer], Value::Raw(0));
        assert_eq!(p.values[&2][&Attribute::Dimmer], Value::Raw(21845));
        assert_eq!(p.values[&5][&Attribute::Dimmer], Value::Raw(u16::MAX));
        // Rood hebben alleen 5: die krijgt het midden.
        assert_eq!(p.fan(&show, &Attribute::Red, 0, 1000), 1);
        assert_eq!(p.values[&5][&Attribute::Red], Value::Raw(500));
        // Een nieuwe selectie zet volgende/vorige uit.
        p.step(1);
        p.toggle(&show, 6);
        assert_eq!(p.single, None);
    }
}
