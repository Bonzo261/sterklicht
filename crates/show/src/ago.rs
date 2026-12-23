//! Een [`Instant`] bewaren als "zoveel seconden geleden".
//!
//! Een `Instant` geldt alleen op de computer waar hij gemaakt is. Als
//! verschil met nu kan hij naar een andere computer (de reservecomputer), waar
//! hij weer een `Instant` op de eigen klok wordt. Negatief = in de toekomst.
//!
//! Gebruik: `#[serde(with = "sterklicht_show::ago")]`, en `ago::option` voor
//! een `Option<Instant>`.

use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Hoeveel seconden geleden (negatief: nog te gaan).
pub fn seconds(t: Instant) -> f64 {
    let now = Instant::now();
    if t > now {
        -(t - now).as_secs_f64()
    } else {
        (now - t).as_secs_f64()
    }
}

/// Het tijdstip van zoveel seconden geleden. Verder terug dan de klok van deze
/// computer gaat (Windows telt vanaf het opstarten): zo ver als het kan.
pub fn instant(seconds: f64) -> Instant {
    let now = Instant::now();
    let d = Duration::try_from_secs_f64(seconds.abs()).unwrap_or_default();
    if seconds < 0.0 {
        return now.checked_add(d).unwrap_or(now);
    }
    let mut d = d;
    loop {
        if let Some(t) = now.checked_sub(d) {
            return t;
        }
        d /= 2;
    }
}

pub fn serialize<S: Serializer>(t: &Instant, s: S) -> Result<S::Ok, S::Error> {
    seconds(*t).serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Instant, D::Error> {
    f64::deserialize(d).map(instant)
}

/// Hetzelfde voor een `Option<Instant>`.
pub mod option {
    use super::*;

    pub fn serialize<S: Serializer>(t: &Option<Instant>, s: S) -> Result<S::Ok, S::Error> {
        t.map(seconds).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Instant>, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.map(instant))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heen_en_terug() {
        for s in [0.0, 12.5, -3.25] {
            assert!((seconds(instant(s)) - s).abs() < 0.05, "{s}");
        }
        // Onzin of heel lang geleden mag nooit laten crashen.
        for s in [f64::NAN, f64::INFINITY, 1e18] {
            let _ = instant(s);
        }
    }
}
