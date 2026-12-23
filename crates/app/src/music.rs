//! Meeluisteren met de muziek, zodat effecten op de maat lopen.
//!
//! [`BeatClock`] telt de tellen. Hij loopt altijd door op het laatste tempo;
//! het meeluisteren (en meetikken) stuurt hem alleen bij. Valt de muziek weg,
//! dan staat het licht dus niet stil. Een eigen thread houdt de geluidsingangen
//! open, ook die voor LTC (zie [`crate::timecode`]).

use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sterklicht_control::sound_input::{self, AudioInput, Heard, SoundInput, Steer, Want};
use sterklicht_lang::tr;
use tokio::sync::broadcast;

use crate::show::ShowControl;
use crate::timecode::TimeCtl;
use crate::web::{to_json, ServerMsg};

/// Over deze tijd (s) halen we een verschil met de muziek in.
const CATCH_UP: f64 = 0.4;
/// Zo lang na een tik hoort de volgende er nog bij.
const TAP_GAP: Duration = Duration::from_secs(2);
/// Vanaf zoveel tikken geldt het tempo ervan.
const TAPS: usize = 4;
/// Zo lang na de laatste gevonden tel heet de maat nog gevonden.
const FOUND_HOLD: Duration = Duration::from_secs(2);
/// Zo lang na het laatste geluid tellen we een LTC-ingang als stil.
const SOUND_HOLD: Duration = Duration::from_secs(1);
/// Meest wat het licht eerder of later kan, in milliseconden.
const MAX_EARLY: i32 = 500;

/// Telt de tellen van de muziek.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatClock {
    /// Stand (in tellen) op `at`, en tellen per seconde.
    pos: f64,
    #[serde(with = "sterklicht_show::ago")]
    at: Instant,
    rate: f64,
    /// Nog in te halen tellen, uitgesmeerd over [`CATCH_UP`].
    fix: f64,
    /// Welke tel een 1 is, en hoe vaak die is aangewezen.
    one: f64,
    ones: u64,
    #[serde(skip)]
    taps: Vec<Instant>,
    /// Tikken die het meeluisteren nog niet kent.
    #[serde(skip)]
    news: Vec<Steer>,
    /// Wanneer de maat voor het laatst in de muziek is gevonden.
    #[serde(skip)]
    found: Option<Instant>,
    /// Hoeveel seconden het licht voorloopt.
    #[serde(skip)]
    early: f64,
}

impl BeatClock {
    pub fn new(now: Instant) -> Self {
        Self {
            pos: 0.0,
            at: now,
            rate: 2.0,
            fix: 0.0,
            one: 0.0,
            ones: 0,
            taps: Vec::new(),
            news: Vec::new(),
            found: None,
            early: 0.0,
        }
    }

    /// Een kopie om te versturen, geteld vanaf nu.
    pub fn snapshot(&self, now: Instant) -> Self {
        Self { pos: self.heard_at(now), at: now, fix: 0.0, ..self.clone() }
    }

    /// Neemt de stand van een andere computer over. Meetikken en de vertraging
    /// van het geluid horen bij deze computer.
    pub fn adopt(&mut self, other: Self) {
        let (found, early) = (self.found, self.early);
        *self = Self { found, early, ..other };
    }

    pub fn bpm(&self) -> f64 {
        self.rate * 60.0
    }

    /// De 1 van de maat, als stand van de klok.
    pub fn one(&self) -> f64 {
        self.one
    }

    /// Verandert als iemand een nieuwe 1 aanwijst.
    pub fn ones(&self) -> u64 {
        self.ones
    }

    fn heard_at(&self, t: Instant) -> f64 {
        let dt = t.saturating_duration_since(self.at).as_secs_f64();
        self.pos + self.rate * dt + self.fix * (dt / CATCH_UP).min(1.0)
    }

    /// Hoeveel tellen er geweest zijn, voor het licht dat nu naar buiten gaat.
    pub fn position(&self, now: Instant) -> f64 {
        // Later is hetzelfde als een stukje terug in de tellen.
        if self.early < 0.0 {
            return self.heard_at(now) + self.early * self.rate;
        }
        self.heard_at(now + Duration::from_secs_f64(self.early))
    }

    pub fn set_early(&mut self, ms: i32) {
        self.early = ms as f64 / 1000.0;
    }

    /// De muziek: dit tempo, met een tel op `beat`.
    pub fn follow(&mut self, bpm: f64, beat: Instant, now: Instant) {
        let rate = bpm / 60.0;
        if !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let pos = self.heard_at(now);
        // Kleine verschillen in het tempo zijn meetfouten.
        let close = (rate / self.rate - 1.0).abs() < 0.04;
        self.rate = if close { self.rate + 0.3 * (rate - self.rate) } else { rate };
        // Zo ver zijn we volgens de muziek in de tel.
        let since = now.saturating_duration_since(beat).as_secs_f64() * self.rate;
        let off = since - pos;
        let fix = off - off.round();
        // Nooit terug, en niet met een ruk vooruit.
        let step = self.rate * CATCH_UP;
        (self.pos, self.at) = (pos, now);
        self.fix = fix.clamp(-0.5 * step, step);
        self.found = Some(now);
    }

    /// Iemand tikt mee. De eerste tik is de 1.
    pub fn tap(&mut self, now: Instant) {
        if self.taps.last().is_some_and(|t| now.saturating_duration_since(*t) > TAP_GAP) {
            self.taps.clear();
        }
        self.taps.push(now);
        let n = self.taps.len();
        if n == 1 {
            self.ones += 1;
        }
        self.pos = self.heard_at(now).round();
        (self.at, self.fix) = (now, 0.0);
        self.one = self.pos - (n - 1) as f64;
        self.news.push(Steer::Tap(now));
        if n >= TAPS {
            // Het gemiddelde van de laatste acht.
            let from = n.saturating_sub(9);
            let gap = (now - self.taps[from]).as_secs_f64() / (n - 1 - from) as f64;
            // Twee keer op dezelfde knop stuiteren is geen tempo.
            let rate = (1.0 / gap.max(0.01)).clamp(0.5, 5.0);
            self.rate = rate;
            self.news.push(Steer::Tempo((rate * 60.0) as f32));
        }
    }

    fn found(&self, now: Instant) -> bool {
        self.found.is_some_and(|t| now.saturating_duration_since(t) < FOUND_HOLD)
    }
}

/// Bewaarde instellingen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSettings {
    /// Meeluisteren aan of uit.
    pub on: bool,
    /// Geluidsingang; leeg is de standaardingang.
    pub input: String,
    /// Kanaal van de ingang, vanaf 1; 0 is alles samen.
    pub channel: u16,
    /// Hoeveel milliseconden het licht eerder komt (negatief: later).
    pub early_ms: i32,
}

impl MusicSettings {
    pub fn check(self) -> Result<Self, String> {
        if self.channel > 64 {
            return Err(
                tr("het kanaal gaat van 1 tot 64", "the channel ranges from 1 to 64").into()
            );
        }
        if self.early_ms.abs() > MAX_EARLY {
            return Err(
                tr!("eerder of later kan hooguit {MAX_EARLY} milliseconden" => "earlier or later can be at most {MAX_EARLY} milliseconds"),
            );
        }
        Ok(self)
    }
}

/// Wat de schermen over de muziek weten.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MusicInfo {
    pub settings: MusicSettings,
    pub inputs: Vec<AudioInput>,
    pub error: Option<String>,
    /// Hoe hard het geluid binnenkomt, 0..=10.
    pub level: u8,
    /// De maat is nu te horen.
    pub found: bool,
    pub bpm: f64,
    /// Er loopt een effect op de maat.
    pub used: bool,
    /// De tel in de maat (0..=3), als er iets mee gebeurt.
    pub beat: Option<u8>,
}

#[derive(Default)]
struct Inner {
    settings: MusicSettings,
    inputs: Vec<AudioInput>,
    scan: bool,
    error: Option<String>,
    level: u8,
}

/// Meeluisteren met de muziek.
#[derive(Clone)]
pub struct MusicCtl {
    inner: Arc<Mutex<Inner>>,
    show: ShowControl,
}

impl MusicCtl {
    pub fn new(show: ShowControl, settings: MusicSettings) -> Self {
        let ctl =
            Self { inner: Arc::new(Mutex::new(Inner { scan: true, ..Default::default() })), show };
        ctl.set(settings);
        ctl
    }

    // Volgorde van de sloten: eerst `inner`, dan pas de show.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set(&self, settings: MusicSettings) {
        let mut i = self.lock();
        self.show.lock().beat.set_early(settings.early_ms);
        if settings.on != i.settings.on || settings.input != i.settings.input {
            (i.error, i.level) = (None, 0);
        }
        i.settings = settings;
    }

    /// Zet het meeluisteren aan of uit. Geeft de instellingen, om te bewaren.
    pub fn listen(&self, on: bool) -> MusicSettings {
        let settings = MusicSettings { on, ..self.lock().settings.clone() };
        self.set(settings.clone());
        settings
    }

    pub fn scan_inputs(&self) {
        self.lock().scan = true;
    }

    pub fn info(&self) -> MusicInfo {
        let i = self.lock();
        let now = Instant::now();
        let core = self.show.lock();
        let used = core.effects.on_beat() || core.cue_fx.on_beat() || core.sub_fx.on_beat();
        let beat = (core.beat.position(now) - core.beat.one() + 1e-6).floor() as i64;
        MusicInfo {
            settings: i.settings.clone(),
            inputs: i.inputs.clone(),
            error: i.error.clone(),
            level: i.level,
            found: i.settings.on && core.beat.found(now),
            bpm: core.beat.bpm().round(),
            used,
            beat: (used || i.settings.on).then_some(beat.rem_euclid(4) as u8),
        }
    }

    /// De ingang die open moet voor de muziek, met het kanaal.
    fn wanted(&self) -> Option<(String, u16)> {
        let i = self.lock();
        i.settings.on.then(|| (i.settings.input.clone(), i.settings.channel))
    }

    fn state(&self, level: f32, error: Option<String>) {
        let mut i = self.lock();
        // Van -60 tot 0 dB in tien stapjes.
        i.level = ((20.0 * level.max(1e-6).log10() + 60.0) / 6.0).clamp(0.0, 10.0).round() as u8;
        i.error = error;
    }
}

/// Start de thread voor de geluidsingangen.
pub fn spawn(music: MusicCtl, time: TimeCtl, screens: broadcast::Sender<String>) {
    thread::Builder::new()
        .name("geluid".into())
        .spawn(move || run(music, time, screens))
        .expect("kan de geluid-thread niet starten");
}

/// Een ingang die open is, of die (nog) niet open wil.
struct Port {
    id: String,
    want: Want,
    input: Result<SoundInput, String>,
    /// Wanneer openen voor het laatst is geprobeerd.
    tried: Instant,
    /// Wanneer er voor het laatst geluid op was (voor LTC).
    heard: Option<Instant>,
}

impl Port {
    fn open(id: String, want: Want) -> Self {
        let input = SoundInput::open(&id, want);
        if input.is_ok() {
            let name = if id.is_empty() { "de standaardingang" } else { &id };
            log::info!("Luistert naar {name}");
        }
        Self { id, want, input, tried: Instant::now(), heard: None }
    }
}

/// Welke ingangen open moeten, en waarvoor. LTC en muziek delen een ingang.
fn wanted(ltc: Option<String>, music: Option<(String, u16)>) -> Vec<(String, Want)> {
    let mut out: Vec<(String, Want)> = Vec::new();
    if let Some(id) = ltc {
        out.push((id, Want { ltc: true, beat: None }));
    }
    if let Some((id, channel)) = music {
        match out.iter_mut().find(|(other, _)| *other == id) {
            Some((_, w)) => w.beat = Some(channel),
            None => out.push((id, Want { ltc: false, beat: Some(channel) })),
        }
    }
    out
}

fn run(music: MusicCtl, time: TimeCtl, screens: broadcast::Sender<String>) {
    let mut ports: Vec<Port> = Vec::new();
    let mut sent: Option<(MusicInfo, Instant)> = None;
    loop {
        let want = wanted(time.ltc_input(), music.wanted());
        let scan_time = time.take_scan();
        if std::mem::take(&mut music.lock().scan) || scan_time {
            let found = sound_input::inputs();
            time.set_inputs(found.clone());
            music.lock().inputs = found;
        }
        // Eerst dicht, dan pas open: het kan dezelfde ingang zijn.
        let retry = |p: &Port| p.input.is_err() && p.tried.elapsed() > Duration::from_secs(2);
        ports.retain(|p| want.contains(&(p.id.clone(), p.want)) && !retry(p));
        for (id, w) in &want {
            if !ports.iter().any(|p| p.id == *id) {
                ports.push(Port::open(id.clone(), *w));
            }
        }
        let news = std::mem::take(&mut music.show.lock().beat.news);
        for p in &mut ports {
            listen(p, &music, &time, &news);
        }
        // De schermen krijgen elke tel, en verder hooguit tien keer per seconde.
        let info = music.info();
        let due = sent.as_ref().is_none_or(|(old, at)| {
            *old != info && (old.beat != info.beat || at.elapsed() >= Duration::from_millis(100))
        });
        if due {
            let _ = screens.send(to_json(&ServerMsg::Music(info.clone())));
            sent = Some((info, Instant::now()));
        }
        thread::sleep(Duration::from_millis(if ports.is_empty() { 25 } else { 10 }));
    }
}

/// Verwerkt wat er op een ingang binnenkwam.
fn listen(p: &mut Port, music: &MusicCtl, time: &TimeCtl, news: &[Steer]) {
    let now = Instant::now();
    let mut lost = None;
    if let Ok(input) = &p.input {
        if p.want.beat.is_some() {
            news.iter().for_each(|s| input.steer(*s));
        }
        loop {
            match input.next() {
                Ok(Some(Heard::Time(m, end))) => time.ltc(m, end, now),
                Ok(Some(Heard::Beat { bpm, at })) => {
                    // Een reservecomputer die meeloopt, krijgt de maat van de ander.
                    if !music.show.passive() {
                        music.show.lock().beat.follow(bpm as f64, at, now);
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    lost = Some(e);
                    break;
                }
            }
        }
        if input.heard() {
            p.heard = Some(now);
        }
    }
    if let Some(e) = lost {
        // Misschien is het kabeltje eruit: straks opnieuw proberen.
        (p.input, p.tried, p.heard) = (Err(e), now, None);
    }
    let error = p.input.as_ref().err().cloned();
    if p.want.ltc {
        time.ltc_state(p.heard.is_some_and(|h| now - h < SOUND_HOLD), error.clone());
    }
    if p.want.beat.is_some() {
        music.state(p.input.as_ref().map_or(0.0, SoundInput::level), error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn volgt_de_muziek_zonder_terug_te_springen() {
        let t0 = Instant::now();
        let mut c = BeatClock::new(t0);
        // De muziek: 100 BPM, met een tel op 250 ms.
        let beat = |n: u64| t0 + ms(250 + 600 * n);
        let mut last = 0.0;
        for i in 0..200u64 {
            let now = t0 + ms(1000 + 50 * i);
            if i % 5 == 0 {
                let n = (1000 + 50 * i - 250) / 600;
                c.follow(100.0, beat(n), now);
            }
            let p = c.position(now);
            assert!(p >= last, "nooit terug");
            assert!(p - last < 3.0, "geen ruk");
            last = p;
        }
        assert!((c.bpm() - 100.0).abs() < 0.1);
        let p = c.position(beat(30));
        assert!((p - p.round()).abs() < 0.02, "de tel valt gelijk: {p}");
        // De muziek stopt: hij telt door.
        assert!((c.position(beat(40)) - p - 10.0).abs() < 0.02);
    }

    #[test]
    fn meetikken_geeft_de_1_en_na_vier_tikken_het_tempo() {
        let t0 = Instant::now();
        let mut c = BeatClock::new(t0);
        c.tap(t0 + ms(3700));
        assert_eq!(c.position(t0 + ms(3700)), c.one());
        assert_eq!(c.bpm(), 120.0, "één tik verandert het tempo niet");
        for i in 1..4 {
            c.tap(t0 + ms(3700 + 750 * i));
        }
        assert!((c.bpm() - 80.0).abs() < 0.01);
        assert_eq!(c.position(t0 + ms(3700 + 2250)) - c.one(), 3.0, "de eerste tik is de 1");
        assert_eq!(c.ones(), 1);
        c.tap(t0 + ms(20_000));
        assert!((c.bpm() - 80.0).abs() < 0.01);
        assert_eq!(c.ones(), 2);
    }

    #[test]
    fn eerder_en_later() {
        let t0 = Instant::now();
        let mut c = BeatClock::new(t0);
        c.set_early(100);
        assert!((c.position(t0 + ms(1000)) - 2.2).abs() < 1e-6);
        c.set_early(-100);
        assert!((c.position(t0 + ms(1000)) - 1.8).abs() < 1e-6);
    }

    #[test]
    fn een_ingang_voor_twee() {
        let both = wanted(Some("a".into()), Some(("a".into(), 2)));
        assert_eq!(both, [("a".to_string(), Want { ltc: true, beat: Some(2) })]);
        assert_eq!(wanted(Some("a".into()), Some(("b".into(), 0))).len(), 2);
        assert!(wanted(None, None).is_empty());
    }
}
