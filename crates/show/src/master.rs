//! Submasters, grandmaster en blackout.
//!
//! - Een **submaster** is een fader met een vaste inhoud (bijv. "Zaallicht" of
//!   "Werklicht"). Intensiteit telt op als de hoogste waarde wint (HTP) en
//!   schaalt mee met de fader; kleur en positie gelden zodra de fader boven 0
//!   staat.
//! - De **grandmaster** schaalt alle intensiteit; **blackout** zet alles uit.
//!   Kleur en positie blijven gewoon staan, zodat het licht na een blackout
//!   precies terugkomt.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use sterklicht_core::CHANNELS;

use crate::effect::Effect;
use crate::fixture::{Attribute, FULL};
use crate::palette::Palettes;
use crate::values::{Levels, Values};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Submaster {
    pub id: u32,
    pub name: String,
    pub values: Values,
    /// Effecten op deze fader: de fader bepaalt hoe sterk ze meedoen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    /// Cuelijst-fader: deze fader speelt een eigen cuelijst (met eigen GO en
    /// Back) in plaats van vaste waarden. De fader is dan de sterkte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cues: Option<crate::cue::CueList>,
    /// Groepsmaster: deze fader dimt de lampen van een groep, bovenop alles.
    /// Staat standaard op vol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

/// Alle submasters van een show.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Submasters {
    #[serde(default)]
    pub list: Vec<Submaster>,
}

impl Submasters {
    pub fn get(&self, id: u32) -> Option<&Submaster> {
        self.list.iter().find(|s| s.id == id)
    }

    /// Bewaart waarden op submaster `id` (vervangt de inhoud, of voegt toe bij `merge`).
    pub fn store(
        &mut self,
        id: u32,
        name: String,
        values: Values,
        effects: Vec<Effect>,
        merge: bool,
    ) -> Result<(), String> {
        if id == 0 || id > 99 {
            return Err(tr("submasters gaan van 1 tot 99", "submasters go from 1 to 99").into());
        }
        if values.is_empty() && effects.is_empty() {
            return Err(tr(
                "de programmer is leeg; zet eerst iets klaar",
                "the programmer is empty; set something up first",
            )
            .into());
        }
        if let Some(s) = self.list.iter_mut().find(|s| s.id == id) {
            if s.cues.is_some() {
                return Err(tr!(
                    "submaster {id} is een cuelijst-fader; neem daar een cue op in plaats van waarden" => "submaster {id} is a cue list fader; record a cue on it instead of values"
                ));
            }
            if s.group.is_some() {
                return Err(
                    tr!("submaster {id} is een groepsmaster; kies een ander nummer" => "submaster {id} is a group master; choose another number"),
                );
            }
            if !name.trim().is_empty() {
                s.name = name;
            }
            if merge {
                crate::values::merge(&mut s.values, &values);
                crate::cue::merge_effects(&mut s.effects, &effects);
            } else {
                s.values = values;
                s.effects = effects;
            }
            return Ok(());
        }
        let name = if name.trim().is_empty() { format!("Sub {id}") } else { name };
        self.list.push(Submaster { id, name, values, effects, cues: None, group: None });
        self.list.sort_by_key(|s| s.id);
        Ok(())
    }

    /// Maakt een lege cuelijst-fader.
    pub fn add_list(&mut self, id: u32, name: String) -> Result<(), String> {
        if id == 0 || id > 99 {
            return Err(tr("submasters gaan van 1 tot 99", "submasters go from 1 to 99").into());
        }
        if self.get(id).is_some() {
            return Err(
                tr!("submaster {id} bestaat al; kies een ander nummer" => "submaster {id} already exists; choose another number"),
            );
        }
        let name =
            if name.trim().is_empty() { tr!("Cuelijst {id}" => "Cue list {id}") } else { name };
        self.list.push(Submaster {
            id,
            name,
            values: Values::new(),
            effects: Vec::new(),
            cues: Some(crate::cue::CueList::default()),
            group: None,
        });
        self.list.sort_by_key(|s| s.id);
        Ok(())
    }

    /// Maakt een groepsmaster voor groep `group`.
    pub fn add_group_master(&mut self, id: u32, group: u32, name: String) -> Result<(), String> {
        if id == 0 || id > 99 {
            return Err(tr("submasters gaan van 1 tot 99", "submasters go from 1 to 99").into());
        }
        if self.get(id).is_some() {
            return Err(
                tr!("submaster {id} bestaat al; kies een ander nummer" => "submaster {id} already exists; choose another number"),
            );
        }
        let name =
            if name.trim().is_empty() { tr!("Groep {group}" => "Group {group}") } else { name };
        self.list.push(Submaster {
            id,
            name,
            values: Values::new(),
            effects: Vec::new(),
            cues: None,
            group: Some(group),
        });
        self.list.sort_by_key(|s| s.id);
        Ok(())
    }

    /// De cuelijst van fader `id` (als het een cuelijst-fader is).
    pub fn list_mut(&mut self, id: u32) -> Result<&mut crate::cue::CueList, String> {
        self.list
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"))?
            .cues
            .as_mut()
            .ok_or_else(|| tr!("submaster {id} is geen cuelijst-fader" => "submaster {id} is not a cue list fader"))
    }

    /// Hoogste effect-id op de submasters.
    pub fn max_effect_id(&self) -> u32 {
        self.list
            .iter()
            .flat_map(|s| {
                s.effects.iter().map(|e| e.id).chain(s.cues.as_ref().map(|c| c.max_effect_id()))
            })
            .max()
            .unwrap_or(0)
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let n = self.list.len();
        self.list.retain(|s| s.id != id);
        n != self.list.len()
    }

    pub fn uses_preset(&self, id: u32) -> Option<u32> {
        self.list
            .iter()
            .find(|s| {
                s.values
                    .values()
                    .any(|m| m.values().any(|v| *v == crate::values::Value::Preset { preset: id }))
                    || s.cues.as_ref().is_some_and(|c| c.uses_preset(id).is_some())
            })
            .map(|s| s.id)
    }
}

/// Zet de submasters over de cuelijst heen. `levels` per submaster: 0..=65535.
pub fn apply_submasters(
    base: &mut Levels,
    subs: &Submasters,
    faders: &dyn Fn(u32) -> u16,
    palettes: &Palettes,
) {
    for s in &subs.list {
        let level = faders(s.id);
        if level == 0 {
            continue;
        }
        apply_fader(base, palettes.resolve_all(&s.values), level);
    }
}

/// Zet uitgerekende waarden van één fader over de stand heen: intensiteit HTP
/// en geschaald met de fader, de rest LTP.
pub fn apply_fader(base: &mut Levels, content: Levels, level: u16) {
    if level == 0 {
        return;
    }
    for (f, attrs) in content {
        let Some(entry) = base.get_mut(&f) else { continue };
        for (a, v) in attrs {
            if !entry.contains_key(a.base()) {
                continue;
            }
            if a == Attribute::Dimmer {
                let scaled = (v as u32 * level as u32 / FULL as u32) as u16;
                let cur = entry.get(&a).copied().unwrap_or(0);
                entry.insert(a, cur.max(scaled));
            } else {
                crate::values::put(entry, a, v);
            }
        }
    }
}

/// Groepsmasters: elke fader schaalt de intensiteit van de lampen in zijn
/// groep. Staan er meer op dezelfde lamp, dan tellen ze allemaal mee.
pub fn apply_group_masters(
    levels: &mut Levels,
    subs: &Submasters,
    faders: &dyn Fn(u32) -> u16,
    palettes: &Palettes,
) {
    for s in &subs.list {
        let Some(g) = s.group.and_then(|g| palettes.group(g)) else { continue };
        let level = faders(s.id);
        if level == FULL {
            continue;
        }
        for f in &g.fixtures {
            if let Some(d) = levels.get_mut(f).and_then(|a| a.get_mut(&Attribute::Dimmer)) {
                *d = (*d as u32 * level as u32 / FULL as u32) as u16;
            }
        }
    }
}

/// Grandmaster en blackout op de armaturen.
pub fn apply_master(levels: &mut Levels, grandmaster: u16, blackout: bool) {
    if grandmaster == FULL && !blackout {
        return;
    }
    for attrs in levels.values_mut() {
        if let Some(d) = attrs.get_mut(&Attribute::Dimmer) {
            *d = if blackout { 0 } else { (*d as u32 * grandmaster as u32 / FULL as u32) as u16 };
        }
    }
}

/// Grandmaster en blackout op de losse kanalen (die gelden als dimmers).
pub fn scale_direct(frames: &mut [(u16, [u8; CHANNELS])], grandmaster: u16, blackout: bool) {
    if grandmaster == FULL && !blackout {
        return;
    }
    for (_, data) in frames.iter_mut() {
        for b in data.iter_mut() {
            *b = if blackout { 0 } else { (*b as u32 * grandmaster as u32 / FULL as u32) as u8 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::Value;

    fn base() -> Levels {
        let mut l = Levels::new();
        l.entry(1).or_default().insert(Attribute::Dimmer, 1000);
        l.entry(1).or_default().insert(Attribute::Red, 5);
        l.entry(2).or_default().insert(Attribute::Dimmer, 0);
        l
    }

    #[test]
    fn submaster_htp_en_ltp() {
        let mut subs = Submasters::default();
        let mut v = Values::new();
        v.entry(1).or_default().insert(Attribute::Dimmer, Value::Raw(FULL));
        v.entry(1).or_default().insert(Attribute::Red, Value::Raw(99));
        v.entry(2).or_default().insert(Attribute::Dimmer, Value::Raw(FULL));
        subs.store(1, String::new(), v, vec![], false).unwrap();
        assert_eq!(subs.get(1).unwrap().name, "Sub 1");
        let p = Palettes::default();

        let mut l = base();
        apply_submasters(&mut l, &subs, &|_| 0, &p);
        assert_eq!(l, base(), "fader op 0 doet niets");

        let mut l = base();
        apply_submasters(&mut l, &subs, &|_| FULL / 2, &p);
        assert_eq!(l[&2][&Attribute::Dimmer], FULL / 2);
        assert_eq!(l[&1][&Attribute::Dimmer], FULL / 2, "hoogste wint");
        assert_eq!(l[&1][&Attribute::Red], 99);

        let mut l = base();
        apply_submasters(&mut l, &subs, &|_| 10, &p);
        assert_eq!(l[&1][&Attribute::Dimmer], 1000, "cuelijst is hoger");
    }

    #[test]
    fn grandmaster_en_blackout() {
        let mut l = base();
        apply_master(&mut l, FULL / 2, false);
        assert_eq!(l[&1][&Attribute::Dimmer], 499);
        assert_eq!(l[&1][&Attribute::Red], 5, "kleur blijft");
        apply_master(&mut l, FULL, true);
        assert_eq!(l[&1][&Attribute::Dimmer], 0);
        let mut frames = vec![(1u16, [200u8; CHANNELS])];
        scale_direct(&mut frames, FULL / 2, false);
        assert_eq!(frames[0].1[0], 99);
        scale_direct(&mut frames, FULL, true);
        assert_eq!(frames[0].1[0], 0);
    }

    #[test]
    fn grenzen() {
        let mut s = Submasters::default();
        assert!(s.store(0, String::new(), Values::new(), vec![], false).is_err());
        assert!(s
            .store(1, String::new(), Values::new(), vec![], false)
            .unwrap_err()
            .contains("leeg"));
        assert!(!s.remove(1));
    }
}
