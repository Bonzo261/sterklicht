//! Macro's uitvoeren: lopende macro's met hun wachttijden, en faders die in
//! een aantal seconden naar een stand lopen.
//!
//! Een macro start met `ShowCmd::MacroRun`. Stappen zonder wachttijd gaan
//! direct; de rest voert [`spawn`] uit, op dezelfde manier als een commando
//! van een scherm. Nog een keer starten terwijl hij loopt, stopt hem: de
//! stappen die nog komen vervallen en zijn faders blijven staan waar ze zijn.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sterklicht_show::macros::{Macro, MacroStep, MAX_SECONDS};
use sterklicht_show::FULL;
use tokio::sync::broadcast;

use crate::show::{Changed, ShowControl};
use crate::web::{show_msgs, to_json, ServerMsg};

/// Hoe vaak wachttijden en faders worden bijgewerkt (vaker dan de DMX-uitvoer).
const TICK: Duration = Duration::from_millis(20);
/// Hoe vaak lopende faders naar de schermen gaan.
const SCREENS: Duration = Duration::from_millis(60);

/// Welke fader een macro beweegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Fader {
    Sub(u32),
    Grandmaster,
}

/// Eigenaar van faders die een scèneknop beweegt (macro's beginnen bij 1).
pub const SCENE: u32 = 0;

/// Een fader die onderweg is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fade {
    /// De macro die hem beweegt.
    pub owner: u32,
    pub from: u16,
    pub to: u16,
    #[serde(with = "sterklicht_show::ago")]
    pub start: Instant,
    pub seconds: f64,
}

impl Fade {
    /// Stand op tijdstip `now`, en of hij er is.
    pub fn at(&self, now: Instant) -> (u16, bool) {
        let t = now.saturating_duration_since(self.start).as_secs_f64();
        if t >= self.seconds {
            return (self.to, true);
        }
        let (a, b) = (self.from as f64, self.to as f64);
        ((a + (b - a) * t / self.seconds).round() as u16, false)
    }
}

/// Een macro die loopt.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Run {
    id: u32,
    name: String,
    /// De stappen zoals ze waren bij het starten.
    steps: Vec<MacroStep>,
    next: usize,
    /// Wanneer de volgende stap aan de beurt is.
    #[serde(with = "sterklicht_show::ago")]
    at: Instant,
}

/// Een stap die nu uitgevoerd moet worden.
pub struct Due {
    pub id: u32,
    pub name: String,
    pub number: usize,
    pub step: MacroStep,
}

/// Alle lopende macro's.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Runner {
    runs: Vec<Run>,
    /// Als lijst: een fader kan geen sleutel in JSON zijn.
    #[serde(with = "fade_list")]
    pub fades: BTreeMap<Fader, Fade>,
    /// Stappen die niet lukten, voor de schermen.
    #[serde(skip)]
    pub errors: Vec<String>,
}

mod fade_list {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(m: &BTreeMap<Fader, Fade>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(m)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Fader, Fade>, D::Error> {
        Ok(Vec::<(Fader, Fade)>::deserialize(d)?.into_iter().collect())
    }
}

/// Een lopende macro, voor de schermen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunInfo {
    pub id: u32,
    /// Uitgevoerde stappen en het totaal.
    pub step: usize,
    pub steps: usize,
    /// Hele seconden tot de volgende stap (`None` = alleen nog een fader).
    pub wait: Option<u64>,
}

impl Runner {
    pub fn start(&mut self, m: &Macro, now: Instant) {
        let wait = m.steps.first().map_or(0.0, |s| s.wait);
        self.runs.push(Run {
            id: m.id,
            name: m.name.clone(),
            steps: m.steps.clone(),
            next: 0,
            at: now + pause(wait),
        });
    }

    pub fn running(&self, id: u32) -> bool {
        self.runs.iter().any(|r| r.id == id) || self.fades.values().any(|f| f.owner == id)
    }

    /// Stopt één macro, of (zonder `id`) alle macro's.
    pub fn stop(&mut self, id: Option<u32>) {
        self.runs.retain(|r| id.is_some_and(|i| i != r.id));
        self.fades.retain(|_, f| f.owner == SCENE || id.is_some_and(|i| i != f.owner));
    }

    /// Staat submaster `id` aan, of loopt hij daarheen?
    pub fn heads_up(&self, id: u32, levels: &BTreeMap<u32, u16>) -> bool {
        match self.fades.get(&Fader::Sub(id)) {
            Some(f) => f.to > 0,
            None => levels.get(&id).is_some_and(|l| *l > 0),
        }
    }

    /// Moet [`spawn`] iets doen?
    pub fn busy(&self) -> bool {
        !self.runs.is_empty() || !self.fades.is_empty() || !self.errors.is_empty()
    }

    /// Ook de faders van scèneknoppen stoppen (bij een andere show).
    pub fn reset(&mut self) {
        self.runs.clear();
        self.fades.clear();
    }

    /// De volgende stap die aan de beurt is, als die er is.
    pub fn take_due(&mut self, now: Instant) -> Option<Due> {
        // De stap die het eerst aan de beurt was, ook bij meer macro's tegelijk.
        let r = self.runs.iter_mut().filter(|r| r.at <= now).min_by_key(|r| r.at)?;
        let step = r.steps.get(r.next).cloned();
        r.next += 1;
        let due = step.map(|step| Due { id: r.id, name: r.name.clone(), number: r.next, step });
        // Vanaf het geplande tijdstip verder tellen, zodat er niets verloopt.
        if let Some(s) = r.steps.get(r.next) {
            r.at += pause(s.wait);
        }
        self.runs.retain(|r| r.next < r.steps.len());
        due
    }

    pub fn status(&self, now: Instant) -> Vec<RunInfo> {
        let mut out: Vec<RunInfo> = self
            .runs
            .iter()
            .map(|r| RunInfo {
                id: r.id,
                step: r.next,
                steps: r.steps.len(),
                wait: Some(r.at.saturating_duration_since(now).as_secs_f64().ceil() as u64),
            })
            .collect();
        for f in self.fades.values().filter(|f| f.owner != SCENE) {
            if !out.iter().any(|r| r.id == f.owner) {
                out.push(RunInfo { id: f.owner, step: 0, steps: 0, wait: None });
            }
        }
        out.sort_by_key(|r| r.id);
        out
    }
}

/// Wachttijd, binnen de grenzen (ook als iemand het showbestand zelf aanpast).
fn pause(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds.clamp(0.0, MAX_SECONDS))
}

/// Procent (0–100) naar een faderstand.
pub fn level_of(percent: f64) -> u16 {
    (percent.clamp(0.0, 100.0) / 100.0 * FULL as f64).round() as u16
}

/// Houdt de lopende macro's bij en laat de schermen weten wat er verandert.
pub fn spawn(show: ShowControl, screens: broadcast::Sender<String>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut last = Vec::new();
        let mut masters_at = Instant::now();
        let mut masters = false;
        loop {
            tick.tick().await;
            let now = Instant::now();
            let (mut changed, errors, status) = show.macro_tick(now);
            // Lopende faders niet vaker dan nodig naar de schermen sturen.
            masters |= changed.masters;
            changed.masters = masters && (now - masters_at >= SCREENS || !show.fading());
            if changed.masters {
                masters = false;
                masters_at = now;
            }
            let mut msgs = Vec::new();
            if changed != Changed::default() {
                msgs = show_msgs(&show, changed);
            }
            if status != last {
                msgs.push(ServerMsg::Macros { running: status.clone() });
                last = status;
            }
            if !errors.is_empty() {
                msgs.push(ServerMsg::Error { message: errors.join(" · ") });
            }
            for m in msgs {
                let _ = screens.send(to_json(&m));
            }
        }
    });
}
