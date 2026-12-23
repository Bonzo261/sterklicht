//! Koppeling tussen de Elation MIDIcon en Sterklicht.
//!
//! De MIDIcon heeft geen motorfaders en geen eigen indeling om in te stellen:
//! wat elke knop stuurt staat vast (zie [`sterklicht_control::midicon`]).
//! Sterklicht geeft elk element een functie ([`Action`]), net als bij de
//! BCF2000 en de Stream Deck.
//!
//! **Standaardindeling** (`p` = playbackpagina 0–15 op het linker display,
//! `g` = geheugenpagina 0–15 op het rechter display):
//! - fader 1–8: submaster `p×8 + 1…8`; master: grandmaster;
//! - knop a: die submaster aan/uit (cuelijst-fader: GO); knop c: die
//!   submaster vol zolang ingedrukt (flash); knop b: niets;
//! - lampje boven playback 1–8: brandt als de submaster aan staat;
//! - knoppen 1–16 rechts: groep `g×16 + 1…16`; knoppen 17–32: preset `g×16 + 1…16`;
//! - S1 GO, S2 Back, S3 Pause, S4 programmer wissen;
//! - pads 1–5: rookstoot, rook (vasthouden), haze-timer, rook noodstop, effecten stoppen;
//! - wiel 1: snelheid van alle effecten;
//! - blackout: blackout (lampje = blackout).
//!
//! **Pagina's**: de paginaknoppen links (PAGE UP/DOWN) en rechts (EXIT/CLEAR)
//! bladeren door 16 pagina's. Doet het paneel dat zelf, dan volgt Sterklicht;
//! doet het dat niet, dan zet Sterklicht de pagina en het display.
//!
//! **Eigen indeling**: in Beheer > Bediening kun je elk element een andere
//! functie geven. Die geldt op elke pagina.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_control::midicon::PAGES;
use sterklicht_control::{McElement, McEvent, McFeedback, McMsg, SharedMidicon};
use tokio::sync::broadcast;

use crate::actions::{self, Action};
use crate::show::ShowControl;
use crate::surface::{action_level, action_lit};
use crate::web::{to_json, ServerMsg};

/// Hoeveel een tik van een wiel een stand verschuift (0–255).
const WHEEL_STEP: i16 = 4;
/// Zo lang wachten we na een paginaknop of het paneel zelf de pagina meldt.
const PAGE_WAIT: Duration = Duration::from_millis(150);

/// Een eigen functie op een element. `action: None` = doet niets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McAssign {
    pub element: McElement,
    pub action: Option<Action>,
}

/// Wat er van de MIDIcon bewaard wordt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiconSettings {
    /// Deel van de naam van de MIDI-poort; leeg = zoek naar "MIDIcon".
    pub port: String,
    /// Eigen functies; de rest is de standaardindeling.
    pub custom: Vec<McAssign>,
}

/// De functie van een element volgens de standaardindeling.
pub fn default_action(el: McElement, page: u8, memory_page: u8) -> Option<Action> {
    let sub = |i: u8| page as u32 * 8 + i as u32 + 1;
    let mem = |i: u8| memory_page as u32 * 16 + i as u32 + 1;
    Some(match el {
        McElement::Fader(i) => Action::Sub(sub(i)),
        McElement::Master => Action::Grandmaster,
        McElement::A(i) => Action::SubToggle(sub(i)),
        McElement::B(_) => return None,
        McElement::C(i) => Action::Sub(sub(i)),
        McElement::Memory(i) if i < 16 => Action::Group(mem(i)),
        McElement::Memory(i) => Action::Preset(mem(i - 16)),
        McElement::Pad(0) => Action::SmokeBurst,
        McElement::Pad(1) => Action::SmokeHold,
        McElement::Pad(2) => Action::HazeTimer,
        McElement::Pad(3) => Action::SmokeStop,
        McElement::Pad(4) => Action::FxStop,
        McElement::Pad(_) => return None,
        McElement::Shortcut(0) => Action::Go,
        McElement::Shortcut(1) => Action::Back,
        McElement::Shortcut(2) => Action::Pause,
        McElement::Shortcut(3) => Action::Clear,
        McElement::Shortcut(_) => return None,
        McElement::Wheel(0) => Action::FxSpeed,
        McElement::Wheel(_) | McElement::WheelPush(_) => return None,
        McElement::Blackout => Action::Blackout,
    })
}

/// Past deze functie op dit element? Faders hebben een stand nodig; een
/// wiel verschuift een stand; een knop kan geen grandmaster of snelheid zijn.
pub fn fits(el: McElement, action: Action) -> bool {
    match el {
        McElement::Wheel(_) => matches!(
            action,
            Action::Grandmaster | Action::Sub(_) | Action::FxSpeed | Action::SubSpeed(_)
        ),
        McElement::Fader(_) | McElement::Master => action.is_level(),
        _ => !matches!(action, Action::Grandmaster | Action::FxSpeed | Action::SubSpeed(_)),
    }
}

/// Alle elementen, in de volgorde van de tekening.
pub fn all_elements() -> Vec<McElement> {
    let mut v = Vec::new();
    v.extend((0..6).map(McElement::Shortcut));
    for i in 0..8 {
        v.extend([McElement::A(i), McElement::B(i), McElement::C(i), McElement::Fader(i)]);
    }
    v.extend([McElement::Master, McElement::Blackout]);
    v.extend((0..32).map(McElement::Memory));
    for i in 0..3 {
        v.extend([McElement::Wheel(i), McElement::WheelPush(i)]);
    }
    v.extend((0..12).map(McElement::Pad));
    v
}

/// Wat een element nu doet, voor op de tekening.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McFunction {
    pub element: McElement,
    pub action: Option<Action>,
    /// Eigen keuze (anders de standaard).
    pub custom: bool,
    /// De standaardfunctie op deze pagina.
    pub default: Option<Action>,
}

/// Wat de schermen over de MIDIcon weten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MidiconInfo {
    /// Naam van de verbonden poort, of `None`.
    pub name: Option<String>,
    /// Gekozen poort (deel van de naam); leeg = automatisch.
    pub port: String,
    /// Playbackpagina, vanaf 0.
    pub page: u8,
    /// Geheugenpagina, vanaf 0.
    pub memory_page: u8,
    pub custom: Vec<McAssign>,
    /// Wat elk element nu doet.
    pub functions: Vec<McFunction>,
    /// Laatst ingedrukte of bewogen element (om het op de tekening te kiezen).
    pub pressed: Option<McElement>,
}

/// De toestand van de MIDIcon in Sterklicht.
#[derive(Debug, Clone)]
pub struct McState {
    pub name: Option<String>,
    pub port: String,
    pub page: u8,
    pub memory_page: u8,
    pub custom: Vec<McAssign>,
    pub pressed: Option<McElement>,
}

impl McState {
    pub fn new(saved: &MidiconSettings) -> Self {
        Self {
            name: None,
            port: saved.port.clone(),
            page: 0,
            memory_page: 0,
            custom: saved.custom.clone(),
            pressed: None,
        }
    }

    /// Wat element `el` nu doet.
    pub fn action(&self, el: McElement) -> Option<Action> {
        match self.custom.iter().find(|c| c.element == el) {
            Some(c) => c.action,
            None => default_action(el, self.page, self.memory_page),
        }
    }

    pub fn info(&self) -> MidiconInfo {
        MidiconInfo {
            name: self.name.clone(),
            port: self.port.clone(),
            page: self.page,
            memory_page: self.memory_page,
            custom: self.custom.clone(),
            functions: all_elements()
                .into_iter()
                .map(|element| {
                    let custom = self.custom.iter().any(|c| c.element == element);
                    McFunction {
                        element,
                        action: self.action(element),
                        custom,
                        default: default_action(element, self.page, self.memory_page),
                    }
                })
                .collect(),
            pressed: self.pressed,
        }
    }

    /// Geeft een element een eigen functie (`Some`) of zet het terug naar de standaard (`None`).
    pub fn assign(&mut self, el: McElement, action: Option<Option<Action>>) -> Result<(), String> {
        if !el.valid() {
            return Err(tr("dat element bestaat niet", "that element does not exist").into());
        }
        if let Some(Some(a)) = action {
            if !fits(el, a) {
                return Err(
                    tr!("{} past niet op dit element" => "{} does not fit this element", a.label()),
                );
            }
        }
        self.custom.retain(|c| c.element != el);
        if let Some(action) = action {
            self.custom.push(McAssign { element: el, action });
        }
        Ok(())
    }

    pub fn settings(&self) -> MidiconSettings {
        MidiconSettings { port: self.port.clone(), custom: self.custom.clone() }
    }
}

pub type SharedMc = Arc<Mutex<McState>>;

pub fn info_msg(mc: &SharedMc) -> ServerMsg {
    ServerMsg::Midicon(mc.lock().map(|m| m.info()).unwrap_or_else(|p| p.into_inner().info()))
}

/// Een paginaknop waarvan we nog niet weten of het paneel zelf bladert.
#[derive(Debug, Clone, Copy)]
struct PendingPage {
    up: bool,
    at: Instant,
}

/// De logica van de koppeling, los van MIDI en threads (zodat hij te testen is).
pub struct McLink {
    show: ShowControl,
    mc: SharedMc,
    /// Knoppen die nu ingedrukt zijn, met de functie van het moment van indrukken.
    held: BTreeMap<McElement, Action>,
    /// Wanneer het paneel voor het laatst zelf een pagina meldde (playback, geheugen).
    told: [Option<Instant>; 2],
    pending: [Option<PendingPage>; 2],
    last_pb_led: [Option<bool>; 8],
    last_pad_led: [Option<bool>; 12],
    last_bo_led: Option<bool>,
    /// Pagina's die op de displays staan.
    shown: [Option<u8>; 2],
}

impl McLink {
    pub fn new(show: ShowControl, mc: SharedMc) -> Self {
        Self {
            show,
            mc,
            held: BTreeMap::new(),
            told: [None; 2],
            pending: [None; 2],
            last_pb_led: [None; 8],
            last_pad_led: [None; 12],
            last_bo_led: None,
            shown: [None; 2],
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, McState> {
        self.mc.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn info_msg(&self) -> ServerMsg {
        ServerMsg::Midicon(self.state().info())
    }

    /// Verwerkt een melding van de MIDIcon-thread. Geeft de berichten voor de schermen.
    pub fn handle(&mut self, msg: McMsg, now: Instant) -> Vec<ServerMsg> {
        match msg {
            McMsg::Connected(name) => {
                self.state().name = Some(name);
                self.last_pb_led = [None; 8];
                self.last_pad_led = [None; 12];
                self.last_bo_led = None;
                self.shown = [None; 2];
                self.held.clear();
                vec![self.info_msg()]
            }
            McMsg::Disconnected => {
                self.state().name = None;
                vec![self.info_msg()]
            }
            McMsg::Event(ev) => self.event(ev, now),
        }
    }

    /// Zet de pagina (playback of geheugen). Geeft `true` als hij veranderde.
    fn set_page(&mut self, memory: bool, page: u8) -> bool {
        let page = page.min(PAGES - 1);
        let mut s = self.state();
        let slot = if memory { &mut s.memory_page } else { &mut s.page };
        let changed = *slot != page;
        *slot = page;
        changed
    }

    fn event(&mut self, ev: McEvent, now: Instant) -> Vec<ServerMsg> {
        let mut out = Vec::new();
        let mut info = false;
        match ev {
            McEvent::PlaybackPage(p) | McEvent::MemoryPage(p) => {
                let memory = matches!(ev, McEvent::MemoryPage(_));
                let k = memory as usize;
                self.told[k] = Some(now);
                self.pending[k] = None;
                // Het paneel staat hier al: niet opnieuw sturen.
                self.shown[k] = Some(p.min(PAGES - 1));
                info = self.set_page(memory, p);
            }
            McEvent::PageButton { memory, up } => {
                let k = memory as usize;
                let just_told = self.told[k].is_some_and(|t| now.duration_since(t) < PAGE_WAIT);
                if !just_told {
                    self.pending[k] = Some(PendingPage { up, at: now });
                }
            }
            McEvent::Fader { index, page, level } => {
                info |= self.set_page(false, page);
                let el = McElement::Fader(index);
                info |= self.touch(el);
                if let Some(a) = self.state().action(el) {
                    out.extend(actions::run(&self.show, a, Some(level)));
                }
            }
            McEvent::Master { level } => {
                info |= self.touch(McElement::Master);
                if let Some(a) = self.state().action(McElement::Master) {
                    out.extend(actions::run(&self.show, a, Some(level)));
                }
            }
            McEvent::Wheel { index, step } => {
                let el = McElement::Wheel(index);
                info |= self.touch(el);
                if let Some(a) = self.state().action(el) {
                    let cur = action_level(&self.show.lock(), a).unwrap_or(128) as i16;
                    let new = (cur + step as i16 * WHEEL_STEP).clamp(0, 255) as u8;
                    out.extend(actions::run(&self.show, a, Some(new)));
                }
            }
            McEvent::Button { element, page, pressed } => {
                match element {
                    McElement::A(_) | McElement::B(_) | McElement::C(_) => {
                        info |= self.set_page(false, page);
                    }
                    McElement::Memory(_) => info |= self.set_page(true, page),
                    _ => {}
                }
                if pressed {
                    info |= self.touch(element);
                    let action = self.state().action(element);
                    if let Some(a) = action {
                        if a.is_level() {
                            self.held.insert(element, a);
                            out.extend(actions::run(&self.show, a, Some(255)));
                        } else {
                            out.extend(actions::run(&self.show, a, None));
                        }
                    }
                } else if let Some(a) = self.held.remove(&element) {
                    // Loslaten: dezelfde functie als bij het indrukken, ook als
                    // de pagina intussen veranderde.
                    out.extend(actions::run(&self.show, a, Some(0)));
                }
            }
        }
        if info {
            out.push(self.info_msg());
        }
        out
    }

    /// Onthoudt het laatst gebruikte element. Geeft `true` als dat veranderde.
    fn touch(&mut self, el: McElement) -> bool {
        let mut s = self.state();
        let changed = s.pressed != Some(el);
        s.pressed = Some(el);
        changed
    }

    /// Paginaknoppen waarop het paneel zelf niet reageerde: nu zelf bladeren.
    /// Geeft het bericht voor de schermen als er iets veranderde.
    pub fn tick(&mut self, now: Instant) -> Vec<ServerMsg> {
        let mut changed = false;
        for k in 0..2 {
            let Some(p) = self.pending[k] else { continue };
            if now.duration_since(p.at) < PAGE_WAIT {
                continue;
            }
            self.pending[k] = None;
            let memory = k == 1;
            let cur = {
                let s = self.state();
                if memory {
                    s.memory_page
                } else {
                    s.page
                }
            };
            let new = if p.up { (cur + 1).min(PAGES - 1) } else { cur.saturating_sub(1) };
            changed |= self.set_page(memory, new);
        }
        if changed {
            vec![self.info_msg()]
        } else {
            Vec::new()
        }
    }

    /// Wat er naar het paneel moet: lampjes en displays.
    pub fn feedback(&mut self, now: Instant) -> Vec<McFeedback> {
        let s = self.state().clone();
        let mut out = Vec::new();
        for (k, page) in [(0usize, s.page), (1, s.memory_page)] {
            if self.shown[k] != Some(page) {
                self.shown[k] = Some(page);
                out.push(if k == 0 {
                    McFeedback::PlaybackPage(page)
                } else {
                    McFeedback::MemoryPage(page)
                });
            }
        }
        let core = self.show.lock();
        let smoke = core.smoke.status(&core.show, now);
        let lit = |el: McElement| s.action(el).is_some_and(|a| action_lit(&core, &smoke, a));
        for i in 0..8u8 {
            let on = lit(McElement::Fader(i)) || lit(McElement::A(i)) || lit(McElement::C(i));
            if self.last_pb_led[i as usize] != Some(on) {
                self.last_pb_led[i as usize] = Some(on);
                out.push(McFeedback::PlaybackLed { index: i, lit: on });
            }
        }
        for i in 0..12u8 {
            let on = lit(McElement::Pad(i));
            if self.last_pad_led[i as usize] != Some(on) {
                self.last_pad_led[i as usize] = Some(on);
                out.push(McFeedback::PadLed { index: i, lit: on });
            }
        }
        let bo = lit(McElement::Blackout);
        if self.last_bo_led != Some(bo) {
            self.last_bo_led = Some(bo);
            out.push(McFeedback::BlackoutLed(bo));
        }
        out
    }
}

/// Start de thread die de MIDIcon en de show aan elkaar knoopt.
pub fn spawn(
    mut link: McLink,
    events: Receiver<McMsg>,
    device: SharedMidicon,
    screens: broadcast::Sender<String>,
) {
    thread::Builder::new()
        .name("midicon-koppeling".into())
        .spawn(move || {
            let mut connected = false;
            let mut failed = false;
            loop {
                let first = match events.recv_timeout(Duration::from_millis(20)) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let now = Instant::now();
                for m in first.into_iter().chain(events.try_iter()) {
                    match &m {
                        McMsg::Connected(_) => {
                            connected = true;
                            failed = false;
                        }
                        McMsg::Disconnected => connected = false,
                        McMsg::Event(_) => {}
                    }
                    for out in link.handle(m, now) {
                        let _ = screens.send(to_json(&out));
                    }
                }
                for out in link.tick(now) {
                    let _ = screens.send(to_json(&out));
                }
                if !connected {
                    continue;
                }
                let fb = link.feedback(now);
                if fb.is_empty() {
                    continue;
                }
                let Ok(mut guard) = device.lock() else { return };
                let Some(dev) = guard.as_mut() else { continue };
                for f in fb {
                    if let Err(e) = dev.send(f) {
                        if !failed {
                            log::warn!("Kan niet naar de MIDIcon sturen: {e}");
                            failed = true;
                        }
                    }
                }
            }
        })
        .expect("kan de MIDIcon-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;
    use sterklicht_show::Show;

    /// Een show met één dimmer en submasters 1, 2 en 9 (dimmer vol).
    fn show_with_subs() -> ShowControl {
        let show = ShowControl::new(Show::default(), None, 1);
        let mut cmds = vec![
            r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#.to_string(),
        ];
        for id in [1, 2, 9] {
            cmds.push(r#"{"op":"command","text":"1 @ vol"}"#.to_string());
            cmds.push(format!(r#"{{"op":"store_sub","id":{id},"name":"","merge":false}}"#));
        }
        cmds.push(r#"{"op":"clear"}"#.to_string());
        for c in cmds {
            let cmd: crate::show::ShowCmd = serde_json::from_str(&c).unwrap();
            show.apply(cmd).unwrap();
        }
        show
    }

    fn link() -> McLink {
        let mc = Arc::new(Mutex::new(McState::new(&MidiconSettings::default())));
        McLink::new(ShowControl::new(Show::default(), None, 1), mc)
    }

    fn btn(element: McElement, pressed: bool) -> McMsg {
        McMsg::Event(McEvent::Button { element, page: 0, pressed })
    }

    #[test]
    fn standaardindeling() {
        assert_eq!(default_action(McElement::Fader(0), 0, 0), Some(Action::Sub(1)));
        assert_eq!(default_action(McElement::Fader(7), 2, 0), Some(Action::Sub(24)));
        assert_eq!(default_action(McElement::A(1), 1, 0), Some(Action::SubToggle(10)));
        assert_eq!(default_action(McElement::C(1), 1, 0), Some(Action::Sub(10)));
        assert_eq!(default_action(McElement::B(1), 1, 0), None);
        assert_eq!(default_action(McElement::Memory(0), 0, 1), Some(Action::Group(17)));
        assert_eq!(default_action(McElement::Memory(31), 0, 0), Some(Action::Preset(16)));
        assert_eq!(default_action(McElement::Master, 5, 5), Some(Action::Grandmaster));
        assert_eq!(default_action(McElement::Blackout, 0, 0), Some(Action::Blackout));
        assert_eq!(default_action(McElement::Shortcut(0), 0, 0), Some(Action::Go));
        // Elke standaardfunctie past op zijn element.
        for el in all_elements() {
            if let Some(a) = default_action(el, 3, 3) {
                assert!(fits(el, a), "{el:?} {a:?}");
            }
        }
        assert_eq!(all_elements().len(), 6 + 32 + 2 + 32 + 6 + 12);
    }

    #[test]
    fn master_en_blackout() {
        let mut l = link();
        let now = Instant::now();
        l.handle(McMsg::Event(McEvent::Master { level: 0 }), now);
        assert_eq!(l.show.lock().grandmaster, 0);
        l.handle(btn(McElement::Blackout, true), now);
        l.handle(btn(McElement::Blackout, false), now);
        assert!(l.show.lock().blackout);
        let fb = l.feedback(now);
        assert!(fb.contains(&McFeedback::BlackoutLed(true)));
        assert!(fb.contains(&McFeedback::PlaybackPage(0)));
        assert!(l.feedback(now).is_empty(), "niets veranderd, niets sturen");
        l.handle(btn(McElement::Blackout, true), now);
        assert!(!l.show.lock().blackout);
        assert_eq!(l.feedback(now), vec![McFeedback::BlackoutLed(false)]);
    }

    #[test]
    fn faders_volgen_de_pagina_van_het_paneel() {
        let show = show_with_subs();
        let mc = Arc::new(Mutex::new(McState::new(&MidiconSettings::default())));
        let mut l = McLink::new(show.clone(), mc.clone());
        let now = Instant::now();
        l.handle(McMsg::Event(McEvent::Fader { index: 0, page: 1, level: 255 }), now);
        assert_eq!(mc.lock().unwrap().page, 1);
        assert_eq!(show.lock().sub_level(9), 65535, "pagina 2, fader 1 = submaster 9");
        assert_eq!(show.lock().sub_level(1), 0);
        // Lampje boven playback 1 brandt; het display staat al goed (niet sturen).
        l.shown = [Some(1), Some(0)];
        let fb = l.feedback(now);
        assert!(fb.contains(&McFeedback::PlaybackLed { index: 0, lit: true }));
        assert!(!fb.iter().any(|f| matches!(f, McFeedback::PlaybackPage(_))));
    }

    #[test]
    fn flash_en_aan_uit() {
        let show = show_with_subs();
        let mc = Arc::new(Mutex::new(McState::new(&MidiconSettings::default())));
        let mut l = McLink::new(show.clone(), mc);
        let now = Instant::now();
        // c = vol zolang ingedrukt.
        l.handle(btn(McElement::C(1), true), now);
        assert_eq!(show.lock().sub_level(2), 65535);
        l.handle(btn(McElement::C(1), false), now);
        assert_eq!(show.lock().sub_level(2), 0);
        // a = aan, nog eens = uit.
        l.handle(btn(McElement::A(0), true), now);
        l.handle(btn(McElement::A(0), false), now);
        assert_eq!(show.lock().sub_level(1), 65535);
        l.handle(btn(McElement::A(0), true), now);
        assert_eq!(show.lock().sub_level(1), 0);
    }

    #[test]
    fn bladeren_als_het_paneel_het_zelf_niet_doet() {
        let mut l = link();
        let t = Instant::now();
        l.handle(McMsg::Event(McEvent::PageButton { memory: false, up: true }), t);
        assert!(l.tick(t + Duration::from_millis(50)).is_empty(), "nog even wachten");
        assert_eq!(l.tick(t + Duration::from_millis(200)).len(), 1);
        assert_eq!(l.state().page, 1);
        assert!(l.feedback(t).contains(&McFeedback::PlaybackPage(1)));
        // Niet onder 0 en niet boven 15.
        let t2 = t + Duration::from_secs(1);
        l.handle(McMsg::Event(McEvent::PageButton { memory: true, up: false }), t2);
        l.tick(t2 + Duration::from_millis(200));
        assert_eq!(l.state().memory_page, 0);
    }

    #[test]
    fn bladeren_als_het_paneel_het_wel_zelf_doet() {
        let mut l = link();
        let t = Instant::now();
        // Eerst het kanaal, dan de knop (of andersom): maar één stap.
        l.handle(McMsg::Event(McEvent::PlaybackPage(1)), t);
        l.handle(McMsg::Event(McEvent::PageButton { memory: false, up: true }), t);
        l.tick(t + Duration::from_millis(300));
        assert_eq!(l.state().page, 1);
        let t2 = t + Duration::from_secs(1);
        l.handle(McMsg::Event(McEvent::PageButton { memory: false, up: true }), t2);
        l.handle(McMsg::Event(McEvent::PlaybackPage(2)), t2 + Duration::from_millis(5));
        l.tick(t2 + Duration::from_millis(300));
        assert_eq!(l.state().page, 2);
        assert!(!l.feedback(t2).contains(&McFeedback::PlaybackPage(2)), "staat er al");
    }

    #[test]
    fn wiel_verschuift_de_snelheid() {
        let mut l = link();
        let now = Instant::now();
        for _ in 0..40 {
            l.handle(McMsg::Event(McEvent::Wheel { index: 0, step: 1 }), now);
        }
        assert_eq!(l.show.lock().fx_speed, 4.0);
        for _ in 0..80 {
            l.handle(McMsg::Event(McEvent::Wheel { index: 0, step: -1 }), now);
        }
        assert!((l.show.lock().fx_speed - 0.25).abs() < 1e-9);
    }

    #[test]
    fn eigen_functies() {
        let mut s = McState::new(&MidiconSettings::default());
        s.assign(McElement::Pad(6), Some(Some(Action::Blackout))).unwrap();
        assert_eq!(s.action(McElement::Pad(6)), Some(Action::Blackout));
        s.assign(McElement::Shortcut(0), Some(None)).unwrap();
        assert_eq!(s.action(McElement::Shortcut(0)), None, "doet niets");
        assert!(s.assign(McElement::Fader(0), Some(Some(Action::Go))).is_err());
        assert!(s.assign(McElement::Pad(0), Some(Some(Action::Grandmaster))).is_err());
        assert!(s.assign(McElement::Wheel(1), Some(Some(Action::SmokeHold))).is_err());
        assert!(s.assign(McElement::Pad(12), Some(None)).is_err());
        s.assign(McElement::Pad(6), None).unwrap();
        assert_eq!(s.action(McElement::Pad(6)), None);
        assert_eq!(s.settings().custom.len(), 1);
        let info = s.info();
        let f = info.functions.iter().find(|f| f.element == McElement::Shortcut(0)).unwrap();
        assert!(f.custom && f.action.is_none() && f.default == Some(Action::Go));
        let j = serde_json::to_string(&s.settings()).unwrap();
        assert_eq!(
            j,
            r#"{"port":"","custom":[{"element":{"kind":"shortcut","index":0},"action":null}]}"#
        );
    }

    #[test]
    fn eigen_pad_lampje() {
        let mut l = link();
        l.state().assign(McElement::Pad(7), Some(Some(Action::Blackout))).unwrap();
        let now = Instant::now();
        l.feedback(now);
        l.handle(btn(McElement::Pad(7), true), now);
        let fb = l.feedback(now);
        assert!(fb.contains(&McFeedback::PadLed { index: 7, lit: true }));
        assert!(fb.contains(&McFeedback::BlackoutLed(true)));
    }
}
