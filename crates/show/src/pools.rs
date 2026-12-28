//! Vaste plekken in de rasters van het tabblad Presets.
//!
//! Elk raster (groepen, een soort preset, macro's) heeft genummerde plekken.
//! De plek staat los van het nummer van de preset: verplaatsen verandert niets
//! aan cues, panelen of de commandoregel. Een lege plek blijft leeg.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::palette::PresetKind;

/// Hoogste plek in een raster.
pub const MAX_PLACE: u32 = 999;

/// Welk raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pool {
    Group,
    Intensity,
    Color,
    Position,
    Beam,
    Macro,
}

impl From<PresetKind> for Pool {
    fn from(k: PresetKind) -> Self {
        match k {
            PresetKind::Intensity => Pool::Intensity,
            PresetKind::Color => Pool::Color,
            PresetKind::Position => Pool::Position,
            PresetKind::Beam => Pool::Beam,
        }
    }
}

/// Per raster: plek → nummer van de groep, preset of macro.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Places(BTreeMap<Pool, BTreeMap<u32, u32>>);

impl Places {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Wat er op deze plek staat.
    pub fn at(&self, pool: Pool, place: u32) -> Option<u32> {
        self.0.get(&pool)?.get(&place).copied()
    }

    /// Houdt het raster gelijk aan `ids`: wat niet meer bestaat gaat weg, wat
    /// nog geen plek heeft komt op de eerste lege.
    pub fn tidy(&mut self, pool: Pool, ids: &[u32]) {
        let map = self.0.entry(pool).or_default();
        let mut seen = std::collections::BTreeSet::new();
        map.retain(|place, id| {
            (1..=MAX_PLACE).contains(place) && ids.contains(id) && seen.insert(*id)
        });
        let mut free = 1;
        for id in ids.iter().filter(|i| !seen.contains(i)) {
            while map.contains_key(&free) {
                free += 1;
            }
            map.insert(free, *id);
        }
        if map.is_empty() {
            self.0.remove(&pool);
        }
    }

    /// Zet iets nieuws op een lege plek. Staat het al ergens, of is de plek
    /// bezet, dan verandert er niets.
    pub fn put(&mut self, pool: Pool, place: u32, id: u32) {
        let map = self.0.entry(pool).or_default();
        if (1..=MAX_PLACE).contains(&place)
            && !map.contains_key(&place)
            && !map.values().any(|x| *x == id)
        {
            map.insert(place, id);
        }
    }

    /// Verplaatst naar een andere plek. Staat daar al iets, dan wisselen ze.
    pub fn shift(&mut self, pool: Pool, from: u32, to: u32) -> Result<(), String> {
        if !(1..=MAX_PLACE).contains(&to) {
            return Err(
                tr!("kies een plek van 1 tot {MAX_PLACE}" => "choose a place from 1 to {MAX_PLACE}"),
            );
        }
        let map = self.0.entry(pool).or_default();
        let id = map
            .remove(&from)
            .ok_or_else(|| tr("op deze plek staat niets", "there is nothing in this place"))?;
        if let Some(other) = map.insert(to, id) {
            if from != to {
                map.insert(from, other);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vaste_plekken() {
        let mut p = Places::default();
        p.tidy(Pool::Color, &[1, 4, 7]);
        assert_eq!([1, 2, 3].map(|n| p.at(Pool::Color, n)), [Some(1), Some(4), Some(7)]);
        // Weg: de rest blijft staan en de plek blijft leeg.
        p.tidy(Pool::Color, &[1, 7]);
        assert_eq!([1, 2, 3].map(|n| p.at(Pool::Color, n)), [Some(1), None, Some(7)]);
        // Nieuw op een gekozen plek; een bezette plek wordt niet overschreven.
        p.put(Pool::Color, 9, 8);
        p.put(Pool::Color, 1, 9);
        p.tidy(Pool::Color, &[1, 7, 8, 9]);
        assert_eq!([1, 2, 9].map(|n| p.at(Pool::Color, n)), [Some(1), Some(9), Some(8)]);
        assert_eq!(p.at(Pool::Beam, 1), None);
    }

    #[test]
    fn verplaatsen_en_wisselen() {
        let mut p = Places::default();
        p.tidy(Pool::Group, &[1, 2]);
        p.shift(Pool::Group, 1, 5).unwrap();
        assert_eq!([1, 2, 5].map(|n| p.at(Pool::Group, n)), [None, Some(2), Some(1)]);
        p.shift(Pool::Group, 5, 2).unwrap();
        assert_eq!([2, 5].map(|n| p.at(Pool::Group, n)), [Some(1), Some(2)]);
        p.shift(Pool::Group, 2, 2).unwrap();
        assert_eq!(p.at(Pool::Group, 2), Some(1));
        assert!(p.shift(Pool::Group, 1, 3).is_err());
        assert!(p.shift(Pool::Group, 2, 0).is_err());
        assert_eq!(p.at(Pool::Group, 2), Some(1));
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Places>(&text).unwrap(), p);
    }
}
