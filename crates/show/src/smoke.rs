//! Rook en haze: instellingen en wat een cue met rook doet.
//!
//! Rookmachines en hazers hebben het attribuut [`Attribute::Fog`] (en vaak
//! [`Attribute::Fan`]). Een haze-niveau is gewoon een waarde in een cue. Een
//! rookstoot en de haze-timer zijn acties: die rekent het programma af op
//! zijn eigen klok, los van grandmaster en blackout.
//!
//! [`Attribute::Fog`]: crate::fixture::Attribute::Fog
//! [`Attribute::Fan`]: crate::fixture::Attribute::Fan

use serde::{Deserialize, Serialize};

/// Rook op `level`% gedurende `seconds`, daarna vanzelf uit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    pub level: f64,
    pub seconds: f64,
}

/// Haze-timer: steeds `on` seconden aan op `level`%, elke `every` seconden.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub level: f64,
    pub on: f64,
    pub every: f64,
}

/// Langste stoot.
pub const MAX_BURST: f64 = 60.0;

impl Burst {
    pub fn clamp(mut self) -> Self {
        self.level = num(self.level, 0.0, 100.0);
        self.seconds = num(self.seconds, 0.1, MAX_BURST);
        self
    }
}

impl Timer {
    pub fn clamp(mut self) -> Self {
        self.level = num(self.level, 0.0, 100.0);
        self.every = num(self.every, 2.0, 3600.0);
        self.on = num(self.on, 0.5, MAX_BURST).min(self.every - 1.0);
        self
    }
}

fn num(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        lo
    }
}

/// Rookinstellingen van een show.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmokeSettings {
    /// Rook (niet haze) die langer aan staat zonder stoot of timer gaat
    /// vanzelf uit, na zoveel seconden.
    pub max_on: f64,
    /// Standaard voor de knop Stoot.
    pub burst: Burst,
    /// Standaard voor de haze-timer.
    pub timer: Timer,
    /// Hoe hard de knop Rook (vasthouden) rookt, in %.
    pub hold_level: f64,
}

impl Default for SmokeSettings {
    fn default() -> Self {
        SmokeSettings {
            max_on: 30.0,
            burst: Burst { level: 80.0, seconds: 4.0 },
            timer: Timer { level: 40.0, on: 5.0, every: 60.0 },
            hold_level: 100.0,
        }
    }
}

impl SmokeSettings {
    pub fn clamp(mut self) -> Self {
        self.max_on = num(self.max_on, 5.0, 600.0);
        self.burst = self.burst.clamp();
        self.timer = self.timer.clamp();
        self.hold_level = num(self.hold_level, 0.0, 100.0);
        self
    }
}

/// Wat een cue met rook doet als je er met GO naartoe gaat (niet bij tracking).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CueSmoke {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst: Option<Burst>,
    /// Haze-timer starten (of aanpassen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer: Option<Timer>,
    /// Haze-timer stoppen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timer_off: bool,
}

impl CueSmoke {
    pub fn is_empty(&self) -> bool {
        self.burst.is_none() && self.timer.is_none() && !self.timer_off
    }

    pub fn clamp(mut self) -> Self {
        self.burst = self.burst.map(Burst::clamp);
        self.timer = self.timer.map(Timer::clamp);
        if self.timer.is_some() {
            self.timer_off = false;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grenzen() {
        let b = Burst { level: 150.0, seconds: 999.0 }.clamp();
        assert_eq!((b.level, b.seconds), (100.0, MAX_BURST));
        let t = Timer { level: -5.0, on: 30.0, every: 10.0 }.clamp();
        assert_eq!((t.level, t.on, t.every), (0.0, 9.0, 10.0), "altijd even uit");
        let s = SmokeSettings { max_on: f64::NAN, ..Default::default() }.clamp();
        assert_eq!(s.max_on, 5.0);
        let c = CueSmoke { timer: Some(t), timer_off: true, ..Default::default() }.clamp();
        assert!(!c.timer_off);
    }
}
