//! Koppeling tussen de Stream Deck en Sterklicht.
//!
//! De Stream Deck heeft **pagina's**; elke knop op een pagina heeft een
//! functie (dezelfde als op de BCF2000 en andere MIDI-apparaten, zie
//! [`Action`]) of bladert door de pagina's. Op elke knop staat een beeldje
//! met tekst dat laat zien wat er gebeurt: GO toont de volgende cue, een
//! submaster of groep die aan staat licht geel op, blackout knippert rood.
//!
//! Zolang er niets is ingesteld geldt de standaardindeling ([`default_pages`]).
//! In Beheer > Bediening kun je elke knop een andere functie, tekst en kleur
//! geven; dat wordt bewaard in de instellingen van deze computer.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_control::deckface::{self, KeyFace};
use sterklicht_control::{DeckCmd, DeckMsg};
use tokio::sync::broadcast;

use crate::actions::{self, Action};
use crate::show::{Core, ShowControl};
use crate::web::{to_json, ServerMsg};

/// Meeste knoppen per pagina (Stream Deck XL).
pub const MAX_KEYS: usize = 32;
/// Meeste pagina's.
pub const MAX_PAGES: usize = 20;
/// Hoe vaak de knopbeelden worden bijgewerkt.
const TICK: Duration = Duration::from_millis(50);
/// Knippertempo van blackout.
const BLINK: Duration = Duration::from_millis(500);

/// Bladeren door de pagina's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fn", rename_all = "lowercase")]
pub enum PageFn {
    /// Volgende pagina (na de laatste weer de eerste).
    PageNext,
    /// Vorige pagina (voor de eerste de laatste).
    PagePrev,
}

/// Wat een knop doet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DeckFn {
    Page(PageFn),
    Action(Action),
}

/// Kleuren voor de knoppen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeckColor {
    Navy,
    Geel,
    Rood,
    Groen,
    Blauw,
    Oranje,
    Paars,
    Grijs,
    Wit,
    Zwart,
}

impl DeckColor {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            DeckColor::Navy => [26, 44, 103],
            DeckColor::Geel => [255, 237, 0],
            DeckColor::Rood => [190, 25, 25],
            DeckColor::Groen => [18, 120, 55],
            DeckColor::Blauw => [30, 90, 190],
            DeckColor::Oranje => [215, 110, 0],
            DeckColor::Paars => [110, 45, 160],
            DeckColor::Grijs => [64, 64, 70],
            DeckColor::Wit => [235, 235, 235],
            DeckColor::Zwart => [0, 0, 0],
        }
    }
}

/// Eén knop op een pagina.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckKey {
    #[serde(rename = "do")]
    pub function: DeckFn,
    /// Eigen tekst; leeg = de naam van de functie.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Eigen kleur; `None` = de kleur die bij de functie hoort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<DeckColor>,
}

impl DeckKey {
    fn new(function: DeckFn) -> Self {
        Self { function, label: String::new(), color: None }
    }
}

/// Een pagina: knop 0 is links boven, dan rij voor rij.
pub type DeckPage = Vec<Option<DeckKey>>;

/// Wat er van de Stream Deck bewaard wordt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckSettings {
    /// Helderheid in procent.
    pub brightness: u8,
    /// Eigen indeling; leeg = de standaardindeling.
    pub pages: Vec<DeckPage>,
}

impl Default for DeckSettings {
    fn default() -> Self {
        Self { brightness: 60, pages: Vec::new() }
    }
}

/// De standaardindeling, voor 15 knoppen (5 x 3). Bij een ander model
/// tellen de knopnummers gewoon door (rij voor rij).
pub fn default_pages() -> Vec<DeckPage> {
    use Action as A;
    let k = |a: Action| Some(DeckKey::new(DeckFn::Action(a)));
    let next = Some(DeckKey::new(DeckFn::Page(PageFn::PageNext)));
    vec![
        vec![
            k(A::Go),
            k(A::Back),
            k(A::Pause),
            k(A::Blackout),
            next.clone(),
            k(A::Sub(1)),
            k(A::Sub(2)),
            k(A::Sub(3)),
            k(A::Sub(4)),
            k(A::Sub(5)),
            k(A::Group(1)),
            k(A::Group(2)),
            k(A::Group(3)),
            k(A::Group(4)),
            k(A::Clear),
        ],
        vec![
            k(A::Sub(6)),
            k(A::Sub(7)),
            k(A::Sub(8)),
            k(A::Sub(9)),
            next,
            k(A::Preset(1)),
            k(A::Preset(2)),
            k(A::Preset(3)),
            k(A::Preset(4)),
            k(A::Preset(5)),
            k(A::FxStop),
            k(A::SmokeBurst),
            k(A::HazeTimer),
            None,
            k(A::Sub(10)),
        ],
    ]
}

/// Wat de schermen over de Stream Deck weten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeckInfo {
    /// Naam van het verbonden model, of `None`.
    pub name: Option<String>,
    /// Knoppen en kolommen van het model (15 en 5 als er geen is).
    pub keys: u8,
    pub cols: u8,
    /// Pagina die nu op de Stream Deck staat (vanaf 0).
    pub page: usize,
    /// De pagina's zoals ze gelden (eigen indeling of standaard).
    pub pages: Vec<DeckPage>,
    /// Is er een eigen indeling?
    pub custom: bool,
    pub brightness: u8,
    /// Er is een Stream Deck die niet open wil (uitleg).
    pub problem: Option<String>,
    /// Laatst ingedrukte knop (zodat Beheer hem kan aanwijzen).
    pub pressed: Option<u8>,
}

impl DeckInfo {
    pub fn new(saved: &DeckSettings) -> Self {
        let custom = !saved.pages.is_empty();
        Self {
            name: None,
            keys: 15,
            cols: 5,
            page: 0,
            pages: if custom { saved.pages.clone() } else { default_pages() },
            custom,
            brightness: saved.brightness.min(100),
            problem: None,
            pressed: None,
        }
    }

    /// Wat er bewaard moet worden.
    pub fn settings(&self) -> DeckSettings {
        DeckSettings {
            brightness: self.brightness,
            pages: if self.custom { self.pages.clone() } else { Vec::new() },
        }
    }

    fn key(&self, page: usize, key: u8) -> Option<&DeckKey> {
        self.pages.get(page)?.get(key as usize)?.as_ref()
    }

    /// Zet één knop (of maakt hem leeg).
    pub fn set_key(&mut self, page: usize, key: u8, def: Option<DeckKey>) -> Result<(), String> {
        if key as usize >= MAX_KEYS {
            return Err(tr("die knop bestaat niet", "that key does not exist").into());
        }
        let p = self
            .pages
            .get_mut(page)
            .ok_or(tr("die pagina bestaat niet", "that page does not exist"))?;
        if p.len() <= key as usize {
            p.resize(key as usize + 1, None);
        }
        p[key as usize] = def.map(|mut d| {
            d.label = d.label.trim().chars().take(40).collect();
            d
        });
        while p.last().is_some_and(|k| k.is_none()) {
            p.pop();
        }
        self.custom = true;
        Ok(())
    }

    /// Voegt een lege pagina toe. Geeft het nummer (vanaf 0).
    pub fn add_page(&mut self) -> Result<usize, String> {
        if self.pages.len() >= MAX_PAGES {
            return Err(
                tr!("meer dan {MAX_PAGES} pagina's kan niet" => "no more than {MAX_PAGES} pages are possible"),
            );
        }
        // Rechtsboven bladeren, net als op de standaardpagina's.
        let mut p: DeckPage = vec![None; self.cols.max(1) as usize];
        if let Some(last) = p.last_mut() {
            *last = Some(DeckKey::new(DeckFn::Page(PageFn::PageNext)));
        }
        self.pages.push(p);
        self.custom = true;
        Ok(self.pages.len() - 1)
    }

    pub fn remove_page(&mut self, page: usize) -> Result<(), String> {
        if self.pages.len() <= 1 {
            return Err(
                tr("de laatste pagina kan niet weg", "the last page cannot be removed").into()
            );
        }
        if page >= self.pages.len() {
            return Err(tr("die pagina bestaat niet", "that page does not exist").into());
        }
        self.pages.remove(page);
        self.page = self.page.min(self.pages.len() - 1);
        self.custom = true;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pages = default_pages();
        self.custom = false;
        self.page = self.page.min(self.pages.len() - 1);
    }

    pub fn show_page(&mut self, page: usize) {
        self.page = page.min(self.pages.len().saturating_sub(1));
    }
}

pub type SharedDeck = Arc<Mutex<DeckInfo>>;

fn bright(c: [u8; 3]) -> bool {
    (c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114) / 1000 > 150
}

const GEEL: [u8; 3] = [255, 237, 0];
const ZWART: [u8; 3] = [0, 0, 0];
const WIT: [u8; 3] = [255, 255, 255];

fn pct(v: u16) -> String {
    format!("{}%", (v as u32 * 100 + 32767) / 65535)
}

/// Standaardkleur van een functie.
fn default_color(f: DeckFn) -> DeckColor {
    match f {
        DeckFn::Page(_) => DeckColor::Grijs,
        DeckFn::Action(a) => match a {
            Action::Go | Action::SubGo(_) | Action::Cue(_) => DeckColor::Groen,
            Action::Back | Action::Clear | Action::FxStop | Action::FxSpeed => DeckColor::Grijs,
            Action::Pause => DeckColor::Oranje,
            Action::Macro(_) => DeckColor::Wit,
            Action::MacroStop => DeckColor::Grijs,
            Action::Blackout | Action::SmokeStop => DeckColor::Rood,
            Action::Grandmaster | Action::Sub(_) | Action::SubToggle(_) | Action::SubSpeed(_) => {
                DeckColor::Navy
            }
            Action::Group(_) => DeckColor::Blauw,
            Action::Preset(_) => DeckColor::Paars,
            Action::TcStart | Action::TcReset | Action::BeatTap => DeckColor::Grijs,
            Action::SmokeBurst | Action::SmokeHold | Action::HazeTimer => DeckColor::Grijs,
        },
    }
}

/// Titel, onderschrift en "aan" voor een functie, uit de stand van de show.
fn describe(
    core: &Core,
    smoke: &crate::smoke::SmokeStatus,
    f: DeckFn,
    page: usize,
    pages: usize,
    now: Instant,
) -> (String, String, bool) {
    let a = match f {
        DeckFn::Page(p) => {
            let title = match p {
                PageFn::PageNext => tr("Pagina", "Page"),
                PageFn::PagePrev => tr("Pagina", "Page"),
            };
            let sub = match p {
                PageFn::PageNext => format!("{} / {} \u{203a}", page + 1, pages),
                PageFn::PagePrev => format!("\u{2039} {} / {}", page + 1, pages),
            };
            return (title.into(), sub, false);
        }
        DeckFn::Action(a) => a,
    };
    let lit = crate::surface::action_lit(core, smoke, a);
    match a {
        Action::Go => {
            let st = core.playback.status(&core.show, now);
            let sub = match st.next {
                Some(n) => {
                    let label = core
                        .show
                        .cues
                        .index_of(n)
                        .and_then(|i| core.show.cues.cues.get(i))
                        .map(|c| c.label.trim().to_string())
                        .unwrap_or_default();
                    if label.is_empty() {
                        format!("Cue {n}")
                    } else {
                        format!("{n} {label}")
                    }
                }
                None => tr("Einde", "End").into(),
            };
            ("GO".into(), sub, false)
        }
        Action::SubGo(id) => {
            let sub = core.show.submasters.get(id);
            let name = sub.map(|s| s.name.trim()).filter(|n| !n.is_empty());
            let title = name.map_or_else(|| format!("GO {id}"), |n| format!("GO {n}"));
            let line = match (sub.and_then(|s| s.cues.as_ref()), core.sub_play.get(&id)) {
                (Some(list), Some(lp)) => match lp.status(list, now).next {
                    Some(n) => format!("Cue {n}"),
                    None => tr("Einde", "End").into(),
                },
                (Some(list), None) => list
                    .cues
                    .first()
                    .map_or(tr("Leeg", "Empty").into(), |c| format!("Cue {}", c.number)),
                (None, _) => tr("Geen cuelijst", "No cue list").into(),
            };
            (title, line, lit)
        }
        Action::Back => ("BACK".into(), String::new(), false),
        Action::Pause => ("PAUSE".into(), String::new(), lit),
        Action::Blackout => (tr("Black-out", "Blackout").into(), String::new(), lit),
        Action::Grandmaster => ("GM".into(), pct(core.grandmaster), false),
        Action::Sub(id) | Action::SubToggle(id) => {
            let level = core.sub_level(id);
            let name = core.show.submasters.get(id).map(|s| s.name.trim()).unwrap_or("");
            let title = if name.is_empty() { format!("Sub {id}") } else { name.to_string() };
            let sub = match (name.is_empty(), level > 0) {
                (true, true) => pct(level),
                (false, true) => format!("{id} · {}", pct(level)),
                (false, false) => format!("Sub {id}"),
                (true, false) => String::new(),
            };
            (title, sub, lit)
        }
        Action::Group(id) => {
            let name = core.show.palettes.group(id).map(|g| g.name.trim()).unwrap_or("");
            if name.is_empty() {
                (tr!("Groep {id}" => "Group {id}"), String::new(), lit)
            } else {
                (name.to_string(), tr!("Groep {id}" => "Group {id}"), lit)
            }
        }
        Action::Preset(id) => {
            let name = core.show.palettes.preset(id).map(|p| p.name.trim()).unwrap_or("");
            if name.is_empty() {
                (format!("Preset {id}"), String::new(), false)
            } else {
                (name.to_string(), format!("Preset {id}"), false)
            }
        }
        Action::Macro(id) => {
            let name = core.show.macros.get(id).map(|m| m.name.trim()).unwrap_or("");
            let number = format!("Macro {id}");
            let run = core.macros.status(now).into_iter().find(|r| r.id == id);
            let line = match run {
                Some(r) if r.wait.is_some() => {
                    tr!("Stap {} / {}" => "Step {} / {}", r.step, r.steps)
                }
                Some(_) => tr("Loopt", "Running").into(),
                None if name.is_empty() || name == number => String::new(),
                None => number.clone(),
            };
            (if name.is_empty() { number } else { name.to_string() }, line, lit)
        }
        Action::MacroStop => (tr("Macro's stop", "Macros stop").into(), String::new(), lit),
        Action::Clear => (tr("Wissen", "Clear").into(), "Programmer".into(), false),
        Action::Cue(n) => {
            let cues = &core.show.cues;
            let label = cues.index_of(n).map(|i| cues.cues[i].label.trim().to_string());
            (
                format!("GO {n}"),
                label.unwrap_or_else(|| tr("Bestaat niet", "Not found").into()),
                lit,
            )
        }
        Action::TcStart => (
            tr("Tijdcode", "Timecode").into(),
            if lit { tr("Loopt", "Running") } else { "Start" }.into(),
            lit,
        ),
        Action::TcReset => {
            (tr("Tijdcode", "Timecode").into(), tr("Naar begin", "To start").into(), false)
        }
        Action::BeatTap => {
            (tr("Maat", "Beat").into(), format!("{:.0} BPM", core.beat.bpm()), false)
        }
        Action::FxStop => (tr("Effecten stop", "Effects stop").into(), String::new(), false),
        Action::FxSpeed => {
            (tr("Snelheid", "Speed").into(), tr("Effecten", "Effects").into(), false)
        }
        Action::SubSpeed(id) => (tr("Snelheid", "Speed").into(), format!("Sub {id}"), false),
        Action::SmokeStop => (tr("Rook", "Smoke").into(), tr("Noodstop", "E-stop").into(), lit),
        Action::SmokeBurst => (tr("Rook-stoot", "Smoke burst").into(), String::new(), false),
        Action::SmokeHold => (tr("Rook", "Smoke").into(), tr("Vasthouden", "Hold").into(), false),
        Action::HazeTimer => ("Haze".into(), "Timer".into(), lit),
    }
}

/// Het beeld van één knop.
pub fn face(
    core: &Core,
    smoke: &crate::smoke::SmokeStatus,
    key: Option<&DeckKey>,
    page: usize,
    pages: usize,
    now: Instant,
    blink_on: bool,
) -> KeyFace {
    let Some(k) = key else { return KeyFace::blank() };
    let (title, sub, lit) = describe(core, smoke, k.function, page, pages, now);
    let title = if k.label.is_empty() { title } else { k.label.replace("\\n", "\n") };
    let color = k.color.unwrap_or_else(|| default_color(k.function)).rgb();
    let alarm = matches!(k.function, DeckFn::Action(Action::Blackout | Action::SmokeStop));
    let bg = match (lit, alarm) {
        (true, true) if blink_on => [230, 20, 20],
        (true, true) => ZWART,
        (true, false) => GEEL,
        (false, _) => color,
    };
    let fg = if bright(bg) { ZWART } else { WIT };
    let border = (lit && alarm).then_some([230, 20, 20]);
    KeyFace { title, sub, bg, fg, border }
}

fn press(show: &ShowControl, deck: &SharedDeck, index: u8, pressed: bool) -> Vec<ServerMsg> {
    let (key, count) = {
        let Ok(mut d) = deck.lock() else { return Vec::new() };
        if pressed {
            d.pressed = Some(index);
        }
        (d.key(d.page, index).cloned(), d.pages.len())
    };
    let mut out = Vec::new();
    if pressed {
        if let Some(m) = info_msg(deck) {
            out.push(m);
        }
    }
    let Some(key) = key else { return out };
    match key.function {
        DeckFn::Page(p) if pressed => {
            if let Ok(mut d) = deck.lock() {
                let n = count.max(1);
                d.page = match p {
                    PageFn::PageNext => (d.page + 1) % n,
                    PageFn::PagePrev => (d.page + n - 1) % n,
                };
            }
            out.extend(info_msg(deck));
        }
        DeckFn::Page(_) => {}
        DeckFn::Action(a) if a.is_level() => {
            // Submaster en rook: vol zolang de knop ingedrukt is.
            out.extend(actions::run(show, a, Some(if pressed { 255 } else { 0 })));
        }
        DeckFn::Action(a) if pressed => out.extend(actions::run(show, a, None)),
        DeckFn::Action(_) => {}
    }
    out
}

pub fn info_msg(deck: &SharedDeck) -> Option<ServerMsg> {
    deck.lock().ok().map(|d| ServerMsg::Deck(d.clone()))
}

/// Start de thread die de Stream Deck en de show aan elkaar knoopt.
pub fn spawn(
    show: ShowControl,
    deck: SharedDeck,
    events: Receiver<DeckMsg>,
    cmds: Sender<DeckCmd>,
    screens: broadcast::Sender<String>,
) {
    thread::Builder::new()
        .name("streamdeck-koppeling".into())
        .spawn(move || {
            let mut size = 72u32;
            let mut connected = false;
            let mut sent: Vec<Option<KeyFace>> = Vec::new();
            let mut brightness = None;
            let started = Instant::now();
            loop {
                let first = match events.recv_timeout(TICK) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                for m in first.into_iter().chain(events.try_iter()) {
                    let msgs = match m {
                        DeckMsg::Connected(model) => {
                            connected = true;
                            size = model.image_size;
                            sent = vec![None; model.keys as usize];
                            brightness = None;
                            if let Ok(mut d) = deck.lock() {
                                d.name = Some(model.name);
                                d.keys = model.keys;
                                d.cols = model.cols;
                                d.problem = None;
                            }
                            info_msg(&deck).into_iter().collect()
                        }
                        DeckMsg::Disconnected => {
                            connected = false;
                            if let Ok(mut d) = deck.lock() {
                                d.name = None;
                            }
                            info_msg(&deck).into_iter().collect()
                        }
                        DeckMsg::Problem(p) => {
                            if let Ok(mut d) = deck.lock() {
                                d.problem = Some(p);
                            }
                            info_msg(&deck).into_iter().collect()
                        }
                        DeckMsg::Key { index, pressed } => press(&show, &deck, index, pressed),
                    };
                    for out in msgs {
                        let _ = screens.send(to_json(&out));
                    }
                }
                if !connected {
                    continue;
                }
                let now = Instant::now();
                let blink_on =
                    (now.duration_since(started).as_millis() / BLINK.as_millis()).is_multiple_of(2);
                let Ok(d) = deck.lock().map(|d| d.clone()) else { return };
                if brightness != Some(d.brightness) {
                    brightness = Some(d.brightness);
                    if cmds.send(DeckCmd::Brightness(d.brightness)).is_err() {
                        return;
                    }
                }
                let faces: Vec<KeyFace> = {
                    let core = show.lock();
                    let smoke = core.smoke.status(&core.show, now);
                    (0..sent.len() as u8)
                        .map(|i| {
                            face(
                                &core,
                                &smoke,
                                d.key(d.page, i),
                                d.page,
                                d.pages.len(),
                                now,
                                blink_on,
                            )
                        })
                        .collect()
                };
                for (i, f) in faces.into_iter().enumerate() {
                    if sent[i].as_ref() == Some(&f) {
                        continue;
                    }
                    let image = deckface::render(&f, size);
                    sent[i] = Some(f);
                    if cmds.send(DeckCmd::Image { key: i as u8, image }).is_err() {
                        return;
                    }
                }
            }
        })
        .expect("kan de Stream Deck-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;
    use sterklicht_show::Show;

    fn show() -> ShowControl {
        ShowControl::new(Show::default(), None, 1)
    }

    fn deck() -> SharedDeck {
        Arc::new(Mutex::new(DeckInfo::new(&DeckSettings::default())))
    }

    #[test]
    fn knopfuncties_als_json() {
        let k = DeckKey::new(DeckFn::Action(Action::Sub(3)));
        assert_eq!(serde_json::to_string(&k).unwrap(), r#"{"do":{"fn":"sub","id":3}}"#);
        let p: DeckKey =
            serde_json::from_str(r#"{"do":{"fn":"pagenext"},"color":"geel"}"#).unwrap();
        assert_eq!(p.function, DeckFn::Page(PageFn::PageNext));
        assert_eq!(p.color, Some(DeckColor::Geel));
        let g: DeckKey = serde_json::from_str(r#"{"do":{"fn":"go"},"label":"Start"}"#).unwrap();
        assert_eq!(g.function, DeckFn::Action(Action::Go));
    }

    #[test]
    fn standaardindeling_heeft_15_knoppen_per_pagina() {
        let pages = default_pages();
        assert_eq!(pages.len(), 2);
        for p in &pages {
            assert_eq!(p.len(), 15);
            assert_eq!(p[4].as_ref().unwrap().function, DeckFn::Page(PageFn::PageNext));
        }
        assert_eq!(pages[0][0].as_ref().unwrap().function, DeckFn::Action(Action::Go));
    }

    #[test]
    fn bladeren_gaat_rond() {
        let (s, d) = (show(), deck());
        press(&s, &d, 4, true);
        assert_eq!(d.lock().unwrap().page, 1);
        press(&s, &d, 4, false);
        press(&s, &d, 4, true);
        assert_eq!(d.lock().unwrap().page, 0);
        assert_eq!(d.lock().unwrap().pressed, Some(4));
    }

    #[test]
    fn blackout_wisselt_en_knippert() {
        let (s, d) = (show(), deck());
        press(&s, &d, 3, true);
        press(&s, &d, 3, false);
        assert!(s.lock().blackout);
        let core = s.lock();
        let smoke = core.smoke.status(&core.show, Instant::now());
        let info = d.lock().unwrap().clone();
        let k = info.key(0, 3);
        let on = face(&core, &smoke, k, 0, 2, Instant::now(), true);
        let off = face(&core, &smoke, k, 0, 2, Instant::now(), false);
        assert_ne!(on.bg, off.bg, "blackout knippert");
        assert_eq!(on.title, "Black-out");
    }

    #[test]
    fn go_toont_de_volgende_cue() {
        let (s, _) = (show(), deck());
        let core = s.lock();
        let smoke = core.smoke.status(&core.show, Instant::now());
        let k = DeckKey::new(DeckFn::Action(Action::Go));
        let f = face(&core, &smoke, Some(&k), 0, 1, Instant::now(), true);
        assert_eq!((f.title.as_str(), f.sub.as_str()), ("GO", "Einde"));
        assert_eq!(f.bg, DeckColor::Groen.rgb());
    }

    #[test]
    fn eigen_tekst_en_kleur() {
        let (s, _) = (show(), deck());
        let core = s.lock();
        let smoke = core.smoke.status(&core.show, Instant::now());
        let k = DeckKey {
            function: DeckFn::Action(Action::Back),
            label: "Terug\\nnaar vorige".into(),
            color: Some(DeckColor::Wit),
        };
        let f = face(&core, &smoke, Some(&k), 0, 1, Instant::now(), true);
        assert_eq!(f.title, "Terug\nnaar vorige");
        assert_eq!(f.fg, ZWART, "zwarte tekst op een lichte knop");
    }

    #[test]
    fn indeling_aanpassen_en_bewaren() {
        let mut d = DeckInfo::new(&DeckSettings::default());
        assert!(d.settings().pages.is_empty(), "standaard wordt niet bewaard");
        d.set_key(0, 14, None).unwrap();
        assert!(d.custom);
        assert_eq!(d.settings().pages[0].len(), 14, "lege knoppen achteraan vallen weg");
        let p = d.add_page().unwrap();
        assert_eq!(p, 2);
        d.show_page(2);
        d.remove_page(2).unwrap();
        assert_eq!(d.page, 1);
        let again = DeckInfo::new(&d.settings());
        assert_eq!(again.pages, d.pages);
        d.reset();
        assert!(!d.custom);
        assert!(d.set_key(9, 0, None).is_err());
        while d.pages.len() > 1 {
            d.remove_page(0).unwrap();
        }
        assert!(d.remove_page(0).is_err());
    }

    #[test]
    fn macro_op_een_knop() {
        let c = ShowControl::new(sterklicht_show::Show::default(), None, 1);
        let store = r#"{"op":"macro_store","name":"Slot","steps":[{"do":"blackout","on":true},{"wait":60,"do":"blackout","on":false}]}"#;
        c.apply(serde_json::from_str(store).unwrap()).unwrap();
        let mut d = DeckInfo::new(&DeckSettings::default());
        d.set_key(0, 0, Some(DeckKey::new(DeckFn::Action(Action::Macro(1))))).unwrap();
        let deck: SharedDeck = Arc::new(Mutex::new(d));
        let look = || {
            let core = c.lock();
            let smoke = core.smoke.status(&core.show, Instant::now());
            let k = DeckKey::new(DeckFn::Action(Action::Macro(1)));
            face(&core, &smoke, Some(&k), 0, 1, Instant::now(), true)
        };
        assert_eq!((look().title.as_str(), look().sub.as_str()), ("Slot", "Macro 1"));
        press(&c, &deck, 0, true);
        press(&c, &deck, 0, false);
        assert!(c.lock().blackout);
        assert_eq!((look().sub.as_str(), look().bg), ("Stap 1 / 2", GEEL));
        // Nog een keer drukken stopt hem.
        press(&c, &deck, 0, true);
        assert_eq!(look().sub, "Macro 1");
    }
}
