//! Afspelen van de cuelijst: GO, Back, Pause en Goto, met fades.

use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::cue::{CueList, CueNumber, GroupTimes, Part, Trigger};
use crate::file::Show;
use crate::fixture::Attribute;
use crate::palette::Palettes;
use crate::values::{align_pixels, has_pixels, overlay, Levels};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Fade {
    from: Levels,
    #[serde(with = "crate::ago")]
    start: Instant,
    #[serde(with = "crate::ago::option")]
    paused: Option<Instant>,
    fade_in: f64,
    fade_out: f64,
    delay: f64,
    /// Eigen tijden voor kleur, positie en beam.
    groups: GroupTimes,
    /// Part cues: per lamp eigen (fade in, fade uit, delay).
    parts: BTreeMap<u32, (f64, f64, f64)>,
}

impl Fade {
    fn elapsed(&self, now: Instant) -> f64 {
        let end = self.paused.unwrap_or(now);
        end.saturating_duration_since(self.start).as_secs_f64()
    }

    fn total(&self) -> f64 {
        let g = &self.groups;
        [g.color, g.position, g.beam]
            .into_iter()
            .flatten()
            .map(|t| t.delay + t.fade)
            .chain(self.parts.values().map(|(i, o, d)| d + i.max(*o)))
            .fold(self.delay + self.fade_in.max(self.fade_out), f64::max)
    }
}

/// Move in Black: lampen die nu uit staan en in de volgende cue aangaan,
/// krijgen alvast hun kleur, positie en beam van die cue. Zo zie je ze niet
/// bewegen als ze aangaan.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoveInBlack {
    pub on: bool,
    /// Zoveel seconden nadat de cue klaar is (de lamp echt uit is).
    #[serde(default = "default_mib_delay")]
    pub delay: f64,
    /// Zo lang duurt het klaarzetten.
    #[serde(default = "default_mib_fade")]
    pub fade: f64,
}

fn default_mib_delay() -> f64 {
    1.0
}
fn default_mib_fade() -> f64 {
    2.0
}

impl Default for MoveInBlack {
    fn default() -> Self {
        MoveInBlack { on: false, delay: default_mib_delay(), fade: default_mib_fade() }
    }
}

/// Stand van het afspelen.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Playback {
    /// Index van de huidige cue in de lijst, of `None` voor "nog geen cue".
    current: Option<usize>,
    fade: Option<Fade>,
    #[serde(skip)]
    cache: Option<(u64, Option<usize>, Levels)>,
    /// Stand van de volgende cue, voor Move in Black.
    #[serde(skip)]
    next_cache: Option<(u64, Option<usize>, Levels)>,
    /// Sinds wanneer de huidige cue klaar is (geen fade meer).
    #[serde(with = "crate::ago::option")]
    settled: Option<Instant>,
    /// Wanneer de huidige cue begon (pauzes eraf), en of de volgende cue
    /// vanzelf mag starten (alleen na GO of een automatische cue).
    #[serde(with = "crate::ago::option")]
    started: Option<Instant>,
    chain: bool,
}

/// Wat de schermen over het afspelen moeten weten.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaybackStatus {
    pub current: Option<CueNumber>,
    pub next: Option<CueNumber>,
    /// Voortgang van de fade, 0 t/m 1 (1 = klaar).
    pub progress: f64,
    pub fading: bool,
    pub paused: bool,
    /// De volgende cue start vanzelf (Follow, Wait, tijdcode of tijdstip).
    pub auto: Option<Trigger>,
    /// Bij Wait: nog zoveel seconden (afgerond op 0,1).
    pub auto_in: Option<f64>,
    /// Lampen die nu in het donker worden klaargezet (Move in Black).
    pub mib: Vec<u32>,
    /// Stand van de cuelijst-faders (alleen die een cue hebben).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lists: BTreeMap<u32, ListStatus>,
}

fn fraction(elapsed: f64, delay: f64, time: f64) -> f64 {
    let t = elapsed - delay;
    if t <= 0.0 {
        return if time <= 0.0 && delay <= 0.0 { 1.0 } else { 0.0 };
    }
    if time <= 0.0 {
        1.0
    } else {
        (t / time).min(1.0)
    }
}

fn mix(from: u16, to: u16, f: f64) -> u16 {
    (from as f64 + (to as f64 - from as f64) * f).round() as u16
}

impl Playback {
    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// Een kopie om te versturen, zonder wat elke computer zelf uitrekent.
    pub fn snapshot(&self) -> Playback {
        Playback {
            current: self.current,
            fade: self.fade.clone(),
            cache: None,
            next_cache: None,
            settled: self.settled,
            started: self.started,
            chain: self.chain,
        }
    }

    /// Neemt de stand van een andere computer over. Wat hier al is
    /// uitgerekend, blijft: dat hoort bij de show, niet bij de stand.
    pub fn adopt(&mut self, other: Playback) {
        let cache = self.cache.take();
        let next_cache = self.next_cache.take();
        *self = Playback { cache, next_cache, ..other };
    }

    /// Volledige stand van een cue: beginwaarden van alle armaturen, met daarover
    /// alles wat er tot en met die cue is gezet.
    fn state(&mut self, show: &Show, rev: u64, index: Option<usize>) -> Levels {
        if let Some((r, i, l)) = &self.cache {
            if *r == rev && *i == index {
                return l.clone();
            }
        }
        let out = Self::compute(show, index);
        self.cache = Some((rev, index, out.clone()));
        out
    }

    /// Volledige stand van een cue (beginwaarden plus tracking), los van wat
    /// er nu speelt. Voor Preview.
    pub fn cue_levels(show: &Show, index: Option<usize>) -> Levels {
        Self::compute(show, index)
    }

    /// Stand van de cue na `index` (voor Move in Black), met eigen cache.
    fn next_state(&mut self, show: &Show, rev: u64, index: Option<usize>) -> Option<&Levels> {
        let next = index.map_or(0, |i| i + 1);
        if next >= show.cues.cues.len() {
            return None;
        }
        if !matches!(&self.next_cache, Some((r, i, _)) if *r == rev && *i == Some(next)) {
            self.next_cache = Some((rev, Some(next), Self::compute(show, Some(next))));
        }
        self.next_cache.as_ref().map(|(_, _, l)| l)
    }

    fn compute(show: &Show, index: Option<usize>) -> Levels {
        let mut out = Levels::new();
        for r in show.patch.resolved() {
            let entry = out.entry(r.fixture.number).or_default();
            for a in r.mode.controls() {
                let v = r.mode.default_of(&a);
                entry.insert(a, v);
            }
        }
        if let Some(i) = index.filter(|i| *i < show.cues.cues.len()) {
            let tracked = show.palettes.resolve_all(&show.cues.tracked(i));
            for (f, attrs) in tracked {
                if let Some(entry) = out.get_mut(&f) {
                    let known: BTreeMap<Attribute, u16> =
                        attrs.into_iter().filter(|(a, _)| entry.contains_key(a.base())).collect();
                    overlay(entry, &known);
                }
            }
        }
        out
    }

    /// Move in Black over de stand heen: lampen die uit zijn en in de volgende
    /// cue aangaan, schuiven hun andere waarden alvast naar die cue.
    fn move_in_black(&mut self, show: &Show, rev: u64, now: Instant, out: &mut Levels) {
        let mib = show.mib;
        let Some(settled) = self.settled.filter(|_| mib.on) else { return };
        let since = now.saturating_duration_since(settled).as_secs_f64();
        let f = fraction(since, mib.delay, mib.fade);
        if f <= 0.0 {
            return;
        }
        let Some(next) = self.next_state(show, rev, self.current) else { return };
        for (n, attrs) in out.iter_mut() {
            if attrs.get(&Attribute::Dimmer) != Some(&0) {
                continue;
            }
            let Some(to) = next.get(n) else { continue };
            if to.get(&Attribute::Dimmer).is_none_or(|v| *v == 0) {
                continue;
            }
            let mut filled;
            let to = if has_pixels(attrs) || has_pixels(to) {
                filled = to.clone();
                align_pixels(attrs, &mut filled);
                &filled
            } else {
                to
            };
            for (a, v) in attrs.iter_mut() {
                if matches!(a.base(), Attribute::Dimmer | Attribute::Fog | Attribute::Fan) {
                    continue;
                }
                if let Some(t) = to.get(a) {
                    *v = mix(*v, *t, f);
                }
            }
        }
    }

    /// Welke lampen worden nu in het donker klaargezet voor de volgende cue?
    pub fn mib_fixtures(&mut self, show: &Show, rev: u64, now: Instant) -> Vec<u32> {
        if !show.mib.on || self.settled.is_none() {
            return Vec::new();
        }
        let since = self.settled.map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f64());
        if since < show.mib.delay {
            return Vec::new();
        }
        let cur = self.state(show, rev, self.current);
        let Some(next) = self.next_state(show, rev, self.current) else { return Vec::new() };
        cur.iter()
            .filter(|(n, a)| {
                a.get(&Attribute::Dimmer) == Some(&0)
                    && next.get(n).and_then(|t| t.get(&Attribute::Dimmer)).is_some_and(|v| *v > 0)
                    && a.iter().any(|(k, v)| {
                        *k != Attribute::Dimmer && next[n].get(k).is_some_and(|t| t != v)
                    })
            })
            .map(|(n, _)| *n)
            .collect()
    }

    /// De waarden die de cuelijst op dit moment geeft.
    pub fn levels(&mut self, show: &Show, rev: u64, now: Instant) -> Levels {
        let mut target = self.state(show, rev, self.current);
        let Some(fade) = &self.fade else {
            self.move_in_black(show, rev, now, &mut target);
            return target;
        };
        let elapsed = fade.elapsed(now);
        if fade.paused.is_none() && elapsed >= fade.total() {
            let total = fade.total();
            let start = fade.start;
            self.fade = None;
            self.settled = Some(start + Duration::from_secs_f64(total.max(0.0)));
            self.move_in_black(show, rev, now, &mut target);
            return target;
        }
        let mut out = target;
        for (f, attrs) in out.iter_mut() {
            let Some(from_attrs) = fade.from.get(f) else { continue };
            let mut from_attrs = from_attrs.clone();
            align_pixels(&mut from_attrs, attrs);
            let (fade_in, fade_out, base_delay) =
                fade.parts.get(f).copied().unwrap_or((fade.fade_in, fade.fade_out, fade.delay));
            for (a, to) in attrs.iter_mut() {
                let Some(&from) = from_attrs.get(a) else { continue };
                let (time, delay) = match fade.groups.of(a) {
                    Some(t) => (t.fade, t.delay),
                    None if *a.base() == Attribute::Dimmer && *to < from => (fade_out, base_delay),
                    None => (fade_in, base_delay),
                };
                *to = mix(from, *to, fraction(elapsed, delay, time));
            }
        }
        out
    }

    fn start(
        &mut self,
        show: &Show,
        rev: u64,
        now: Instant,
        index: Option<usize>,
        times: (f64, f64, f64, GroupTimes),
        parts: &[Part],
    ) {
        let from = self.levels(show, rev, now);
        self.current = index;
        self.settled = None;
        self.started = Some(now);
        self.chain = false;
        self.fade = Some(Fade {
            from,
            start: now,
            paused: None,
            fade_in: times.0,
            fade_out: times.1,
            delay: times.2,
            groups: times.3,
            parts: parts
                .iter()
                .flat_map(|p| p.fixtures.iter().map(|f| (*f, (p.fade_in, p.fade_out, p.delay))))
                .collect(),
        });
    }

    fn times(show: &Show, index: usize) -> (f64, f64, f64, GroupTimes) {
        let c = &show.cues.cues[index];
        (c.fade_in, c.fade_out, c.delay, c.times)
    }

    /// Start de volgende cue vanzelf als die op Follow of Wait staat. Alleen
    /// na GO (of een eerdere automatische cue), niet na Back of Ga naar, en
    /// niet tijdens een pauze. Geeft `true` als er een cue is gestart.
    pub fn auto(&mut self, show: &Show, rev: u64, now: Instant) -> bool {
        if !self.chain || self.paused() {
            return false;
        }
        let next = self.current.map_or(0, |i| i + 1);
        let Some(cue) = show.cues.cues.get(next) else { return false };
        let since =
            self.started.map_or(f64::MAX, |s| now.saturating_duration_since(s).as_secs_f64());
        let due = match cue.trigger {
            Trigger::Go | Trigger::Timecode { .. } | Trigger::Clock { .. } => return false,
            Trigger::Wait { seconds } => since >= seconds,
            Trigger::Follow => self.fade.as_ref().is_none_or(|f| f.elapsed(now) >= f.total()),
        };
        if !due {
            return false;
        }
        self.start(
            show,
            rev,
            now,
            Some(next),
            Self::times(show, next),
            &show.cues.cues[next].parts,
        );
        self.chain = true;
        true
    }

    /// Start de volgende cue vanzelf (na de vorige, op tijdcode of op een
    /// tijdstip)? Voor het scherm.
    pub fn waiting(&self, show: &Show) -> Option<Trigger> {
        let next = self.current.map_or(0, |i| i + 1);
        let t = show.cues.cues.get(next)?.trigger;
        (t.is_timed() || (self.chain && !t.is_go())).then_some(t)
    }

    /// Volgende cue. Staat er een pauze, dan gaat de fade eerst verder.
    pub fn go(&mut self, show: &Show, rev: u64, now: Instant) -> Result<(), String> {
        if self.resume(now) {
            return Ok(());
        }
        let next = self.current.map_or(0, |i| i + 1);
        if next >= show.cues.cues.len() {
            return Err(if show.cues.cues.is_empty() {
                tr("de cuelijst is nog leeg", "the cue list is still empty").into()
            } else {
                tr("dit is de laatste cue", "this is the last cue").into()
            });
        }
        self.start(
            show,
            rev,
            now,
            Some(next),
            Self::times(show, next),
            &show.cues.cues[next].parts,
        );
        self.chain = true;
        Ok(())
    }

    /// Terug naar de vorige cue (in de tijden van die cue).
    pub fn back(&mut self, show: &Show, rev: u64, now: Instant) -> Result<(), String> {
        match self.current {
            None => Err(tr("er is nog geen cue actief", "no cue is active yet").into()),
            Some(0) => {
                self.start(show, rev, now, None, (2.0, 2.0, 0.0, GroupTimes::default()), &[]);
                Ok(())
            }
            Some(i) => {
                self.start(
                    show,
                    rev,
                    now,
                    Some(i - 1),
                    Self::times(show, i - 1),
                    &show.cues.cues[i - 1].parts,
                );
                Ok(())
            }
        }
    }

    /// Naar een cue, in de tijden van die cue (of direct met `snap`).
    pub fn goto(
        &mut self,
        show: &Show,
        rev: u64,
        now: Instant,
        number: CueNumber,
        snap: bool,
    ) -> Result<(), String> {
        let i = show
            .cues
            .index_of(number)
            .ok_or_else(|| tr!("cue {number} bestaat niet" => "cue {number} does not exist"))?;
        if snap {
            self.current = Some(i);
            self.fade = None;
            self.settled = Some(now);
            self.started = Some(now);
            self.chain = false;
        } else {
            self.start(show, rev, now, Some(i), Self::times(show, i), &show.cues.cues[i].parts);
        }
        Ok(())
    }

    /// GO naar een bepaalde cue (tijdcode, tijdstip of van buitenaf). Anders dan
    /// bij [`Self::goto`] starten Follow- en Wait-cues erna gewoon vanzelf.
    pub fn go_to(
        &mut self,
        show: &Show,
        rev: u64,
        now: Instant,
        number: CueNumber,
    ) -> Result<(), String> {
        self.goto(show, rev, now, number, false)?;
        self.chain = true;
        Ok(())
    }

    /// Alles terug naar de beginstand ("nog geen cue"), in `seconds`.
    pub fn reset(&mut self, show: &Show, rev: u64, now: Instant, seconds: f64) {
        self.start(show, rev, now, None, (seconds, seconds, 0.0, GroupTimes::default()), &[]);
    }

    /// Pauzeer de lopende fade. Geeft `false` als er niets te pauzeren valt.
    pub fn pause(&mut self, now: Instant) -> bool {
        match &mut self.fade {
            Some(f) if f.paused.is_none() => {
                f.paused = Some(now);
                true
            }
            Some(_) => self.resume(now),
            None => false,
        }
    }

    /// Staat de lopende fade op pauze?
    pub fn paused(&self) -> bool {
        self.fade.as_ref().is_some_and(|f| f.paused.is_some())
    }

    fn resume(&mut self, now: Instant) -> bool {
        if let Some(f) = &mut self.fade {
            if let Some(p) = f.paused.take() {
                let d = now.saturating_duration_since(p);
                f.start += d;
                if let Some(s) = &mut self.started {
                    *s += d;
                }
                return true;
            }
        }
        false
    }

    /// Na het wijzigen van de cuelijst: de huidige cue terugzoeken op nummer.
    pub fn follow(&mut self, show: &Show, number: Option<CueNumber>) {
        self.current = number.and_then(|n| show.cues.index_of(n));
        self.cache = None;
    }

    pub fn status(&self, show: &Show, now: Instant) -> PlaybackStatus {
        let cues = &show.cues.cues;
        let current = self.current.and_then(|i| cues.get(i)).map(|c| c.number);
        let next = cues.get(self.current.map_or(0, |i| i + 1)).map(|c| c.number);
        let (progress, fading, paused) = match &self.fade {
            Some(f) => {
                let total = f.total();
                let p = if total <= 0.0 { 1.0 } else { (f.elapsed(now) / total).min(1.0) };
                (p, p < 1.0, f.paused.is_some())
            }
            None => (1.0, false, false),
        };
        let auto = self.waiting(show);
        let auto_in = match auto {
            Some(Trigger::Wait { seconds }) => {
                let pause = self.fade.as_ref().and_then(|f| f.paused).unwrap_or(now);
                let since =
                    self.started.map_or(0.0, |s| pause.saturating_duration_since(s).as_secs_f64());
                Some(((seconds - since).max(0.0) * 10.0).ceil() / 10.0)
            }
            _ => None,
        };
        PlaybackStatus {
            current,
            next,
            progress,
            fading,
            paused,
            auto,
            auto_in,
            mib: Vec::new(),
            lists: BTreeMap::new(),
        }
    }
}

/// Afspelen van een cuelijst op een fader. Anders dan de hoofdlijst geeft hij
/// alleen wat zijn eigen cues zetten (geen beginwaarden): wat hij niet raakt,
/// komt van de hoofdlijst eronder.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ListPlayback {
    current: Option<usize>,
    fade: Option<ListFade>,
    #[serde(with = "crate::ago::option")]
    started: Option<Instant>,
    chain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ListFade {
    from: Levels,
    #[serde(with = "crate::ago")]
    start: Instant,
    fade_in: f64,
    fade_out: f64,
    delay: f64,
}

impl ListFade {
    fn total(&self) -> f64 {
        self.delay + self.fade_in.max(self.fade_out)
    }
}

/// Wat de schermen over een cuelijst-fader moeten weten.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListStatus {
    pub current: Option<CueNumber>,
    pub next: Option<CueNumber>,
    pub progress: f64,
}

impl ListPlayback {
    fn target(list: &CueList, palettes: &Palettes, index: Option<usize>) -> Levels {
        index
            .filter(|i| *i < list.cues.len())
            .map(|i| palettes.resolve_all(&list.tracked(i)))
            .unwrap_or_default()
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// Wat de lijst nu geeft (zonder de fader erover).
    pub fn levels(&mut self, list: &CueList, palettes: &Palettes, now: Instant) -> Levels {
        let target = Self::target(list, palettes, self.current);
        let Some(f) = &self.fade else { return target };
        let el = now.saturating_duration_since(f.start).as_secs_f64();
        if el >= f.total() {
            self.fade = None;
            return target;
        }
        let mut out = Levels::new();
        let mut target = target;
        let mut olds = f.from.clone();
        for (n, attrs) in &mut target {
            if let Some(from) = olds.get_mut(n) {
                align_pixels(from, attrs);
            }
        }
        for (n, attrs) in &target {
            let from = olds.get(n);
            let entry = out.entry(*n).or_default();
            for (a, to) in attrs {
                let old = from.and_then(|m| m.get(a)).copied();
                let v = match (a == &Attribute::Dimmer, old) {
                    (true, old) => {
                        let old = old.unwrap_or(0);
                        let time = if *to < old { f.fade_out } else { f.fade_in };
                        mix(old, *to, fraction(el, f.delay, time))
                    }
                    (false, Some(old)) => mix(old, *to, fraction(el, f.delay, f.fade_in)),
                    (false, None) => *to,
                };
                entry.insert(a.clone(), v);
            }
        }
        // Wat de vorige cue had en deze niet: intensiteit loopt naar 0, de rest
        // blijft staan tot de fade klaar is.
        for (n, attrs) in &olds {
            for (a, old) in attrs {
                if target.get(n).is_some_and(|m| m.contains_key(a)) {
                    continue;
                }
                let v = if a == &Attribute::Dimmer {
                    mix(*old, 0, fraction(el, f.delay, f.fade_out))
                } else {
                    *old
                };
                out.entry(*n).or_default().insert(a.clone(), v);
            }
        }
        out
    }

    fn start(
        &mut self,
        list: &CueList,
        palettes: &Palettes,
        now: Instant,
        index: Option<usize>,
        times: (f64, f64, f64),
    ) {
        let from = self.levels(list, palettes, now);
        self.current = index;
        self.started = Some(now);
        self.chain = false;
        self.fade = Some(ListFade {
            from,
            start: now,
            fade_in: times.0,
            fade_out: times.1,
            delay: times.2,
        });
    }

    fn times(list: &CueList, i: usize) -> (f64, f64, f64) {
        let c = &list.cues[i];
        (c.fade_in, c.fade_out, c.delay)
    }

    /// Volgende cue van deze fader.
    pub fn go(&mut self, list: &CueList, palettes: &Palettes, now: Instant) -> Result<(), String> {
        let next = self.current.map_or(0, |i| i + 1);
        if next >= list.cues.len() {
            return Err(if list.cues.is_empty() {
                tr("deze cuelijst-fader heeft nog geen cues", "this cue list fader has no cues yet")
                    .into()
            } else {
                tr("dit is de laatste cue van deze fader", "this is the last cue of this fader")
                    .into()
            });
        }
        self.start(list, palettes, now, Some(next), Self::times(list, next));
        self.chain = true;
        Ok(())
    }

    /// Vorige cue (of terug naar "geen cue").
    pub fn back(
        &mut self,
        list: &CueList,
        palettes: &Palettes,
        now: Instant,
    ) -> Result<(), String> {
        match self.current {
            None => {
                Err(tr("deze fader heeft nog geen cue actief", "this fader has no active cue yet")
                    .into())
            }
            Some(0) => {
                let t = Self::times(list, 0);
                self.start(list, palettes, now, None, (t.1, t.1, 0.0));
                Ok(())
            }
            Some(i) => {
                self.start(list, palettes, now, Some(i - 1), Self::times(list, i - 1));
                Ok(())
            }
        }
    }

    /// Naar een cue van deze fader.
    pub fn goto(
        &mut self,
        list: &CueList,
        palettes: &Palettes,
        now: Instant,
        number: CueNumber,
    ) -> Result<(), String> {
        let i = list
            .index_of(number)
            .ok_or_else(|| tr!("cue {number} bestaat niet" => "cue {number} does not exist"))?;
        self.start(list, palettes, now, Some(i), Self::times(list, i));
        Ok(())
    }

    /// Lijst los: direct terug naar "geen cue".
    pub fn release(&mut self) {
        *self = ListPlayback::default();
    }

    /// Follow en Wait, net als in de hoofdlijst (alleen na GO).
    pub fn auto(&mut self, list: &CueList, palettes: &Palettes, now: Instant) -> bool {
        if !self.chain {
            return false;
        }
        let next = self.current.map_or(0, |i| i + 1);
        let Some(cue) = list.cues.get(next) else { return false };
        let since =
            self.started.map_or(f64::MAX, |s| now.saturating_duration_since(s).as_secs_f64());
        let due = match cue.trigger {
            Trigger::Go | Trigger::Timecode { .. } | Trigger::Clock { .. } => false,
            Trigger::Wait { seconds } => since >= seconds,
            Trigger::Follow => self.fade.as_ref().is_none_or(|f| since >= f.total()),
        };
        if due {
            self.start(list, palettes, now, Some(next), Self::times(list, next));
            self.chain = true;
        }
        due
    }

    /// Na het wijzigen van de lijst: de huidige cue terugzoeken op nummer.
    pub fn follow(&mut self, list: &CueList, number: Option<CueNumber>) {
        self.current = number.and_then(|n| list.index_of(n));
    }

    /// Nummer van de huidige cue.
    pub fn number(&self, list: &CueList) -> Option<CueNumber> {
        self.current.and_then(|i| list.cues.get(i)).map(|c| c.number)
    }

    pub fn status(&self, list: &CueList, now: Instant) -> ListStatus {
        let progress = self.fade.as_ref().map_or(1.0, |f| {
            let total = f.total();
            if total <= 0.0 {
                1.0
            } else {
                (now.saturating_duration_since(f.start).as_secs_f64() / total).min(1.0)
            }
        });
        ListStatus {
            current: self.number(list),
            next: list.cues.get(self.current.map_or(0, |i| i + 1)).map(|c| c.number),
            progress,
        }
    }
}

/// Handig in tests: een moment `secs` na `t`.
pub fn after(t: Instant, secs: f64) -> Instant {
    t + Duration::from_secs_f64(secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Een strip van 3 pixels als lamp 9.
    fn strip_show() -> Show {
        let mut show = crate::programmer::tests::test_show();
        let t = crate::fixture::strip_type(3, "RGB", 100).unwrap();
        let strip = crate::patch::PatchedFixture {
            options: Default::default(),
            number: 9,
            label: String::new(),
            type_key: t.key.clone(),
            mode: t.modes[0].name.clone(),
            universe: 1,
            address: 100,
        };
        show.patch.add_type(t).unwrap();
        show.patch.add(strip, 1).unwrap();
        show
    }

    #[test]
    fn pixels_tracken_en_faden() {
        use crate::cue::RecordMode;
        use crate::fixture::FULL;
        use crate::values::{Value, Values};
        let mut show = strip_show();
        let red = Attribute::Red;
        let px = red.at_pixel(2);
        let set = |list: &[(&Attribute, u16)]| -> Values {
            let m = list.iter().map(|(a, v)| ((*a).clone(), Value::Raw(*v))).collect();
            Values::from([(9, m)])
        };
        let dflt = |_: u32, a: &Attribute| if a.is_color_mix() { FULL } else { 0 };
        let n = CueNumber::whole;
        let rec = |show: &mut Show, k: u32, v: Values, mode| {
            show.cues.record(n(k), v, mode, &dflt).unwrap()
        };
        rec(&mut show, 1, set(&[(&red, 0), (&px, 1000)]), RecordMode::Track);
        rec(&mut show, 2, set(&[(&red, 2000)]), RecordMode::Track);
        let at = |show: &Show, i: usize| Playback::cue_levels(show, Some(i))[&9].clone();
        assert_eq!((at(&show, 0)[&red], at(&show, 0)[&px]), (0, 1000));
        assert!(!at(&show, 1).contains_key(&px), "hele lamp gekleurd: pixel volgt");
        // Halverwege de fade zit de pixel tussen zijn eigen kleur en die van de lamp.
        let t = Instant::now();
        let mut p = Playback::default();
        p.goto(&show, 1, t, n(1), true).unwrap();
        p.go(&show, 1, t).unwrap();
        let l = p.levels(&show, 1, after(t, 1.5));
        assert_eq!((l[&9][&red], l[&9][&px]), (1000, 1500));
        // Alleen deze cue: daarna heeft de pixel zijn kleur terug.
        show.cues.delete(n(2)).unwrap();
        rec(&mut show, 3, set(&[(&Attribute::Blue, 1)]), RecordMode::Track);
        rec(&mut show, 2, set(&[(&red, 2000)]), RecordMode::CueOnly);
        assert!(!at(&show, 1).contains_key(&px));
        assert_eq!((at(&show, 2)[&red], at(&show, 2)[&px]), (0, 1000));
        // Een losse pixel alleen in deze cue: daarna weer de kleur van de lamp.
        let px3 = red.at_pixel(3);
        show.cues.update(n(2), set(&[(&px3, 7)]), RecordMode::CueOnly, &dflt).unwrap();
        assert_eq!(at(&show, 1)[&px3], 7);
        let last = at(&show, 2);
        assert_eq!((last[&px], crate::values::level_of(&last, &px3)), (1000, Some(0)));
    }
    use crate::cue::RecordMode;
    use crate::values::{Value, Values};
    const FULL: u16 = u16::MAX;

    fn show() -> Show {
        let mut s = crate::programmer::tests::test_show();
        let mut v1 = Values::new();
        v1.entry(1).or_default().insert(Attribute::Dimmer, Value::Raw(1000));
        s.cues.record("1".parse().unwrap(), v1, RecordMode::Track, &|_, _| 0).unwrap();
        let mut v2 = Values::new();
        v2.entry(1).or_default().insert(Attribute::Dimmer, Value::Raw(0));
        v2.entry(2).or_default().insert(Attribute::Dimmer, Value::Raw(2000));
        s.cues.record("2".parse().unwrap(), v2, RecordMode::Track, &|_, _| 0).unwrap();
        s.cues.cues[0].fade_in = 2.0;
        s.cues.cues[1].fade_in = 1.0;
        s.cues.cues[1].fade_out = 4.0;
        s
    }

    fn dim(l: &Levels, f: u32) -> u16 {
        l[&f][&Attribute::Dimmer]
    }

    #[test]
    fn go_fadet_in_de_tijd_van_de_cue() {
        let s = show();
        let mut p = Playback::default();
        let t = Instant::now();
        assert_eq!(dim(&p.levels(&s, 0, t), 1), 0);
        p.go(&s, 0, t).unwrap();
        assert_eq!(dim(&p.levels(&s, 0, after(t, 1.0)), 1), 500, "halverwege 2 s");
        assert_eq!(dim(&p.levels(&s, 0, after(t, 2.5)), 1), 1000);
        // Cue 2: 1 omlaag in 4 s, 2 omhoog in 1 s.
        let t2 = after(t, 3.0);
        p.go(&s, 0, t2).unwrap();
        let l = p.levels(&s, 0, after(t2, 1.0));
        assert_eq!(dim(&l, 2), 2000);
        assert_eq!(dim(&l, 1), 750);
        assert!(p.status(&s, after(t2, 1.0)).fading);
        assert_eq!(dim(&p.levels(&s, 0, after(t2, 5.0)), 1), 0);
        assert!(!p.status(&s, after(t2, 5.0)).fading);
        assert!(p.go(&s, 0, after(t2, 6.0)).unwrap_err().contains("laatste"));
    }

    #[test]
    fn pauze_en_back() {
        let s = show();
        let mut p = Playback::default();
        let t = Instant::now();
        p.go(&s, 0, t).unwrap();
        assert!(p.pause(after(t, 1.0)));
        assert_eq!(dim(&p.levels(&s, 0, after(t, 10.0)), 1), 500, "staat stil");
        p.go(&s, 0, after(t, 10.0)).unwrap(); // GO hervat
        assert_eq!(dim(&p.levels(&s, 0, after(t, 10.5)), 1), 750);
        assert_eq!(p.status(&s, after(t, 20.0)).current, Some("1".parse().unwrap()));
        p.back(&s, 0, after(t, 20.0)).unwrap();
        assert_eq!(p.current(), None);
        assert_eq!(dim(&p.levels(&s, 0, after(t, 30.0)), 1), 0);
    }

    #[test]
    fn follow_en_wait() {
        let mut s = show();
        // Een derde cue die 1,5 s na cue 2 vanzelf start, en cue 2 volgt cue 1.
        let mut v3 = Values::new();
        v3.entry(2).or_default().insert(Attribute::Dimmer, Value::Raw(500));
        s.cues.record("3".parse().unwrap(), v3, RecordMode::Track, &|_, _| 0).unwrap();
        s.cues.cues[0].fade_out = 2.0;
        s.cues.cues[1].trigger = Trigger::Follow;
        s.cues.cues[2].trigger = Trigger::Wait { seconds: 1.5 };
        let mut p = Playback::default();
        let t = Instant::now();
        p.go(&s, 0, t).unwrap();
        assert!(!p.auto(&s, 0, after(t, 1.0)), "cue 1 fadet nog (2 s)");
        assert_eq!(p.status(&s, after(t, 1.0)).auto, Some(Trigger::Follow));
        assert!(p.auto(&s, 0, after(t, 2.0)), "cue 1 klaar: cue 2 start");
        assert_eq!(p.status(&s, after(t, 2.0)).current, Some("2".parse().unwrap()));
        assert_eq!(p.status(&s, after(t, 2.5)).auto_in, Some(1.0));
        assert!(!p.auto(&s, 0, after(t, 3.0)));
        assert!(p.auto(&s, 0, after(t, 3.5)), "1,5 s na cue 2");
        assert_eq!(p.status(&s, after(t, 3.5)).current, Some("3".parse().unwrap()));
        assert!(!p.auto(&s, 0, after(t, 9.0)), "einde van de lijst");
        // Na Back loopt er niets vanzelf.
        p.back(&s, 0, after(t, 10.0)).unwrap();
        assert!(!p.auto(&s, 0, after(t, 20.0)));
        assert_eq!(p.status(&s, after(t, 20.0)).auto, None);
        // Pauze houdt een Wait vast.
        p.goto(&s, 0, after(t, 30.0), "1".parse().unwrap(), true).unwrap();
        p.go(&s, 0, after(t, 30.0)).unwrap();
        assert!(p.pause(after(t, 30.5)));
        assert!(!p.auto(&s, 0, after(t, 40.0)));
        p.go(&s, 0, after(t, 40.0)).unwrap(); // hervat
        assert!(!p.auto(&s, 0, after(t, 40.9)));
        assert!(p.auto(&s, 0, after(t, 41.0)));
    }

    #[test]
    fn move_in_black() {
        let mut s = show();
        // Cue 3: lamp 5 (RGB) gaat aan in rood. In cue 1 en 2 is hij uit.
        let mut v3 = Values::new();
        v3.entry(5).or_default().insert(Attribute::Dimmer, Value::Raw(FULL));
        v3.entry(5).or_default().insert(Attribute::Red, Value::Raw(FULL));
        v3.entry(5).or_default().insert(Attribute::Green, Value::Raw(0));
        s.cues.record("3".parse().unwrap(), v3, RecordMode::Track, &|_, _| 0).unwrap();
        let green = |l: &Levels| l[&5][&Attribute::Green];
        let mut p = Playback::default();
        let t = Instant::now();
        p.go(&s, 0, t).unwrap();
        p.go(&s, 0, after(t, 1.0)).unwrap();
        // Uit: lamp 5 blijft wit staan.
        assert_eq!(green(&p.levels(&s, 0, after(t, 20.0))), FULL);
        // Aan: na de fade en 1 s wachten schuift hij in 2 s naar rood.
        s.mib.on = true;
        let mut p = Playback::default();
        p.go(&s, 1, t).unwrap();
        p.go(&s, 1, after(t, 1.0)).unwrap();
        let done = 1.0 + 4.0; // cue 2: uit in 4 s
        assert_eq!(green(&p.levels(&s, 1, after(t, done + 0.5))), FULL, "nog niet");
        assert!(p.mib_fixtures(&s, 1, after(t, done + 0.5)).is_empty());
        let mid = green(&p.levels(&s, 1, after(t, done + 2.0)));
        assert!(mid > 0 && mid < FULL, "halverwege: {mid}");
        assert_eq!(p.mib_fixtures(&s, 1, after(t, done + 2.0)), [5]);
        assert_eq!(green(&p.levels(&s, 1, after(t, done + 3.5))), 0, "klaar");
        assert_eq!(p.levels(&s, 1, after(t, done + 3.5))[&5][&Attribute::Dimmer], 0, "blijft uit");
        // GO naar cue 3: de kleur staat al goed, alleen de intensiteit fadet.
        p.go(&s, 1, after(t, 10.0)).unwrap();
        let l = p.levels(&s, 1, after(t, 10.5));
        assert_eq!(green(&l), 0);
        assert!(l[&5][&Attribute::Dimmer] > 0);
        // Lamp 1 gaat in cue 3 niet aan: die blijft gewoon staan.
        assert!(!p.mib_fixtures(&s, 1, after(t, 10.5)).contains(&1));
    }

    #[test]
    fn tijden_per_soort() {
        let mut s = show();
        let mut v = Values::new();
        v.entry(5).or_default().insert(Attribute::Red, Value::Raw(0));
        v.entry(5).or_default().insert(Attribute::Dimmer, Value::Raw(1000));
        s.cues.cues[0].values = v;
        s.cues.cues[0].fade_in = 1.0;
        s.cues.cues[0].times.color = Some(crate::cue::Timing { fade: 4.0, delay: 2.0 });
        let mut p = Playback::default();
        let t = Instant::now();
        p.go(&s, 0, t).unwrap();
        let l = p.levels(&s, 0, after(t, 1.0));
        assert_eq!(l[&5][&Attribute::Dimmer], 1000, "intensiteit in 1 s");
        assert_eq!(l[&5][&Attribute::Red], u16::MAX, "kleur wacht 2 s");
        let l = p.levels(&s, 0, after(t, 4.0));
        assert_eq!(l[&5][&Attribute::Red], u16::MAX / 2 + 1, "halverwege 4 s");
        assert!(p.status(&s, after(t, 5.0)).fading, "totaal 6 s");
        assert_eq!(p.levels(&s, 0, after(t, 6.0))[&5][&Attribute::Red], 0);
    }

    #[test]
    fn part_cues() {
        let mut s = show();
        // Cue 2: lamp 2 omhoog in 1 s; als deel: pas na 2 s, in 4 s.
        s.cues.cues[1].parts =
            vec![crate::cue::Part { fixtures: vec![2], fade_in: 4.0, fade_out: 4.0, delay: 2.0 }];
        let mut p = Playback::default();
        let t = Instant::now();
        p.goto(&s, 0, t, "1".parse().unwrap(), true).unwrap();
        p.go(&s, 0, t).unwrap();
        let l = p.levels(&s, 0, after(t, 1.0));
        assert_eq!(dim(&l, 2), 0, "deel wacht nog");
        assert_eq!(dim(&l, 1), 750, "lamp 1 volgt de cue (uit in 4 s)");
        assert_eq!(dim(&p.levels(&s, 0, after(t, 4.0)), 2), 1000, "halverwege");
        assert!(p.status(&s, after(t, 5.5)).fading, "totaal 6 s");
        assert_eq!(dim(&p.levels(&s, 0, after(t, 6.0)), 2), 2000);
    }

    #[test]
    fn goto_direct_en_tracking() {
        let s = show();
        let mut p = Playback::default();
        let t = Instant::now();
        p.goto(&s, 0, t, "2".parse().unwrap(), true).unwrap();
        let l = p.levels(&s, 0, t);
        assert_eq!(dim(&l, 2), 2000);
        assert_eq!(dim(&l, 1), 0);
        // Beginwaarden voor wat geen cue zet: RGB-kleur vol.
        assert_eq!(l[&5][&Attribute::Red], u16::MAX);
        assert!(p.goto(&s, 0, t, "9".parse().unwrap(), true).is_err());
    }
}
