//! Scèneknoppen: submasters die je met één tik aan- en uitzet, bedoeld voor
//! een tablet zonder faders (bijvoorbeeld op een school).
//!
//! Een knop laat zijn submaster in een paar seconden in- of uitlopen. In de
//! stand "Eén tegelijk" loopt de vorige scène uit terwijl de nieuwe inloopt;
//! in de stand "Samen" blijven ze over elkaar heen staan.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::fixture::{Attribute, FULL};
use crate::master::Submasters;
use crate::values::{align_pixels, Levels};

/// Langste in- en uitlooptijd, in seconden.
const MAX_FADE: f64 = 60.0;

/// Kleur van de knop op het scherm; heeft niets met het licht te maken.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneColor {
    #[default]
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Blue,
    Green,
    White,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneButton {
    /// De submaster die deze knop aan- en uitzet.
    pub sub: u32,
    #[serde(default)]
    pub color: SceneColor,
    /// Seconden om in of uit te lopen.
    #[serde(default = "default_fade")]
    pub fade: f64,
    /// Blijft altijd los: doet niet mee met "Eén tegelijk" (bijv. zaallicht).
    #[serde(default)]
    pub free: bool,
}

fn default_fade() -> f64 {
    2.0
}

fn yes() -> bool {
    true
}

/// De scèneknoppen van een show, op volgorde van het scherm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenes {
    #[serde(default)]
    pub buttons: Vec<SceneButton>,
    /// Begint in de stand "Eén tegelijk".
    #[serde(default = "yes")]
    pub single: bool,
}

impl Default for Scenes {
    fn default() -> Self {
        Self { buttons: Vec::new(), single: true }
    }
}

impl Scenes {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn get(&self, sub: u32) -> Option<&SceneButton> {
        self.buttons.iter().find(|b| b.sub == sub)
    }

    pub fn remove(&mut self, sub: u32) {
        self.buttons.retain(|b| b.sub != sub);
    }

    /// Kijkt na wat een scherm stuurt.
    pub fn checked(mut self, subs: &Submasters) -> Result<Self, String> {
        for (i, b) in self.buttons.iter_mut().enumerate() {
            let id = b.sub;
            let sub = subs.get(id).ok_or_else(
                || tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"),
            )?;
            if sub.group.is_some() {
                return Err(
                    tr!("submaster {id} is een groepsmaster en kan geen scèneknop zijn" => "submaster {id} is a group master and cannot be a scene button"),
                );
            }
            b.fade = if b.fade.is_finite() { b.fade.clamp(0.0, MAX_FADE) } else { default_fade() };
            if i >= 99 {
                return Err(tr(
                    "er passen 99 scèneknoppen in een show",
                    "a show holds 99 scene buttons",
                )
                .into());
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        self.buttons.retain(|b| seen.insert(b.sub));
        Ok(self)
    }
}

/// Zet scènes over de stand heen, in de volgorde waarin ze zijn aangezet.
///
/// Anders dan bij gewone submasters vloeit ook de kleur over: de laatste scène
/// wint, naar rato van zijn stand. De intensiteit van overvloeiende scènes telt
/// op tot hooguit de felste, zodat een lamp die in beide zit niet inzakt.
pub fn apply_scenes(base: &mut Levels, scenes: Vec<(Levels, u16)>) {
    // Per lamp: som en hoogste intensiteit van de scènes tot nu toe.
    let mut light: std::collections::BTreeMap<u32, (u32, u16)> = Default::default();
    for (content, level) in scenes {
        if level == 0 {
            continue;
        }
        let share = level as f64 / FULL as f64;
        for (f, mut attrs) in content {
            let Some(entry) = base.get_mut(&f) else { continue };
            attrs.retain(|a, _| entry.contains_key(a.base()));
            let dimmer = attrs.remove(&Attribute::Dimmer);
            // Is de lamp nog donker, dan begint hij meteen in de goede kleur.
            let lit = light.get(&f).is_some_and(|l| l.0 > 0)
                || entry.get(&Attribute::Dimmer).is_none_or(|d| *d > 0);
            if lit {
                // Alleen de attributen van deze scène, zodat de rest blijft staan.
                let mut to = entry.clone();
                crate::values::overlay(&mut to, &attrs);
                align_pixels(entry, &mut to);
                for (a, v) in to {
                    let old = entry.get(&a).copied().unwrap_or(v);
                    entry.insert(a, (old as f64 + (v as f64 - old as f64) * share).round() as u16);
                }
            } else {
                crate::values::overlay(entry, &attrs);
            }
            if let Some(d) = dimmer {
                let l = light.entry(f).or_default();
                l.0 += d as u32 * level as u32 / FULL as u32;
                l.1 = l.1.max(d);
            }
        }
    }
    for (f, (sum, top)) in light {
        if let Some(d) = base.get_mut(&f).and_then(|e| e.get_mut(&Attribute::Dimmer)) {
            *d = (*d).max(sum.min(top as u32) as u16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(dimmer: u16, red: u16, blue: u16) -> Levels {
        let mut l = Levels::new();
        let e = l.entry(1).or_default();
        e.insert(Attribute::Dimmer, dimmer);
        e.insert(Attribute::Red, red);
        e.insert(Attribute::Blue, blue);
        l
    }

    fn at(scenes: Vec<(Levels, u16)>) -> (u16, u16, u16) {
        let mut l = lamp(0, 7, 7);
        apply_scenes(&mut l, scenes);
        let e = &l[&1];
        (e[&Attribute::Dimmer], e[&Attribute::Red], e[&Attribute::Blue])
    }

    #[test]
    fn overvloeien_zonder_dip() {
        let (red, blue) = (lamp(FULL, FULL, 0), lamp(FULL, 0, FULL));
        assert_eq!(at(vec![(red.clone(), FULL)]), (FULL, FULL, 0));
        // Inlopen vanuit donker: meteen de goede kleur.
        assert_eq!(at(vec![(red.clone(), 6554)]), (6554, FULL, 0));
        // Halverwege de wissel blijft de lamp vol en loopt de kleur over.
        let half = FULL / 2;
        let (d, r, b) = at(vec![(red.clone(), half + 1), (blue.clone(), half)]);
        assert!(d >= FULL - 2, "{d}");
        assert!(r.abs_diff(half) < 3 && b.abs_diff(half) < 3, "{r} {b}");
        // Samen: de laatste bepaalt de kleur, felheid nooit boven de felste.
        assert_eq!(at(vec![(red, FULL), (blue, FULL)]), (FULL, 0, FULL));
        assert_eq!(at(vec![(lamp(30000, 1, 1), FULL), (lamp(20000, 2, 2), FULL)]).0, 30000);
    }

    #[test]
    fn lamp_die_donker_was_mengt_niet() {
        // Scène 1 heeft de lamp op 0 in rood; scène 2 zet hem blauw aan.
        let v = at(vec![(lamp(0, FULL, 0), FULL), (lamp(FULL, 0, FULL), 6554)]);
        assert_eq!(v, (6554, 0, FULL));
    }

    #[test]
    fn controle() {
        let subs = Submasters::default();
        let s: Scenes = serde_json::from_str(r#"{"buttons":[{"sub":1}]}"#).unwrap();
        assert!(s.single && s.buttons[0].fade == 2.0);
        assert!(s.checked(&subs).is_err());
        assert!(serde_json::from_str::<Scenes>("{}").unwrap().is_default());
    }
}
