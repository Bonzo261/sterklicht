//! Waarden van armaturen, zoals de programmer en cues ze bewaren.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::fixture::{Attribute, FULL};

/// Een waarde: direct (0..=65535) of een verwijzing naar een preset. Een cue
/// die een preset gebruikt, verandert mee als je de preset aanpast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Raw(u16),
    Preset { preset: u32 },
}

/// Per armatuur(nummer) per attribuut een waarde.
pub type Values = BTreeMap<u32, BTreeMap<Attribute, Value>>;

/// Uitgerekende waarden (presets opgezocht).
pub type Levels = BTreeMap<u32, BTreeMap<Attribute, u16>>;

/// Procent (0..=100) naar een 16-bits waarde.
pub fn from_percent(p: f64) -> u16 {
    (p.clamp(0.0, 100.0) / 100.0 * FULL as f64).round() as u16
}

/// 16-bits waarde naar procent, afgerond.
pub fn to_percent(v: u16) -> u8 {
    ((v as f64) / FULL as f64 * 100.0).round() as u8
}

/// Zet waarden van één lamp over andere heen. Een kleur voor de hele lamp wist
/// de eigen kleur van zijn pixels; de intensiteit van pixels blijft, want die
/// telt binnen de intensiteit van de lamp.
pub fn overlay<T: Copy>(base: &mut BTreeMap<Attribute, T>, extra: &BTreeMap<Attribute, T>) {
    if has_pixels(base) {
        base.retain(|a, _| {
            a.pixel().is_none() || !a.is_color_mix() || !extra.contains_key(a.base())
        });
    }
    for (a, v) in extra {
        match base.get_mut(a) {
            Some(x) => *x = *v,
            None => {
                base.insert(a.clone(), *v);
            }
        }
    }
}

/// Zet één waarde, zoals [`overlay`].
pub fn put<T: Copy>(base: &mut BTreeMap<Attribute, T>, a: Attribute, v: T) {
    if a.pixel().is_none() && a.is_color_mix() && has_pixels(base) {
        base.retain(|k, _| k.pixel().is_none() || *k.base() != a);
    }
    set(base, a, v);
}

/// Als `insert`, maar zonder iets te verplaatsen als de waarde er al is.
pub fn set<T>(base: &mut BTreeMap<Attribute, T>, a: Attribute, v: T) {
    match base.get_mut(&a) {
        Some(x) => *x = v,
        None => {
            base.insert(a, v);
        }
    }
}

/// Staan er waarden van losse pixels in? (Pixels staan altijd achteraan.)
pub fn has_pixels<T>(attrs: &BTreeMap<Attribute, T>) -> bool {
    attrs.last_key_value().is_some_and(|(a, _)| a.pixel().is_some())
}

/// De waarde van een attribuut; een pixel zonder eigen waarde volgt de lamp
/// (intensiteit: vol, want die telt binnen de lamp).
pub fn level_of(attrs: &BTreeMap<Attribute, u16>, a: &Attribute) -> Option<u16> {
    attrs.get(a).copied().or_else(|| match a.pixel() {
        Some(_) if *a.base() == Attribute::Dimmer => Some(FULL),
        Some(_) => attrs.get(a.base()).copied(),
        None => None,
    })
}

/// Geeft twee standen van een lamp dezelfde pixelwaarden, zodat je van de ene
/// naar de andere kunt overvloeien.
pub fn align_pixels(x: &mut BTreeMap<Attribute, u16>, y: &mut BTreeMap<Attribute, u16>) {
    if !has_pixels(x) && !has_pixels(y) {
        return;
    }
    let fill = |from: &BTreeMap<Attribute, u16>, to: &mut BTreeMap<Attribute, u16>| {
        for a in from.keys().rev().take_while(|a| a.pixel().is_some()) {
            if !to.contains_key(a) {
                if let Some(v) = level_of(to, a) {
                    to.insert(a.clone(), v);
                }
            }
        }
    };
    fill(x, y);
    fill(y, x);
}

/// Voegt `extra` samen in `base` (latere waarden winnen).
pub fn merge(base: &mut Values, extra: &Values) {
    for (fixture, attrs) in extra {
        overlay(base.entry(*fixture).or_default(), attrs);
    }
}

/// Telt alle waarden.
pub fn count(values: &Values) -> usize {
    values.values().map(|a| a.len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waarde_in_json() {
        assert_eq!(serde_json::to_string(&Value::Raw(5)).unwrap(), "5");
        assert_eq!(serde_json::to_string(&Value::Preset { preset: 3 }).unwrap(), r#"{"preset":3}"#);
        let v: Value = serde_json::from_str(r#"{"preset":7}"#).unwrap();
        assert_eq!(v, Value::Preset { preset: 7 });
    }

    #[test]
    fn procenten() {
        assert_eq!(from_percent(100.0), FULL);
        assert_eq!(from_percent(0.0), 0);
        assert_eq!(to_percent(from_percent(70.0)), 70);
        assert_eq!(from_percent(150.0), FULL);
    }
}
