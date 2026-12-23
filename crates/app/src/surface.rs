//! Koppeling tussen een bedieningspaneel (nu de BCF2000) en Sterklicht.
//!
//! Het paneel heeft twee standen. Je wisselt met de **achtste draaiknop
//! indrukken**, of op het scherm (tabblad Faders of Kanalen).
//!
//! **Altijd** (in beide standen), onderste knoppenrij:
//! - knop 1: Back, knop 2: GO, knop 3: Pause (lampje = gepauzeerd).
//!
//! **Stand Kanalen**: de 8 faders bedienen een "bank" van 8 DMX-kanalen.
//! - fader 1–8: kanaal (begin van de bank + 0..7);
//! - bovenste knoppenrij 1–8: kanaal aan op vol, of weer uit;
//! - onderste knoppenrij 5 en 6: vorige / volgende universe;
//! - onderste knoppenrij 7 en 8: vorige / volgende 8 kanalen.
//! - draaiknop 1–8: de encoderbalk op het scherm (Programmeren). Het scherm
//!   zegt welke eigenschappen erop liggen; de knop zet die eigenschap voor de
//!   geselecteerde armaturen en de lichtkrans toont de waarde van de eerste.
//!
//! **Stand Masters**: submasters en grandmaster.
//! - fader 1–7: submaster (pagina × 7 + 1 … 7); fader 8: grandmaster;
//! - bovenste knoppenrij 1–7: submaster vol of weer uit; knop 8: blackout;
//! - onderste knoppenrij 5 en 6: vorige / volgende pagina met submasters;
//! - draaiknop 1–7: snelheid van de effecten op die submaster (midden =
//!   normaal, links ¼×, rechts 4×); draaiknop 8: snelheid van alle effecten.
//!
//! **Eigen indeling**: in Beheer > Bediening staat een tekening van het
//! paneel. Daar kun je per stand elke knop, fader of draaiknop een andere
//! functie geven (zie [`PanelAssign`]); die gaat dan voor de standaard. Het
//! indrukken van draaiknop 8 (stand wisselen) ligt vast.
//!
//! Verandert iets ergens anders (op een scherm, een cue), dan bewegen de
//! motorfaders mee. Een fader die net is aangeraakt, krijgt even geen
//! terugkoppeling, zodat de motor niet tegen je hand in duwt.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_control::{ControlEvent, Feedback, SharedSurface, SurfaceMsg};
use sterklicht_core::SharedState;
use sterklicht_show::fixture::Attribute;
use tokio::sync::broadcast;

use crate::actions::{self, Action};
use crate::show::{ShowCmd, ShowControl};
use crate::web::{show_msgs, to_json, ServerMsg};

/// Aantal faders per bank.
pub const BANK: u16 = 8;
/// Hoogste beginkanaal van een bank (505–512).
pub const LAST_BANK_START: u16 = 512 - BANK + 1;
/// Submasters per pagina in de stand Masters (fader 8 is de grandmaster).
pub const SUBS_PER_PAGE: u32 = 7;
/// Hoogste paginanummer (submasters 1–99).
pub const LAST_SUB_PAGE: u32 = 14;

/// Hoe lang een aangeraakte fader geen terugkoppeling krijgt.
const HANDS_OFF: Duration = Duration::from_millis(300);

const BTN_BACK: u8 = 8;
const BTN_GO: u8 = 9;
const BTN_PAUSE: u8 = 10;
const BTN_UNIVERSE_DOWN: u8 = 12;
const BTN_UNIVERSE_UP: u8 = 13;
const BTN_BANK_DOWN: u8 = 14;
const BTN_BANK_UP: u8 = 15;
const BTN_PAGE_DOWN: u8 = 12;
const BTN_PAGE_UP: u8 = 13;
const BTN_MODE: u8 = 23;
/// Knoppen die alleen even iets doen: hun lampje gaat na het indrukken weer uit.
const MOMENTARY: [u8; 7] =
    [BTN_BACK, BTN_GO, BTN_UNIVERSE_DOWN, BTN_UNIVERSE_UP, BTN_BANK_DOWN, BTN_BANK_UP, BTN_MODE];

/// Stand van het paneel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelMode {
    #[default]
    Channels,
    Masters,
}

/// Eén bedieningselement van het paneel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "lowercase")]
pub enum Element {
    /// Fader 0–7.
    Fader(u8),
    /// Draaiknop 0–7.
    Encoder(u8),
    /// Knop: 0–7 bovenste rij, 8–15 onderste rij, 16–23 draaiknop indrukken.
    Button(u8),
}

impl Element {
    fn of(ev: ControlEvent) -> Self {
        match ev {
            ControlEvent::Fader { index, .. } => Element::Fader(index),
            ControlEvent::Encoder { index, .. } => Element::Encoder(index),
            ControlEvent::Button { index, .. } => Element::Button(index),
        }
    }

    fn valid(self) -> bool {
        match self {
            Element::Fader(i) | Element::Encoder(i) => i < 8,
            Element::Button(i) => i < 24 && i != BTN_MODE,
        }
    }
}

/// Een eigen functie op een element van het paneel, in één stand.
/// `action: None` = het element doet in die stand niets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelAssign {
    pub mode: PanelMode,
    pub element: Element,
    pub action: Option<Action>,
}

/// Welke MIDI-berichten het paneel stuurt (Beheer > Bediening > BCF2000).
/// Standaard de fabrieksindeling van preset 1. Elk blok is 8 CC-nummers op een rij.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelMidi {
    /// MIDI-kanaal 1–16.
    pub channel: u8,
    pub faders: u8,
    pub encoders: u8,
    pub encoder_push: u8,
    pub top_row: u8,
    pub bottom_row: u8,
}

impl Default for PanelMidi {
    fn default() -> Self {
        Self::from_map(sterklicht_control::Bcf2000Map::default())
    }
}

impl PanelMidi {
    pub fn from_map(m: sterklicht_control::Bcf2000Map) -> Self {
        Self {
            channel: m.channel + 1,
            faders: m.faders,
            encoders: m.encoders,
            encoder_push: m.encoder_push,
            top_row: m.top_row,
            bottom_row: m.bottom_row,
        }
    }

    /// Zet om naar de indeling van de MIDI-laag, of zegt wat er niet klopt.
    pub fn to_map(self) -> Result<sterklicht_control::Bcf2000Map, String> {
        if !(1..=16).contains(&self.channel) {
            return Err(tr(
                "Het MIDI-kanaal gaat van 1 tot 16.",
                "The MIDI channel goes from 1 to 16.",
            )
            .into());
        }
        let m = sterklicht_control::Bcf2000Map {
            channel: self.channel - 1,
            faders: self.faders,
            encoders: self.encoders,
            encoder_push: self.encoder_push,
            top_row: self.top_row,
            bottom_row: self.bottom_row,
        };
        m.check().map(|_| m)
    }
}

/// Wat de schermen over het paneel weten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SurfaceInfo {
    /// Naam van het verbonden paneel, of `None` als er geen is.
    pub name: Option<String>,
    pub mode: PanelMode,
    pub universe: u16,
    pub first_channel: u16,
    pub size: u16,
    /// Pagina met submasters (0 = submasters 1–7).
    pub sub_page: u32,
    /// Eigenschappen op de draaiknoppen 1–8 in de stand Kanalen (de
    /// encoderbalk op het scherm). Leeg = de draaiknoppen doen niets.
    pub encoders: Vec<Attribute>,
    /// Eigen functies (in Beheer gekozen); de rest is de standaardindeling.
    pub custom: Vec<PanelAssign>,
    /// Het paneel stuurt berichten die niet bij de indeling passen (andere preset).
    pub foreign: bool,
    /// Kanaal en CC-nummers die Sterklicht van het paneel verwacht.
    pub midi: PanelMidi,
    /// Instellen van het paneel: "busy", "ok" of de foutmelding. `None` = niet gedaan.
    pub program: Option<String>,
}

impl SurfaceInfo {
    pub fn new() -> Self {
        Self {
            name: None,
            mode: PanelMode::Channels,
            universe: 1,
            first_channel: 1,
            size: BANK,
            sub_page: 0,
            encoders: Vec::new(),
            custom: Vec::new(),
            foreign: false,
            midi: PanelMidi::default(),
            program: None,
        }
    }
}

pub type SharedInfo = Arc<Mutex<SurfaceInfo>>;

/// Rondt een beginkanaal af naar het begin van een bank (1, 9, 17, …).
pub fn bank_start(channel: u16) -> u16 {
    let c = channel.clamp(1, 512);
    ((c - 1) / BANK) * BANK + 1
}

/// Submasternummer onder fader `index` (0..7) op een pagina.
pub fn sub_id(page: u32, index: u8) -> u32 {
    page * SUBS_PER_PAGE + index as u32 + 1
}

/// De logica van de koppeling, los van MIDI en threads (zodat hij te testen is).
pub struct Link {
    dmx: SharedState,
    info: SharedInfo,
    show: ShowControl,
    universes: u16,
    last_fader: [Option<u8>; 8],
    last_led: [Option<bool>; 24],
    last_enc: [Option<u8>; 8],
    touched: [Option<Instant>; 8],
    /// Knoppen waarvan het lampje uit moet.
    clear_leds: Vec<u8>,
    last_mode: PanelMode,
    last_page: u32,
}

fn level8(v: u16) -> u8 {
    (v >> 8) as u8
}

impl Link {
    pub fn new(dmx: SharedState, info: SharedInfo, show: ShowControl, universes: u16) -> Self {
        Self {
            dmx,
            info,
            show,
            universes,
            last_fader: [None; 8],
            last_led: [None; 24],
            last_enc: [None; 8],
            touched: [None; 8],
            clear_leds: Vec::new(),
            last_mode: PanelMode::Channels,
            last_page: 0,
        }
    }

    fn info(&self) -> SurfaceInfo {
        self.info.lock().map(|i| i.clone()).unwrap_or_else(|_| SurfaceInfo::new())
    }

    #[cfg(test)]
    fn bank(&self) -> (u16, u16) {
        let i = self.info();
        (i.universe, i.first_channel)
    }

    fn value(&self, universe: u16, channel: u16) -> u8 {
        self.dmx.read().ok().and_then(|d| d.universe(universe).ok()?.get(channel).ok()).unwrap_or(0)
    }

    fn set(&self, universe: u16, channel: u16, value: u8) -> Option<ServerMsg> {
        self.show.check_active().ok()?;
        let mut d = self.dmx.write().ok()?;
        d.set(universe, channel, value).ok()?;
        Some(ServerMsg::Set { universe, channel, value })
    }

    fn info_msg(&self) -> ServerMsg {
        ServerMsg::Surface(self.info())
    }

    fn resend_all(&mut self) {
        self.last_fader = [None; 8];
        self.last_led = [None; 24];
        self.last_enc = [None; 8];
        self.touched = [None; 8];
    }

    /// Verwerkt een melding van het paneel. Geeft de berichten voor de schermen terug.
    pub fn handle(&mut self, msg: SurfaceMsg, now: Instant) -> Vec<ServerMsg> {
        match msg {
            SurfaceMsg::Connected(name) => {
                if let Ok(mut i) = self.info.lock() {
                    i.name = Some(name);
                    i.foreign = false;
                }
                // Alles opnieuw naar het paneel sturen.
                self.resend_all();
                self.clear_leds = MOMENTARY.to_vec();
                vec![self.info_msg()]
            }
            SurfaceMsg::Disconnected => {
                if let Ok(mut i) = self.info.lock() {
                    i.name = None;
                    i.foreign = false;
                    i.program = None;
                }
                vec![self.info_msg()]
            }
            SurfaceMsg::Event(ev) => self.event(ev, now),
            SurfaceMsg::Foreign => {
                if let Ok(mut i) = self.info.lock() {
                    i.foreign = true;
                }
                vec![self.info_msg()]
            }
            SurfaceMsg::Programmed(err) => {
                if let Ok(mut i) = self.info.lock() {
                    i.program = Some(err.unwrap_or_else(|| "ok".into()));
                    i.foreign = false;
                }
                vec![self.info_msg()]
            }
        }
    }

    fn event(&mut self, ev: ControlEvent, now: Instant) -> Vec<ServerMsg> {
        let info = self.info();
        let element = Element::of(ev);
        if let Some(c) = info.custom.iter().find(|c| c.mode == info.mode && c.element == element) {
            return self.custom_event(ev, c.action, now);
        }
        if let ControlEvent::Button { index, pressed: true } = ev {
            if MOMENTARY.contains(&index) {
                // Lampje weer uit: dan werkt de knop ook als hij als schakelaar staat ingesteld.
                self.clear_leds.push(index);
            }
            match index {
                BTN_BACK => return actions::run(&self.show, Action::Back, None),
                BTN_GO => return actions::run(&self.show, Action::Go, None),
                BTN_PAUSE => {
                    // Het lampje volgt de stand van Pause.
                    self.last_led[BTN_PAUSE as usize] = None;
                    return actions::run(&self.show, Action::Pause, None);
                }
                BTN_MODE => {
                    let mode = match info.mode {
                        PanelMode::Channels => PanelMode::Masters,
                        PanelMode::Masters => PanelMode::Channels,
                    };
                    return self.set_mode(mode);
                }
                _ => {}
            }
        }
        match info.mode {
            PanelMode::Channels => self.channels_event(ev, now, info.universe, info.first_channel),
            PanelMode::Masters => self.masters_event(ev, now, info.sub_page),
        }
    }

    /// Een element met een eigen functie.
    fn custom_event(
        &mut self,
        ev: ControlEvent,
        action: Option<Action>,
        now: Instant,
    ) -> Vec<ServerMsg> {
        let level = match ev {
            ControlEvent::Fader { index, level } if index < 8 => {
                self.touched[index as usize] = Some(now);
                self.last_fader[index as usize] = Some(level);
                Some(level)
            }
            ControlEvent::Encoder { index, level } if index < 8 => {
                self.last_enc[index as usize] = Some(level);
                Some(level)
            }
            ControlEvent::Button { index, pressed } if index < 24 => {
                // Lampje opnieuw zetten naar wat de functie zegt (ook als de
                // knop op het paneel als schakelaar staat).
                self.last_led[index as usize] = None;
                let Some(a) = action else { return Vec::new() };
                return if a.is_level() {
                    actions::run(&self.show, a, Some(if pressed { 255 } else { 0 }))
                } else if pressed {
                    actions::run(&self.show, a, None)
                } else {
                    Vec::new()
                };
            }
            _ => None,
        };
        match action {
            Some(a) if a.is_level() => actions::run(&self.show, a, level),
            _ => Vec::new(),
        }
    }

    fn channels_event(
        &mut self,
        ev: ControlEvent,
        now: Instant,
        universe: u16,
        first: u16,
    ) -> Vec<ServerMsg> {
        match ev {
            ControlEvent::Encoder { index, level } if index < 8 => {
                let Some(attr) = self.info().encoders.get(index as usize).cloned() else {
                    return Vec::new();
                };
                self.last_enc[index as usize] = Some(level);
                let cmd = ShowCmd::Set { attr, value: level as u16 * 257 };
                match self.show.apply(cmd) {
                    Ok(changed) => show_msgs(&self.show, changed),
                    Err(e) => {
                        log::debug!("draaiknop {}: {e}", index + 1);
                        Vec::new()
                    }
                }
            }
            ControlEvent::Fader { index, level } if index < 8 => {
                let i = index as usize;
                self.touched[i] = Some(now);
                self.last_fader[i] = Some(level);
                self.set(universe, first + index as u16, level).into_iter().collect()
            }
            ControlEvent::Button { index, pressed: true } if index < 8 => {
                let ch = first + index as u16;
                let new = if self.value(universe, ch) > 0 { 0 } else { 255 };
                self.set(universe, ch, new).into_iter().collect()
            }
            ControlEvent::Button { index, pressed: true }
                if (BTN_UNIVERSE_DOWN..=BTN_BANK_UP).contains(&index) =>
            {
                let (u, f) = match index {
                    BTN_UNIVERSE_DOWN => (universe.saturating_sub(1).max(1), first),
                    BTN_UNIVERSE_UP => ((universe + 1).min(self.universes), first),
                    BTN_BANK_DOWN => (universe, first.saturating_sub(BANK).max(1)),
                    _ => (universe, (first + BANK).min(LAST_BANK_START)),
                };
                self.move_bank(u, f)
            }
            _ => Vec::new(),
        }
    }

    fn masters_event(&mut self, ev: ControlEvent, now: Instant, page: u32) -> Vec<ServerMsg> {
        match ev {
            ControlEvent::Fader { index, level } if index < 8 => {
                let i = index as usize;
                self.touched[i] = Some(now);
                self.last_fader[i] = Some(level);
                let action =
                    if index == 7 { Action::Grandmaster } else { Action::Sub(sub_id(page, index)) };
                actions::run(&self.show, action, Some(level))
            }
            ControlEvent::Button { index, pressed: true } if index < 7 => {
                let id = sub_id(page, index);
                // Cuelijst-fader: de knop is zijn GO.
                let (on, list) = {
                    let core = self.show.lock();
                    let list = core.show.submasters.get(id).is_some_and(|s| s.cues.is_some());
                    (core.sub_level(id) > 0, list)
                };
                if list {
                    return actions::run(&self.show, Action::SubGo(id), None);
                }
                actions::run(&self.show, Action::Sub(id), Some(if on { 0 } else { 255 }))
            }
            ControlEvent::Button { index: 7, pressed: true } => {
                actions::run(&self.show, Action::Blackout, None)
            }
            ControlEvent::Encoder { index, level } if index < 8 => {
                self.last_enc[index as usize] = Some(level);
                let action = if index == 7 {
                    Action::FxSpeed
                } else {
                    Action::SubSpeed(sub_id(page, index))
                };
                actions::run(&self.show, action, Some(level))
            }
            ControlEvent::Button { index, pressed: true }
                if index == BTN_PAGE_DOWN || index == BTN_PAGE_UP =>
            {
                self.clear_leds.push(index);
                let p = if index == BTN_PAGE_DOWN {
                    page.saturating_sub(1)
                } else {
                    (page + 1).min(LAST_SUB_PAGE)
                };
                self.set_page(p)
            }
            _ => Vec::new(),
        }
    }

    /// Verplaatst de bank (ook vanaf een scherm). Geeft het bericht voor de schermen.
    pub fn move_bank(&mut self, universe: u16, first: u16) -> Vec<ServerMsg> {
        set_bank(&self.info, self.universes, universe, first);
        vec![self.info_msg()]
    }

    fn set_mode(&mut self, mode: PanelMode) -> Vec<ServerMsg> {
        if let Ok(mut i) = self.info.lock() {
            i.mode = mode;
        }
        vec![self.info_msg()]
    }

    fn set_page(&mut self, page: u32) -> Vec<ServerMsg> {
        if let Ok(mut i) = self.info.lock() {
            i.sub_page = page.min(LAST_SUB_PAGE);
        }
        vec![self.info_msg()]
    }

    /// Wat er naar het paneel moet om het gelijk te trekken met de DMX en de show.
    pub fn feedback(&mut self, now: Instant) -> Vec<Feedback> {
        let info = self.info();
        if info.mode != self.last_mode || info.sub_page != self.last_page {
            // Andere stand of pagina: alle faders en lampjes opnieuw zetten.
            self.last_mode = info.mode;
            self.last_page = info.sub_page;
            self.resend_all();
        }
        let mut out = Vec::new();
        for index in self.clear_leds.drain(..) {
            out.push(Feedback::Button { index, lit: false });
            self.last_led[index as usize] = Some(false);
        }
        let mut faders = [0u8; 8];
        let mut leds = [false; 8];
        let mut rings = [0u8; 8];
        let paused = match info.mode {
            PanelMode::Channels => {
                for i in 0..8u8 {
                    let v = self.value(info.universe, info.first_channel + i as u16);
                    faders[i as usize] = v;
                    leds[i as usize] = v > 0;
                }
                let mut core = self.show.lock();
                encoder_rings(&mut core, &info.encoders, &mut rings, now);
                core.playback.paused()
            }
            PanelMode::Masters => {
                let core = self.show.lock();
                for i in 0..7u8 {
                    let v = core.sub_level(sub_id(info.sub_page, i));
                    faders[i as usize] = level8(v);
                    leds[i as usize] = v > 0;
                }
                faders[7] = level8(core.grandmaster);
                leds[7] = core.blackout;
                for i in 0..7u8 {
                    let s = core.sub_speed.get(&sub_id(info.sub_page, i)).copied();
                    rings[i as usize] = actions::level_of(s.unwrap_or(1.0));
                }
                rings[7] = actions::level_of(core.fx_speed);
                core.playback.paused()
            }
        };
        // Eigen functies: motorfader, lichtkrans en lampje volgen die functie.
        let mut extra_leds = Vec::new();
        let mut pause_custom = false;
        if info.custom.iter().any(|c| c.mode == info.mode) {
            let core = self.show.lock();
            let smoke = core.smoke.status(&core.show, now);
            for c in info.custom.iter().filter(|c| c.mode == info.mode) {
                let level = c.action.and_then(|a| action_level(&core, a)).unwrap_or(0);
                let lit = c.action.is_some_and(|a| action_lit(&core, &smoke, a));
                match c.element {
                    Element::Fader(i) if i < 8 => faders[i as usize] = level,
                    Element::Encoder(i) if i < 8 => rings[i as usize] = level,
                    Element::Button(i) if i < 8 => leds[i as usize] = lit,
                    Element::Button(i) if i < 24 => {
                        pause_custom |= i == BTN_PAUSE;
                        extra_leds.push((i, lit));
                    }
                    _ => {}
                }
            }
        }
        for (i, lit) in extra_leds {
            if self.last_led[i as usize] != Some(lit) {
                self.last_led[i as usize] = Some(lit);
                out.push(Feedback::Button { index: i, lit });
            }
        }
        for i in 0..8u8 {
            let k = i as usize;
            let v = faders[k];
            let hands_on = self.touched[k].is_some_and(|t| now.duration_since(t) < HANDS_OFF);
            if !hands_on && self.last_fader[k] != Some(v) {
                self.last_fader[k] = Some(v);
                out.push(Feedback::Fader { index: i, level: v });
            }
            if self.last_enc[k] != Some(rings[k]) {
                self.last_enc[k] = Some(rings[k]);
                out.push(Feedback::Encoder { index: i, level: rings[k] });
            }
            if self.last_led[k] != Some(leds[k]) {
                self.last_led[k] = Some(leds[k]);
                out.push(Feedback::Button { index: i, lit: leds[k] });
            }
        }
        let p = BTN_PAUSE as usize;
        if !pause_custom && self.last_led[p] != Some(paused) {
            self.last_led[p] = Some(paused);
            out.push(Feedback::Button { index: BTN_PAUSE, lit: paused });
        }
        out
    }
}

/// Stand van een functie voor een motorfader of lichtkrans.
pub(crate) fn action_level(core: &crate::show::Core, action: Action) -> Option<u8> {
    Some(match action {
        Action::Grandmaster => level8(core.grandmaster),
        Action::Sub(id) => level8(core.sub_level(id)),
        Action::FxSpeed => actions::level_of(core.fx_speed),
        Action::SubSpeed(id) => actions::level_of(core.sub_speed.get(&id).copied().unwrap_or(1.0)),
        _ => return None,
    })
}

/// Moet het lampje van een knop met deze functie aan?
pub(crate) fn action_lit(
    core: &crate::show::Core,
    smoke: &crate::smoke::SmokeStatus,
    action: Action,
) -> bool {
    match action {
        Action::Blackout => core.blackout,
        Action::Pause => core.playback.paused(),
        Action::Sub(id) | Action::SubToggle(id) => core.sub_level(id) > 0,
        Action::SubGo(id) => core.sub_play.get(&id).is_some_and(|lp| lp.current().is_some()),
        Action::SmokeStop => smoke.stop,
        Action::HazeTimer => smoke.timer.is_some(),
        Action::TcStart => core.clock.running(),
        Action::Cue(n) => {
            core.playback.current().is_some_and(|i| core.show.cues.index_of(n) == Some(i))
        }
        Action::Macro(id) => core.macros.running(id),
        Action::MacroStop => core.macros.busy(),
        Action::Group(id) => core.show.palettes.group(id).is_some_and(|g| {
            let mut a = g.fixtures.clone();
            let mut b = core.programmer.selection.clone();
            a.sort_unstable();
            b.sort_unstable();
            !a.is_empty() && a == b
        }),
        _ => false,
    }
}

/// Geeft een element een eigen functie (`Some`), of zet het terug naar de
/// standaard (`None`). Geeft de nieuwe lijst met eigen functies (om te bewaren).
pub fn assign(
    info: &SharedInfo,
    mode: PanelMode,
    element: Element,
    action: Option<Option<Action>>,
) -> Result<Vec<PanelAssign>, String> {
    if !element.valid() {
        return Err("die knop ligt vast".into());
    }
    let mut i = info.lock().map_err(|_| tr("interne fout", "internal error").to_string())?;
    i.custom.retain(|c| !(c.mode == mode && c.element == element));
    if let Some(action) = action {
        i.custom.push(PanelAssign { mode, element, action });
    }
    Ok(i.custom.clone())
}

/// Zet alle eigen functies terug naar de standaard. Geeft de nieuwe (lege) lijst.
pub fn reset_custom(info: &SharedInfo) -> Vec<PanelAssign> {
    if let Ok(mut i) = info.lock() {
        i.custom.clear();
    }
    Vec::new()
}

/// Lichtkransen van de draaiknoppen in de stand Kanalen: de waarde van elke
/// eigenschap op de encoderbalk bij de eerste geselecteerde armatuur (uit de
/// programmer, anders wat er nu uit de lamp komt).
fn encoder_rings(
    core: &mut crate::show::Core,
    attrs: &[Attribute],
    rings: &mut [u8; 8],
    now: Instant,
) {
    let Some(&first) = core.programmer.selection.first() else { return };
    if attrs.is_empty() {
        return;
    }
    let mut out = None;
    for (i, a) in attrs.iter().take(8).enumerate() {
        let prog = core
            .programmer
            .values
            .get(&first)
            .and_then(|m| m.get(a))
            .and_then(|v| core.show.palettes.resolve(first, a, *v));
        let v = match prog {
            Some(v) => v,
            None => {
                let levels = out.get_or_insert_with(|| core.levels(now));
                levels.get(&first).and_then(|m| m.get(a)).copied().unwrap_or(0)
            }
        };
        rings[i] = level8(v);
    }
}

/// Zet de eigenschappen op de draaiknoppen (stand Kanalen) vanaf een scherm.
pub fn set_encoders(info: &SharedInfo, attrs: Vec<Attribute>) {
    if let Ok(mut i) = info.lock() {
        i.encoders = attrs.into_iter().take(8).collect();
    }
}

/// Zet de stand van het paneel vanaf een scherm.
pub fn set_mode(info: &SharedInfo, mode: PanelMode, sub_page: Option<u32>) {
    if let Ok(mut i) = info.lock() {
        i.mode = mode;
        if let Some(p) = sub_page {
            i.sub_page = p.min(LAST_SUB_PAGE);
        }
    }
}

/// Zet de bank, binnen de grenzen. Geeft `false` als de universe niet bestaat.
pub fn set_bank(info: &SharedInfo, universes: u16, universe: u16, first: u16) -> bool {
    if universe < 1 || universe > universes {
        return false;
    }
    if let Ok(mut i) = info.lock() {
        i.universe = universe;
        i.first_channel = bank_start(first);
    }
    true
}

/// Start de thread die paneel en DMX aan elkaar knoopt.
pub fn spawn(
    mut link: Link,
    events: Receiver<SurfaceMsg>,
    surface: SharedSurface,
    screens: broadcast::Sender<String>,
) {
    thread::Builder::new()
        .name("paneel".into())
        .spawn(move || {
            let mut connected = false;
            let mut failed = false;
            loop {
                let first = match events.recv_timeout(Duration::from_millis(20)) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                for m in first.into_iter().chain(events.try_iter()) {
                    match &m {
                        SurfaceMsg::Connected(_) => {
                            connected = true;
                            failed = false;
                        }
                        SurfaceMsg::Disconnected => connected = false,
                        _ => {}
                    }
                    for out in link.handle(m, Instant::now()) {
                        let _ = screens.send(to_json(&out));
                    }
                }
                if !connected {
                    continue;
                }
                let fb = link.feedback(Instant::now());
                if fb.is_empty() {
                    continue;
                }
                let Ok(mut guard) = surface.lock() else { return };
                let Some(dev) = guard.as_mut() else { continue };
                for f in fb {
                    if let Err(e) = dev.send(f) {
                        if !failed {
                            log::warn!("Kan niet naar {} sturen: {e}", dev.name());
                            failed = true;
                        }
                    }
                }
            }
        })
        .expect("kan de paneel-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::RwLock;
    use sterklicht_core::DmxState;

    fn link() -> Link {
        let dmx = Arc::new(RwLock::new(DmxState::new(2)));
        let show = ShowControl::new(sterklicht_show::Show::default(), None, 2);
        Link::new(dmx, Arc::new(Mutex::new(SurfaceInfo::new())), show, 2)
    }

    /// Een show met één dimmer en submaster 1 (dimmer vol).
    fn link_with_sub() -> Link {
        let l = link();
        for c in [
            r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#,
            r#"{"op":"command","text":"1 @ vol"}"#,
            r#"{"op":"store_sub","id":1,"name":"Front","merge":false}"#,
            r#"{"op":"clear"}"#,
        ] {
            let cmd: crate::show::ShowCmd = serde_json::from_str(c).unwrap();
            l.show.apply(cmd).unwrap();
        }
        l
    }

    fn connect(l: &mut Link, now: Instant) {
        l.handle(SurfaceMsg::Connected("BCF2000".into()), now);
        l.feedback(now);
    }

    fn fader(index: u8, level: u8) -> SurfaceMsg {
        SurfaceMsg::Event(ControlEvent::Fader { index, level })
    }

    fn button(index: u8) -> SurfaceMsg {
        SurfaceMsg::Event(ControlEvent::Button { index, pressed: true })
    }

    #[test]
    fn midi_indeling_omzetten() {
        let f = PanelMidi::default();
        assert_eq!((f.channel, f.faders, f.top_row), (1, 81, 65));
        assert_eq!(f.to_map(), Ok(sterklicht_control::Bcf2000Map::default()));
        let bonne =
            PanelMidi { channel: 10, faders: 1, encoders: 41, top_row: 21, bottom_row: 11, ..f };
        assert_eq!(bonne.to_map().map(|m| m.channel), Ok(9));
        assert!(PanelMidi { channel: 0, ..f }.to_map().is_err());
        assert!(
            PanelMidi { faders: 66, ..f }.to_map().is_err(),
            "overlapt met de bovenste knoppen"
        );
        let json = serde_json::to_string(&bonne).unwrap();
        assert_eq!(serde_json::from_str::<PanelMidi>(&json).unwrap(), bonne);
        assert_eq!(serde_json::from_str::<PanelMidi>("{}").unwrap(), f);
    }

    #[test]
    fn andere_preset_en_instellen_komen_op_het_scherm() {
        let mut l = link();
        let now = Instant::now();
        l.handle(SurfaceMsg::Connected("BCF2000".into()), now);
        l.handle(SurfaceMsg::Foreign, now);
        assert!(l.info().foreign);
        l.handle(SurfaceMsg::Programmed(None), now);
        let i = l.info();
        assert!(!i.foreign);
        assert_eq!(i.program.as_deref(), Some("ok"));
        l.handle(SurfaceMsg::Connected("BCF2000".into()), now);
        assert_eq!(l.info().program.as_deref(), Some("ok"), "blijft staan na opnieuw sturen");
        l.handle(SurfaceMsg::Disconnected, now);
        assert_eq!(l.info().program, None);
    }

    #[test]
    fn banken_beginnen_op_veelvouden_van_8_plus_1() {
        assert_eq!(bank_start(1), 1);
        assert_eq!(bank_start(8), 1);
        assert_eq!(bank_start(9), 9);
        assert_eq!(bank_start(512), 505);
        assert_eq!(bank_start(0), 1);
    }

    #[test]
    fn fader_zet_kanaal_in_de_bank() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        let out = l.handle(fader(2, 200), now);
        assert!(matches!(out[..], [ServerMsg::Set { universe: 1, channel: 3, value: 200 }]));
        assert_eq!(l.value(1, 3), 200);
    }

    #[test]
    fn motorfader_volgt_het_scherm_maar_niet_je_hand() {
        let mut l = link();
        let t0 = Instant::now();
        connect(&mut l, t0);
        // Op een scherm gezet: de motorfader moet mee.
        l.dmx.write().unwrap().set(1, 1, 128).unwrap();
        let fb = l.feedback(t0);
        assert!(fb.contains(&Feedback::Fader { index: 0, level: 128 }));
        assert!(fb.contains(&Feedback::Button { index: 0, lit: true }));
        // Zelf aan de fader: geen terugkoppeling van dezelfde waarde.
        l.handle(fader(1, 90), t0);
        assert!(l.feedback(t0).iter().all(|f| !matches!(f, Feedback::Fader { index: 1, .. })));
        // Tijdens het vasthouden verandert het scherm de waarde: pas na de pauze terug.
        l.dmx.write().unwrap().set(1, 2, 10).unwrap();
        assert!(l
            .feedback(t0 + Duration::from_millis(100))
            .iter()
            .all(|f| !matches!(f, Feedback::Fader { index: 1, .. })));
        let later = l.feedback(t0 + Duration::from_millis(400));
        assert!(later.contains(&Feedback::Fader { index: 1, level: 10 }));
    }

    #[test]
    fn knop_zet_kanaal_vol_en_weer_uit() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.handle(button(4), now);
        assert_eq!(l.value(1, 5), 255);
        l.handle(button(4), now);
        assert_eq!(l.value(1, 5), 0);
        // Loslaten doet niets.
        l.handle(SurfaceMsg::Event(ControlEvent::Button { index: 4, pressed: false }), now);
        assert_eq!(l.value(1, 5), 0);
    }

    #[test]
    fn bank_en_universe_verschuiven_binnen_de_grenzen() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.handle(button(BTN_BANK_DOWN), now);
        assert_eq!(l.bank(), (1, 1));
        l.handle(button(BTN_BANK_UP), now);
        assert_eq!(l.bank(), (1, 9));
        l.handle(fader(0, 50), now);
        assert_eq!(l.value(1, 9), 50);
        l.handle(button(BTN_UNIVERSE_UP), now);
        l.handle(button(BTN_UNIVERSE_UP), now);
        assert_eq!(l.bank(), (2, 9));
        for _ in 0..70 {
            l.handle(button(BTN_BANK_UP), now);
        }
        assert_eq!(l.bank(), (2, 505));
        l.handle(button(BTN_UNIVERSE_DOWN), now);
        assert_eq!(l.bank(), (1, 505));
        // De lampjes van de bankknoppen gaan weer uit.
        assert!(l
            .feedback(now)
            .contains(&Feedback::Button { index: BTN_UNIVERSE_DOWN, lit: false }));
    }

    #[test]
    fn nieuwe_bank_zet_de_motorfaders_goed() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.dmx.write().unwrap().set(1, 10, 77).unwrap();
        l.handle(button(BTN_BANK_UP), now);
        let fb = l.feedback(now);
        assert!(fb.contains(&Feedback::Fader { index: 1, level: 77 }));
    }

    #[test]
    fn stand_masters_bedient_submasters_en_grandmaster() {
        let mut l = link_with_sub();
        let now = Instant::now();
        connect(&mut l, now);
        l.handle(button(BTN_MODE), now);
        assert_eq!(l.info().mode, PanelMode::Masters);
        // Alle faders worden opnieuw gezet; grandmaster staat vol.
        let fb = l.feedback(now);
        assert!(fb.contains(&Feedback::Fader { index: 7, level: 255 }));
        assert!(fb.contains(&Feedback::Fader { index: 0, level: 0 }));
        assert!(fb.contains(&Feedback::Button { index: BTN_MODE, lit: false }));
        l.handle(fader(0, 255), now);
        assert_eq!(l.show.lock().sub_levels.get(&1), Some(&65535));
        l.handle(fader(7, 0), now);
        assert_eq!(l.show.lock().grandmaster, 0);
        // Knop 1 zet de submaster uit en weer vol, knop 8 = blackout.
        l.handle(button(0), now);
        assert_eq!(l.show.lock().sub_levels.get(&1), Some(&0));
        l.handle(button(0), now);
        assert_eq!(l.show.lock().sub_levels.get(&1), Some(&65535));
        l.handle(button(7), now);
        assert!(l.show.lock().blackout);
        assert!(l.feedback(now).contains(&Feedback::Button { index: 7, lit: true }));
        // Kanalen zijn in deze stand niet aangeraakt.
        assert_eq!(l.value(1, 1), 0);
        // Pagina verder: fader 1 = submaster 8.
        l.handle(button(BTN_PAGE_UP), now);
        assert_eq!(l.info().sub_page, 1);
        assert_eq!(sub_id(1, 0), 8);
        l.handle(button(BTN_PAGE_DOWN), now);
        l.handle(button(BTN_PAGE_DOWN), now);
        assert_eq!(l.info().sub_page, 0);
        // Draaiknop 1 = snelheid effecten submaster 1, draaiknop 8 = alle effecten.
        l.resend_all();
        let fb = l.feedback(now);
        assert!(fb.contains(&Feedback::Encoder { index: 0, level: 128 }), "midden = normaal");
        l.handle(SurfaceMsg::Event(ControlEvent::Encoder { index: 0, level: 255 }), now);
        assert_eq!(l.show.lock().sub_speed.get(&1), Some(&4.0));
        l.handle(SurfaceMsg::Event(ControlEvent::Encoder { index: 7, level: 0 }), now);
        assert_eq!(l.show.lock().fx_speed, 0.25);
        l.show.apply(crate::show::ShowCmd::FxSpeed { speed: 1.0 }).unwrap();
        assert!(l.feedback(now).contains(&Feedback::Encoder { index: 7, level: 128 }));
        // Terug naar kanalen.
        l.handle(button(BTN_MODE), now);
        assert_eq!(l.info().mode, PanelMode::Channels);
    }

    #[test]
    fn go_en_pause_werken_in_elke_stand() {
        let mut l = link_with_sub();
        let now = Instant::now();
        connect(&mut l, now);
        for c in [
            r#"{"op":"command","text":"1 @ 50"}"#,
            r#"{"op":"record","number":null,"mode":"track"}"#,
            r#"{"op":"clear"}"#,
        ] {
            let cmd: crate::show::ShowCmd = serde_json::from_str(c).unwrap();
            l.show.apply(cmd).unwrap();
        }
        // Opnemen springt naar cue 1; Back fadet terug naar de beginstand.
        l.handle(button(BTN_BACK), now);
        assert!(l.show.playback().current.is_none());
        assert!(l.feedback(now).contains(&Feedback::Button { index: BTN_BACK, lit: false }));
        l.handle(button(BTN_PAUSE), now);
        assert!(l.show.playback().paused);
        assert!(l.feedback(now).contains(&Feedback::Button { index: BTN_PAUSE, lit: true }));
        // GO gaat eerst verder met de gepauzeerde fade, daarna naar cue 1.
        l.handle(button(BTN_GO), now);
        assert!(!l.show.playback().paused);
        l.handle(button(BTN_GO), now);
        assert!(l.show.playback().current.is_some());
    }

    #[test]
    fn eigen_functies_gaan_voor_de_standaard() {
        let mut l = link_with_sub();
        let now = Instant::now();
        connect(&mut l, now);
        // Bovenste knop 1 in stand Kanalen = blackout i.p.v. kanaal 1 vol.
        let custom =
            assign(&l.info, PanelMode::Channels, Element::Button(0), Some(Some(Action::Blackout)))
                .unwrap();
        assert_eq!(custom.len(), 1);
        l.handle(button(0), now);
        assert!(l.show.lock().blackout);
        assert_eq!(l.value(1, 1), 0, "kanaal 1 niet aangeraakt");
        assert!(l.feedback(now).contains(&Feedback::Button { index: 0, lit: true }));
        // Fader 1 = submaster 1; de motorfader volgt de submaster.
        assert!(assign(
            &l.info,
            PanelMode::Channels,
            Element::Fader(0),
            Some(Some(Action::Sub(1)))
        )
        .is_ok());
        l.handle(fader(0, 255), now);
        assert_eq!(l.show.lock().sub_levels.get(&1), Some(&65535));
        assert_eq!(l.value(1, 1), 0);
        l.show.apply(ShowCmd::SubLevel { id: 1, level: 0 }).unwrap();
        let fb = l.feedback(now + Duration::from_secs(1));
        assert!(fb.contains(&Feedback::Fader { index: 0, level: 0 }));
        // GO-knop doet niets meer.
        assign(&l.info, PanelMode::Channels, Element::Button(BTN_GO), Some(None)).unwrap();
        assert!(l.handle(button(BTN_GO), now).is_empty());
        // In de stand Masters geldt nog de standaard.
        l.handle(button(BTN_MODE), now);
        l.handle(button(0), now);
        assert_eq!(l.show.lock().sub_levels.get(&1), Some(&65535));
        // Standwissel ligt vast; terugzetten werkt.
        assert!(assign(&l.info, PanelMode::Masters, Element::Button(BTN_MODE), Some(None)).is_err());
        assign(&l.info, PanelMode::Channels, Element::Button(0), None).unwrap();
        assert_eq!(l.info().custom.len(), 2);
        assert!(reset_custom(&l.info).is_empty());
        assert!(l.info().custom.is_empty());
    }

    #[test]
    fn ongeldige_universe_wordt_geweigerd() {
        let info = Arc::new(Mutex::new(SurfaceInfo::new()));
        assert!(!set_bank(&info, 2, 3, 1));
        assert!(!set_bank(&info, 2, 0, 1));
        assert!(set_bank(&info, 2, 2, 20));
        assert_eq!(info.lock().unwrap().first_channel, 17);
    }

    #[test]
    fn draaiknoppen_volgen_de_encoderbalk() {
        let mut l = link();
        let now = Instant::now();
        for c in [
            r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#,
            r#"{"op":"select","fixtures":[1]}"#,
        ] {
            let cmd: crate::show::ShowCmd = serde_json::from_str(c).unwrap();
            l.show.apply(cmd).unwrap();
        }
        connect(&mut l, now);
        // Zonder eigenschappen op de knoppen gebeurt er niets.
        assert!(l
            .handle(SurfaceMsg::Event(ControlEvent::Encoder { index: 0, level: 200 }), now)
            .is_empty());
        set_encoders(&l.info, vec![Attribute::Dimmer]);
        l.handle(SurfaceMsg::Event(ControlEvent::Encoder { index: 0, level: 255 }), now);
        let v = l
            .show
            .lock()
            .programmer
            .values
            .get(&1)
            .and_then(|m| m.get(&Attribute::Dimmer))
            .copied();
        assert_eq!(v, Some(sterklicht_show::values::Value::Raw(65535)));
        // De lichtkrans volgt een wijziging van het scherm.
        let cmd: crate::show::ShowCmd =
            serde_json::from_str(r#"{"op":"command","text":"1 @ 50"}"#).unwrap();
        l.show.apply(cmd).unwrap();
        let fb = l.feedback(now);
        assert!(
            fb.iter().any(|f| matches!(f, Feedback::Encoder { index: 0, level: 127 | 128 })),
            "{fb:?}"
        );
        // Draaiknop 2 heeft geen eigenschap: niets.
        assert!(l
            .handle(SurfaceMsg::Event(ControlEvent::Encoder { index: 1, level: 9 }), now)
            .is_empty());
    }
}
