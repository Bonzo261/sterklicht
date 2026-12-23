//! De rooklaag: rookstoot, haze-timer, vasthouden, maximale duur en noodstop.
//!
//! Komt na grandmaster en blackout, zodat die de rook niet raken. Alles telt
//! af op de klok van het programma: sluit je de tablet midden in een stoot,
//! dan stopt hij toch op tijd.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_show::ago;
use sterklicht_show::smoke::{Burst, CueSmoke, SmokeSettings, Timer};
use sterklicht_show::{Attribute, Levels, Show, SmokeKind, FULL};

/// Zo lang blijft "Rook" (vasthouden) aan zonder nieuw bericht van het scherm.
/// Het scherm herhaalt het bericht zolang je de knop vasthoudt; valt de
/// verbinding weg, dan stopt de rook vanzelf.
const HOLD_TIMEOUT: Duration = Duration::from_millis(1200);

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Smoke {
    /// Noodstop: alle rook op 0 tot je hem weer loslaat.
    pub stop: bool,
    /// Na het starten doen rookwaarden uit de cuelijst pas mee na de eerste GO.
    pub armed: bool,
    #[serde(with = "timed")]
    burst: Option<(Burst, Instant)>,
    #[serde(with = "timed")]
    timer: Option<(Timer, Instant)>,
    /// Laatste bericht "vasthouden" en sinds wanneer.
    /// Gaat niet mee naar een reservecomputer: na het overnemen moet iemand de
    /// knop daar opnieuw indrukken.
    #[serde(skip)]
    hold: Option<(Instant, Instant)>,
    /// Vasthouden van een MIDI-knop: blijft aan tot loslaten (of de maximale duur).
    #[serde(skip)]
    latched: bool,
    /// Sinds wanneer elke rookmachine rook krijgt uit de show.
    #[serde(with = "since")]
    since: BTreeMap<u32, Instant>,
    /// Afgekapt na de maximale duur, tot de waarde weer 0 is.
    cut: BTreeSet<u32>,
    /// Laatst uitgestuurde rook per machine.
    last: BTreeMap<u32, u16>,
    pub note: Option<String>,
}

/// Een instelling met zijn begintijd, als "zoveel seconden geleden".
mod timed {
    use super::*;
    use serde::{de::DeserializeOwned, Deserializer, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        v: &Option<(T, Instant)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|(x, t)| (x, ago::seconds(*t))).serialize(s)
    }

    pub fn deserialize<'de, T: DeserializeOwned, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<(T, Instant)>, D::Error> {
        Ok(Option::<(T, f64)>::deserialize(d)?.map(|(x, s)| (x, ago::instant(s))))
    }
}

/// Begintijden per machine.
mod since {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(m: &BTreeMap<u32, Instant>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(m.iter().map(|(k, t)| (k, ago::seconds(*t))))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<u32, Instant>, D::Error> {
        let m = BTreeMap::<u32, f64>::deserialize(d)?;
        Ok(m.into_iter().map(|(k, s)| (k, ago::instant(s))).collect())
    }
}

/// Wat de schermen over de rook moeten weten.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SmokeStatus {
    /// Aantal gepatchte rookmachines en hazers.
    pub machines: usize,
    pub stop: bool,
    /// Komt er nu rook of haze uit?
    pub on: bool,
    /// Resterende tijd van de stoot (s, afgerond op tienden).
    pub burst_left: Option<f64>,
    pub timer: Option<Timer>,
    /// Staat de timer nu in zijn "aan"-stuk?
    pub timer_on: bool,
    pub hold: bool,
    pub note: Option<String>,
    pub settings: SmokeSettings,
}

fn pct(p: f64) -> u16 {
    (p.clamp(0.0, 100.0) / 100.0 * FULL as f64).round() as u16
}

/// Rookmachines en hazers in de patch.
pub fn machines(show: &Show) -> Vec<(u32, SmokeKind)> {
    show.patch
        .resolved()
        .filter_map(|r| r.kind.smoke_kind(r.mode).map(|k| (r.fixture.number, k)))
        .collect()
}

impl Smoke {
    /// Een kopie om te versturen. De timer begint bij zijn laatste rondje, zodat
    /// hij klopt op een computer die nog niet zo lang aan staat.
    pub fn snapshot(&self, now: Instant) -> Smoke {
        let mut s = self.clone();
        if let Some((t, start)) = &mut s.timer {
            let past = now.saturating_duration_since(*start).as_secs_f64();
            *start = ago::instant(past % t.every);
        }
        s
    }

    pub fn burst(&mut self, b: Burst, now: Instant) -> Result<(), String> {
        self.check_stop()?;
        self.burst = Some((b.clamp(), now));
        self.note = None;
        Ok(())
    }

    pub fn timer(&mut self, t: Option<Timer>, now: Instant) -> Result<(), String> {
        if t.is_some() {
            self.check_stop()?;
        }
        self.timer = t.map(|t| (t.clamp(), now));
        Ok(())
    }

    pub fn hold(&mut self, on: bool, latch: bool, now: Instant) -> Result<(), String> {
        if !on {
            self.hold = None;
            self.latched = false;
            return Ok(());
        }
        self.check_stop()?;
        let since = self.hold.map_or(now, |(_, s)| s);
        self.hold = Some((now, since));
        self.latched = latch;
        Ok(())
    }

    /// Noodstop aan of uit. Aan wist ook stoot, timer en vasthouden.
    pub fn set_stop(&mut self, on: bool) {
        self.stop = on;
        if on {
            self.burst = None;
            self.timer = None;
            self.hold = None;
        }
    }

    /// GO naar een cue met rook.
    pub fn cue(&mut self, c: &CueSmoke, now: Instant) {
        self.armed = true;
        if self.stop {
            return;
        }
        if let Some(b) = c.burst {
            self.burst = Some((b.clamp(), now));
        }
        if let Some(t) = c.timer {
            self.timer = Some((t.clamp(), now));
        } else if c.timer_off {
            self.timer = None;
        }
    }

    fn check_stop(&self) -> Result<(), String> {
        if self.stop {
            Err(tr(
                "de noodstop voor rook staat aan; zet hem eerst uit",
                "the smoke emergency stop is on; turn it off first",
            )
            .into())
        } else {
            Ok(())
        }
    }

    fn burst_level(&self, now: Instant) -> Option<f64> {
        let (b, t) = self.burst?;
        (now.saturating_duration_since(t).as_secs_f64() < b.seconds).then_some(b.level)
    }

    fn timer_level(&self, now: Instant) -> Option<f64> {
        let (t, start) = self.timer?;
        let in_cycle = now.saturating_duration_since(start).as_secs_f64() % t.every;
        (in_cycle < t.on).then_some(t.level)
    }

    fn holding(&self, now: Instant) -> bool {
        self.hold
            .is_some_and(|(t, _)| self.latched || now.saturating_duration_since(t) < HOLD_TIMEOUT)
    }

    /// Zet de rook in de uitvoer. `out` komt van na grandmaster en blackout.
    pub fn apply(&mut self, show: &Show, out: &mut Levels, now: Instant) {
        let list = machines(show);
        if list.is_empty() {
            self.last.clear();
            return;
        }
        let max_on = Duration::from_secs_f64(show.smoke.max_on.max(1.0));
        // Vasthouden ook niet langer dan de maximale duur.
        if let Some((_, since)) = self.hold {
            if !self.holding(now) {
                self.hold = None;
            } else if now.saturating_duration_since(since) > max_on {
                self.hold = None;
                self.note = Some(tr!(
                    "Rook na {} s vanzelf uit (maximale duur)" => "Smoke switched off after {} s (maximum time)",
                    show.smoke.max_on.round()
                ));
            }
        }
        let any_smoke = list.iter().any(|(_, k)| *k != SmokeKind::Haze);
        let any_haze = list.iter().any(|(_, k)| *k != SmokeKind::Smoke);
        let burst = self.burst_level(now);
        if burst.is_none() {
            self.burst = None;
        }
        let timer = self.timer_level(now);
        let hold = self.hold.is_some().then_some(show.smoke.hold_level);
        self.last.clear();
        for (n, kind) in list {
            let entry = out.entry(n).or_default();
            let mut base = entry.get(&Attribute::Fog).copied().unwrap_or(0);
            // Rookmachines kunnen niet onbeperkt doorstoken.
            if kind == SmokeKind::Smoke && base > 0 {
                let since = *self.since.entry(n).or_insert(now);
                if now.saturating_duration_since(since) > max_on && self.cut.insert(n) {
                    self.note = Some(tr!(
                        "Rook van {n} na {} s vanzelf uit (maximale duur)" => "Smoke from {n} switched off after {} s (maximum time)",
                        show.smoke.max_on.round()
                    ));
                }
                if self.cut.contains(&n) {
                    base = 0;
                }
            } else {
                self.since.remove(&n);
                self.cut.remove(&n);
            }
            let smoke_target = kind != SmokeKind::Haze || !any_smoke;
            let haze_target = kind != SmokeKind::Smoke || !any_haze;
            let mut extra = 0.0f64;
            if smoke_target {
                extra = extra.max(burst.unwrap_or(0.0)).max(hold.unwrap_or(0.0));
            }
            if haze_target {
                extra = extra.max(timer.unwrap_or(0.0));
            }
            let v = if self.stop { 0 } else { base.max(pct(extra)) };
            entry.insert(Attribute::Fog, v);
            self.last.insert(n, v);
        }
    }

    pub fn status(&self, show: &Show, now: Instant) -> SmokeStatus {
        let burst_left = self.burst.and_then(|(b, t)| {
            let left = b.seconds - now.saturating_duration_since(t).as_secs_f64();
            (left > 0.0).then(|| (left * 10.0).ceil() / 10.0)
        });
        SmokeStatus {
            machines: machines(show).len(),
            stop: self.stop,
            on: self.last.values().any(|v| *v > 0),
            burst_left,
            timer: self.timer.map(|(t, _)| t),
            timer_on: self.timer_level(now).is_some(),
            hold: self.holding(now),
            note: self.note.clone(),
            settings: show.smoke,
        }
    }
}

/// Rook uit de cuelijst wegfilteren zolang er na het starten nog geen GO was.
pub fn disarm(show: &Show, levels: &mut Levels) {
    for (n, _) in machines(show) {
        if let Some(e) = levels.get_mut(&n) {
            e.insert(Attribute::Fog, 0);
        }
    }
}
