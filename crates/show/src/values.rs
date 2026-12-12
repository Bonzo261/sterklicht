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

/// Voegt `extra` samen in `base` (latere waarden winnen).
pub fn merge(base: &mut Values, extra: &Values) {
    for (fixture, attrs) in extra {
        let entry = base.entry(*fixture).or_default();
        for (a, v) in attrs {
            entry.insert(a.clone(), *v);
        }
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
