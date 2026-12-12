//! De programmer: hier zet je armaturen klaar voordat je een cue opslaat.
//!
//! Waarden in de programmer gaan altijd voor de cuelijst ("LTP"): wat je hier
//! zet, zie je meteen op het toneel. Met `clear` gaat de programmer leeg en
//! neemt de cuelijst het weer over.

use serde::Serialize;

use crate::command::{self, Action, Command, Item};
use crate::file::Show;
use crate::fixture::Attribute;
use crate::palette::PresetKind;
use crate::values::{from_percent, Value, Values};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Programmer {
    /// Geselecteerde armaturen, in de volgorde van selecteren.
    pub selection: Vec<u32>,
    pub values: Values,
}

impl Programmer {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Alles leeg (selectie en waarden).
    pub fn clear(&mut self) {
        self.selection.clear();
        self.values.clear();
    }

    /// Selecteer precies deze armaturen (onbekende nummers vallen weg).
    pub fn select(&mut self, show: &Show, fixtures: &[u32]) {
        self.selection.clear();
        for f in fixtures {
            if show.patch.get(*f).is_some() && !self.selection.contains(f) {
                self.selection.push(*f);
            }
        }
    }

    /// Eén armatuur aan of uit de selectie.
    pub fn toggle(&mut self, show: &Show, fixture: u32) {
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
        for f in &self.selection {
            let Some(r) = show.patch.get(*f) else { continue };
            if !r.mode.controls().contains(attr) {
                continue;
            }
            self.values.entry(*f).or_default().insert(attr.clone(), value);
            n += 1;
        }
        n
    }

    /// Zet een attribuut van één armatuur (bijv. vanaf een fader in de lijst).
    pub fn set_one(&mut self, show: &Show, fixture: u32, attr: &Attribute, value: Value) -> bool {
        let Some(r) = show.patch.get(fixture) else { return false };
        if !r.mode.controls().contains(attr) {
            return false;
        }
        self.values.entry(fixture).or_default().insert(attr.clone(), value);
        true
    }

    /// Haalt een attribuut (of alles, bij `None`) van de selectie uit de programmer.
    pub fn release(&mut self, attr: Option<&Attribute>) {
        for f in &self.selection {
            if let Some(map) = self.values.get_mut(f) {
                match attr {
                    Some(a) => {
                        map.remove(a);
                    }
                    None => map.clear(),
                }
            }
        }
        self.values.retain(|_, m| !m.is_empty());
    }

    /// Past een preset toe op de selectie (alleen armaturen die erin staan).
    pub fn apply_preset(&mut self, show: &Show, id: u32) -> Result<usize, String> {
        let p = show.palettes.preset(id).ok_or_else(|| format!("preset {id} bestaat niet"))?;
        let mut n = 0;
        for f in &self.selection {
            let Some(attrs) = p.values.get(f) else { continue };
            let entry = self.values.entry(*f).or_default();
            for a in attrs.keys() {
                entry.insert(a.clone(), Value::Preset { preset: id });
            }
            n += 1;
        }
        self.values.retain(|_, m| !m.is_empty());
        if n == 0 {
            return Err(format!("preset {id} heeft geen waarden voor de geselecteerde armaturen"));
        }
        Ok(n)
    }

    /// Zet kleur, positie en beam van de selectie op de beginwaarden.
    pub fn home(&mut self, show: &Show) {
        for f in &self.selection {
            let Some(r) = show.patch.get(*f) else { continue };
            let entry = self.values.entry(*f).or_default();
            for a in r.mode.controls() {
                if a != Attribute::Dimmer {
                    let v = r.mode.default_of(&a);
                    entry.insert(a, Value::Raw(v));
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
                Ok("Programmer leeg".into())
            }
            Command::Apply { selection, action } => {
                if !selection.is_empty() {
                    let list = expand(show, &selection)?;
                    if list.is_empty() {
                        return Err("geen gepatchte armaturen in deze selectie".into());
                    }
                    self.selection = list;
                }
                if self.selection.is_empty() {
                    return Err("selecteer eerst armaturen".into());
                }
                let n = self.selection.len();
                match action {
                    None => Ok(format!("{n} armatuur/armaturen geselecteerd")),
                    Some(Action::Level(p)) => {
                        let v = Value::Raw(from_percent(p));
                        self.set(show, &Attribute::Dimmer, v);
                        Ok(format!("{n} op {p}%"))
                    }
                    Some(Action::Preset(id)) => {
                        let done = self.apply_preset(show, id)?;
                        let name =
                            show.palettes.preset(id).map(|p| p.name.clone()).unwrap_or_default();
                        Ok(format!("Preset {id} ({name}) op {done} armatuur/armaturen"))
                    }
                    Some(Action::Home) => {
                        self.home(show);
                        Ok(format!("{n} naar de beginstand"))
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
                    return Err(format!("armatuur {n} is niet gepatcht"));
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
                let group =
                    show.palettes.group(*g).ok_or_else(|| format!("groep {g} bestaat niet"))?;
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
}
