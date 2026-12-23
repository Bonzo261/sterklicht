//! Groepen en presets.
//!
//! - Een **groep** is een benoemde selectie armaturen, in een vaste volgorde
//!   (bijv. "Front" of "Moving heads").
//! - Een **preset** bewaart waarden van één soort (intensiteit, kleur, positie
//!   of beam) per armatuur. Een cue verwijst naar de preset; pas je de preset
//!   aan, dan veranderen alle cues die hem gebruiken mee.

use std::collections::BTreeMap;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

use crate::fixture::{Attribute, Group as AttrGroup};
use crate::values::{Levels, Value, Values};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureGroup {
    pub id: u32,
    pub name: String,
    /// Armatuurnummers, in volgorde.
    pub fixtures: Vec<u32>,
}

/// Soort preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetKind {
    Intensity,
    Color,
    Position,
    Beam,
}

impl PresetKind {
    /// Hoort dit attribuut in dit soort preset?
    pub fn covers(self, a: &Attribute) -> bool {
        matches!(
            (self, a.group()),
            (PresetKind::Intensity, AttrGroup::Intensity)
                | (PresetKind::Color, AttrGroup::Color)
                | (PresetKind::Position, AttrGroup::Position)
                | (PresetKind::Beam, AttrGroup::Beam)
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            PresetKind::Intensity => tr("Intensiteit", "Intensity"),
            PresetKind::Color => tr("Kleur", "Colour"),
            PresetKind::Position => tr("Positie", "Position"),
            PresetKind::Beam => "Beam",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: u32,
    pub name: String,
    pub kind: PresetKind,
    /// Waarden per armatuur. Altijd directe waarden, nooit een andere preset.
    pub values: Levels,
}

impl Preset {
    /// Waarde voor één armatuur en attribuut.
    pub fn get(&self, fixture: u32, a: &Attribute) -> Option<u16> {
        let m = self.values.get(&fixture)?;
        m.get(a).or_else(|| if a.is_color_mix() { m.get(a.base()) } else { None }).copied()
    }

    /// Maakt de waarden voor een preset uit (uitgerekende) programmerwaarden:
    /// alleen attributen van de juiste soort.
    pub fn take(kind: PresetKind, from: &Levels, only: Option<&[u32]>) -> Levels {
        let mut out = Levels::new();
        for (f, attrs) in from {
            if only.is_some_and(|o| !o.contains(f)) {
                continue;
            }
            let picked: BTreeMap<Attribute, u16> = attrs
                .iter()
                .filter(|(a, _)| kind.covers(a))
                .map(|(a, v)| (a.clone(), *v))
                .collect();
            if !picked.is_empty() {
                out.insert(*f, picked);
            }
        }
        out
    }
}

/// Alle groepen en presets van een show.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palettes {
    #[serde(default)]
    pub groups: Vec<FixtureGroup>,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

impl Palettes {
    pub fn group(&self, id: u32) -> Option<&FixtureGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn preset(&self, id: u32) -> Option<&Preset> {
        self.presets.iter().find(|p| p.id == id)
    }

    /// Bewaart een groep onder `id` (vervangt een bestaande).
    pub fn store_group(&mut self, id: u32, name: String, fixtures: Vec<u32>) -> Result<(), String> {
        if id == 0 {
            return Err(tr("groepnummers beginnen bij 1", "group numbers start at 1").into());
        }
        if fixtures.is_empty() {
            return Err(tr(
                "selecteer eerst armaturen voor de groep",
                "select fixtures for the group first",
            )
            .into());
        }
        let name = if name.trim().is_empty() { tr!("Groep {id}" => "Group {id}") } else { name };
        self.groups.retain(|g| g.id != id);
        self.groups.push(FixtureGroup { id, name, fixtures });
        self.groups.sort_by_key(|g| g.id);
        Ok(())
    }

    /// Bewaart of vervangt preset `id`. Bij `merge` blijven bestaande waarden
    /// van andere armaturen staan.
    pub fn store_preset(
        &mut self,
        id: u32,
        name: String,
        kind: PresetKind,
        values: Levels,
        merge: bool,
    ) -> Result<(), String> {
        if id == 0 {
            return Err(tr("presetnummers beginnen bij 1", "preset numbers start at 1").into());
        }
        if values.is_empty() {
            return Err(tr!(
                "er staan geen {}-waarden in de programmer om te bewaren" => "there are no {} values in the programmer to store",
                kind.label().to_lowercase()
            ));
        }
        if let Some(p) = self.presets.iter_mut().find(|p| p.id == id) {
            if p.kind != kind {
                return Err(
                    tr!("preset {id} is een {}-preset" => "preset {id} is a {} preset", p.kind.label().to_lowercase()),
                );
            }
            if !name.trim().is_empty() {
                p.name = name;
            }
            if merge {
                for (f, attrs) in values {
                    crate::values::overlay(p.values.entry(f).or_default(), &attrs);
                }
            } else {
                p.values = values;
            }
            return Ok(());
        }
        let name = if name.trim().is_empty() { format!("{} {id}", kind.label()) } else { name };
        self.presets.push(Preset { id, name, kind, values });
        self.presets.sort_by_key(|p| p.id);
        Ok(())
    }

    /// Volgend vrij nummer voor een preset.
    pub fn next_preset_id(&self) -> u32 {
        self.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }

    pub fn next_group_id(&self) -> u32 {
        self.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1
    }

    /// Rekent een waarde uit. Een preset zonder waarde voor deze armatuur geeft `None`.
    pub fn resolve(&self, fixture: u32, a: &Attribute, v: Value) -> Option<u16> {
        match v {
            Value::Raw(x) => Some(x),
            Value::Preset { preset } => self.preset(preset)?.get(fixture, a),
        }
    }

    /// Rekent alle waarden uit.
    pub fn resolve_all(&self, values: &Values) -> Levels {
        let mut out = Levels::new();
        for (f, attrs) in values {
            for (a, v) in attrs {
                if let Some(x) = self.resolve(*f, a, *v) {
                    out.entry(*f).or_default().insert(a.clone(), x);
                }
            }
        }
        out
    }

    /// Is deze preset nog ergens in gebruik?
    pub fn preset_used_in(&self, id: u32, values: &Values) -> bool {
        values.values().any(|a| a.values().any(|v| *v == Value::Preset { preset: id }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(list: &[(u32, Attribute, u16)]) -> Levels {
        let mut l = Levels::new();
        for (f, a, v) in list {
            l.entry(*f).or_default().insert(a.clone(), *v);
        }
        l
    }

    #[test]
    fn preset_neemt_alleen_de_eigen_soort() {
        let from = levels(&[
            (1, Attribute::Dimmer, 100),
            (1, Attribute::Red, 200),
            (2, Attribute::Pan, 300),
        ]);
        let color = Preset::take(PresetKind::Color, &from, None);
        assert_eq!(color, levels(&[(1, Attribute::Red, 200)]));
        let pos = Preset::take(PresetKind::Position, &from, Some(&[1]));
        assert!(pos.is_empty());
    }

    #[test]
    fn preset_bijwerken_verandert_de_uitkomst() {
        let mut p = Palettes::default();
        p.store_preset(
            1,
            "Blauw".into(),
            PresetKind::Color,
            levels(&[(1, Attribute::Blue, 9)]),
            false,
        )
        .unwrap();
        let mut cue = Values::new();
        cue.entry(1).or_default().insert(Attribute::Blue, Value::Preset { preset: 1 });
        assert_eq!(p.resolve_all(&cue), levels(&[(1, Attribute::Blue, 9)]));
        p.store_preset(
            1,
            String::new(),
            PresetKind::Color,
            levels(&[(1, Attribute::Blue, 50)]),
            true,
        )
        .unwrap();
        assert_eq!(p.resolve_all(&cue), levels(&[(1, Attribute::Blue, 50)]));
        assert_eq!(p.preset(1).unwrap().name, "Blauw");
        assert!(p.preset_used_in(1, &cue));
        // Andere soort onder hetzelfde nummer mag niet.
        assert!(p
            .store_preset(
                1,
                String::new(),
                PresetKind::Beam,
                levels(&[(1, Attribute::Gobo, 1)]),
                false
            )
            .is_err());
    }

    #[test]
    fn groepen() {
        let mut p = Palettes::default();
        assert!(p.store_group(1, "Front".into(), vec![]).is_err());
        p.store_group(2, String::new(), vec![3, 1, 2]).unwrap();
        assert_eq!(p.group(2).unwrap().name, "Groep 2");
        assert_eq!(p.group(2).unwrap().fixtures, [3, 1, 2]);
        assert_eq!(p.next_group_id(), 3);
    }
}
