//! Andere MIDI-apparaten: functies koppelen met "leren".
//!
//! In Beheer kies je een functie (bijv. GO of Submaster 3) en beweeg je daarna
//! de knop of fader op het apparaat. Die koppeling wordt bewaard in de
//! instellingen. Een CC-knop telt als ingedrukt vanaf waarde 64; een noot als
//! ingedrukt bij "note on".

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_control::{surface::from_7bit, MidiInMsg};
use tokio::sync::broadcast;

use crate::actions::{self, Action};
use crate::settings::{self, Settings};
use crate::show::ShowControl;
use crate::timecode::TimeCtl;
use crate::web::{to_json, ServerMsg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Cc,
    Note,
    /// Program Change: het nummer is het programma (1–128).
    Program,
}

/// Welke knop of fader op welk apparaat.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MidiKey {
    pub port: String,
    pub kind: Kind,
    /// MIDI-kanaal 1–16.
    pub channel: u8,
    pub number: u8,
}

impl MidiKey {
    pub fn label(&self) -> String {
        let k = match self.kind {
            Kind::Cc => "CC",
            Kind::Note => tr("Noot", "Note"),
            Kind::Program => tr("Programma", "Program"),
        };
        tr!("{} · {k} {} (kanaal {})" => "{} · {k} {} (channel {})", self.port, self.number, self.channel)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    pub key: MidiKey,
    pub action: Action,
}

/// Een MIDI-bericht ontleed: welke knop, en de stand (0..=127).
pub fn parse(port: &str, bytes: &[u8]) -> Option<(MidiKey, u8)> {
    let port = port.to_string();
    let (status, number, value) = match *bytes {
        [status, number] if status & 0xf0 == 0xC0 => {
            let channel = (status & 0x0f) + 1;
            let key = MidiKey { port, kind: Kind::Program, channel, number: number.min(127) + 1 };
            return Some((key, 127));
        }
        [status, number, value] => (status, number, value),
        _ => return None,
    };
    let channel = (status & 0x0f) + 1;
    let (kind, value) = match status & 0xf0 {
        0xB0 => (Kind::Cc, value),
        0x90 => (Kind::Note, value),
        0x80 => (Kind::Note, 0),
        _ => return None,
    };
    Some((MidiKey { port, kind, channel, number }, value.min(127)))
}

#[derive(Debug, Default)]
pub struct MidiState {
    pub ports: Vec<String>,
    pub learning: Option<Action>,
    pub mappings: Vec<Mapping>,
    /// Laatst ontvangen bericht (om te zien of een apparaat iets doet).
    pub last: Option<String>,
    pressed: BTreeMap<MidiKey, bool>,
}

/// Wat de schermen over MIDI weten.
#[derive(Debug, Clone, Serialize)]
pub struct MidiInfo {
    pub ports: Vec<String>,
    pub learning: Option<Action>,
    pub mappings: Vec<MappingInfo>,
    pub last: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MappingInfo {
    pub key: String,
    pub action: Action,
    pub label: String,
}

/// Alles wat de MIDI-koppeling nodig heeft.
#[derive(Clone)]
pub struct MidiCtx {
    pub state: Arc<Mutex<MidiState>>,
    pub show: ShowControl,
    pub settings: Arc<Mutex<Settings>>,
    pub path: Option<PathBuf>,
}

impl MidiCtx {
    pub fn new(show: ShowControl, settings: Arc<Mutex<Settings>>, path: Option<PathBuf>) -> Self {
        let mappings = settings.lock().map(|s| s.midi.clone()).unwrap_or_default();
        let state = MidiState { mappings, ..Default::default() };
        Self { state: Arc::new(Mutex::new(state)), show, settings, path }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MidiState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn info(&self) -> MidiInfo {
        let s = self.lock();
        MidiInfo {
            ports: s.ports.clone(),
            learning: s.learning,
            mappings: s
                .mappings
                .iter()
                .map(|m| MappingInfo {
                    key: m.key.label(),
                    action: m.action,
                    label: m.action.label(),
                })
                .collect(),
            last: s.last.clone(),
        }
    }

    pub fn msg(&self) -> ServerMsg {
        ServerMsg::Midi(self.info())
    }

    fn save(&self) {
        let mappings = self.lock().mappings.clone();
        let saved = {
            let Ok(mut s) = self.settings.lock() else { return };
            s.midi = mappings;
            s.clone()
        };
        if let Some(path) = &self.path {
            if let Err(e) = settings::save(path, &saved) {
                log::warn!("MIDI-koppelingen niet bewaard: {e}");
            }
        }
    }

    /// Begin met leren voor een functie, of stop (`None`).
    pub fn learn(&self, action: Option<Action>) -> Vec<ServerMsg> {
        self.lock().learning = action;
        vec![self.msg()]
    }

    pub fn delete(&self, index: usize) -> Result<Vec<ServerMsg>, String> {
        {
            let mut s = self.lock();
            if index >= s.mappings.len() {
                return Err(tr("die koppeling bestaat niet", "that mapping does not exist").into());
            }
            s.mappings.remove(index);
        }
        self.save();
        Ok(vec![self.msg()])
    }

    /// Verwerkt een melding van de MIDI-thread. Geeft de berichten voor de schermen.
    pub fn handle(&self, msg: MidiInMsg) -> Vec<ServerMsg> {
        match msg {
            MidiInMsg::Ports(p) => {
                self.lock().ports = p;
                vec![self.msg()]
            }
            MidiInMsg::Message { port, bytes } => self.message(&port, &bytes),
        }
    }

    fn message(&self, port: &str, bytes: &[u8]) -> Vec<ServerMsg> {
        let Some((key, value)) = parse(port, bytes) else { return Vec::new() };
        let mut s = self.lock();
        if let Some(action) = s.learning {
            // Alleen een ingedrukte knop of bewegende fader leren, geen "loslaten".
            if key.kind == Kind::Note && value == 0 {
                return Vec::new();
            }
            s.mappings.retain(|m| m.key != key);
            s.mappings.push(Mapping { key: key.clone(), action });
            s.learning = None;
            s.last = Some(key.label());
            drop(s);
            self.save();
            return vec![self.msg()];
        }
        let actions: Vec<Action> =
            s.mappings.iter().filter(|m| m.key == key).map(|m| m.action).collect();
        let down = value >= 64 || (key.kind == Kind::Note && value > 0);
        // Een Program Change kent geen loslaten: elk bericht telt.
        let was_down =
            key.kind != Kind::Program && s.pressed.insert(key.clone(), down).unwrap_or(false);
        let label = key.label();
        let show_last = s.last.as_deref() != Some(label.as_str());
        s.last = Some(label);
        drop(s);
        let mut out = Vec::new();
        for a in actions {
            if a.is_level() {
                let level = match key.kind {
                    Kind::Cc => from_7bit(value),
                    Kind::Note | Kind::Program => {
                        if down {
                            255
                        } else {
                            0
                        }
                    }
                };
                out.extend(actions::run(&self.show, a, Some(level)));
            } else if down && !was_down {
                out.extend(actions::run(&self.show, a, None));
            }
        }
        if show_last {
            out.push(self.msg());
        }
        out
    }
}

/// Start de thread die MIDI-berichten verwerkt.
/// Tijdcode en MIDI Show Control gaan naar `time`, de rest naar de koppelingen.
pub fn spawn(
    ctx: MidiCtx,
    time: TimeCtl,
    events: Receiver<MidiInMsg>,
    screens: broadcast::Sender<String>,
) {
    thread::Builder::new()
        .name("midi-functies".into())
        .spawn(move || {
            while let Ok(m) = events.recv() {
                if let MidiInMsg::Message { port, bytes } = &m {
                    for out in time.midi(port, bytes) {
                        let _ = screens.send(to_json(&out));
                    }
                }
                for out in ctx.handle(m) {
                    let _ = screens.send(to_json(&out));
                }
            }
        })
        .expect("kan de MIDI-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;
    use sterklicht_show::Show;

    fn ctx() -> MidiCtx {
        MidiCtx::new(
            ShowControl::new(Show::default(), None, 1),
            Arc::new(Mutex::new(Settings::default())),
            None,
        )
    }

    fn msg(bytes: &[u8]) -> MidiInMsg {
        MidiInMsg::Message { port: "nanoKONTROL".into(), bytes: bytes.to_vec() }
    }

    #[test]
    fn berichten_ontleden() {
        let (k, v) = parse("x", &[0xB1, 7, 100]).unwrap();
        assert_eq!((k.kind, k.channel, k.number, v), (Kind::Cc, 2, 7, 100));
        let (k, v) = parse("x", &[0x80, 60, 40]).unwrap();
        assert_eq!((k.kind, v), (Kind::Note, 0));
        assert!(parse("x", &[0xF8]).is_none());
        let (k, v) = parse("x", &[0xC2, 4]).unwrap();
        assert_eq!((k.kind, k.channel, k.number, v), (Kind::Program, 3, 5, 127));
    }

    #[test]
    fn leren_en_gebruiken() {
        let c = ctx();
        c.learn(Some(Action::Grandmaster));
        c.handle(msg(&[0xB0, 7, 10]));
        assert_eq!(c.lock().mappings.len(), 1);
        assert!(c.lock().learning.is_none());
        assert_eq!(c.settings.lock().unwrap().midi.len(), 1, "bewaard in de instellingen");
        c.handle(msg(&[0xB0, 7, 0]));
        assert_eq!(c.show.lock().grandmaster, 0);
        c.handle(msg(&[0xB0, 7, 127]));
        assert_eq!(c.show.lock().grandmaster, 65535);

        // Knop: alleen bij indrukken, niet bij loslaten of vasthouden.
        c.learn(Some(Action::Blackout));
        c.handle(msg(&[0x90, 36, 100]));
        c.handle(msg(&[0x80, 36, 0]));
        c.handle(msg(&[0x90, 36, 100]));
        assert!(c.show.lock().blackout);
        c.handle(msg(&[0x90, 36, 100]));
        assert!(c.show.lock().blackout, "nog steeds ingedrukt");
        c.handle(msg(&[0x90, 36, 0]));
        c.handle(msg(&[0x90, 36, 90]));
        assert!(!c.show.lock().blackout);

        c.delete(0).unwrap();
        assert_eq!(c.lock().mappings.len(), 1);
        assert!(c.delete(5).is_err());
    }

    #[test]
    fn program_change_werkt_elke_keer() {
        let c = ctx();
        c.learn(Some(Action::Blackout));
        c.handle(msg(&[0xC0, 0]));
        c.handle(msg(&[0xC0, 0]));
        assert!(c.show.lock().blackout);
        c.handle(msg(&[0xC0, 0]));
        assert!(!c.show.lock().blackout, "ook zonder loslaten ertussen");
    }

    #[test]
    fn rook_en_effecten_vanaf_een_midi_knop() {
        let c = ctx();
        c.show
            .apply(
                serde_json::from_str(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/rook-1","mode":"1-kanaals","universe":1,"address":1}}"#)
                .unwrap(),
            )
            .unwrap();
        let fog = |c: &MidiCtx| c.show.output()[&1][&sterklicht_show::Attribute::Fog];
        // Vasthouden: rook zolang de noot ingedrukt is, ook zonder herhaling.
        c.learn(Some(Action::SmokeHold));
        c.handle(msg(&[0x90, 40, 100]));
        c.handle(msg(&[0x90, 40, 100]));
        std::thread::sleep(std::time::Duration::from_millis(1300));
        assert_eq!(fog(&c), sterklicht_show::FULL);
        c.handle(msg(&[0x80, 40, 0]));
        assert_eq!(fog(&c), 0);
        // Noodstop.
        c.learn(Some(Action::SmokeStop));
        c.handle(msg(&[0x90, 41, 100]));
        c.handle(msg(&[0x80, 41, 0]));
        c.handle(msg(&[0x90, 41, 100]));
        assert!(c.show.smoke().stop);
        // Snelheid van alle effecten op een draaiknop.
        c.learn(Some(Action::FxSpeed));
        c.handle(msg(&[0xB0, 20, 127]));
        c.handle(msg(&[0xB0, 20, 127]));
        assert_eq!(c.show.lock().fx_speed, 4.0);
    }
}
