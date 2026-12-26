//! MIDI-aansluiting van de BCF2000, met automatisch (her)verbinden.
//!
//! Een achtergrondthread kijkt elke seconde of de BCF2000 is aangesloten. Wordt
//! hij losgetrokken en weer ingeplugd, dan verbindt Sterklicht vanzelf opnieuw.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::Duration;
use sterklicht_lang::tr;

use crate::midi_ports::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

use crate::bcf2000::{bcl_reply, Bcf2000Map, LAYOUT};
use crate::surface::{ControlEvent, Feedback, Layout, Surface};

/// Wat de verbindingsthread meldt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceMsg {
    Connected(String),
    Disconnected,
    Event(ControlEvent),
    /// Het paneel stuurt CC-berichten die niet bij de indeling passen: het staat
    /// waarschijnlijk op een andere preset. Eén keer per verbinding.
    Foreign,
    /// Uitkomst van het instellen van het paneel: `None` = gelukt, anders de fout.
    Programmed(Option<String>),
}

/// Kiest de juiste poort uit een lijst namen. Op Windows heeft de BCF2000 ook
/// extra poorten zoals "MIDIIN2 (BCF2000)"; die slaan we over.
pub fn pick_port(names: &[String], wanted: &str) -> Option<usize> {
    let w = wanted.to_lowercase();
    let candidates: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| n.to_lowercase().contains(&w))
        .map(|(i, _)| i)
        .collect();
    candidates
        .iter()
        .copied()
        .find(|&i| {
            let n = names[i].to_lowercase();
            !n.starts_with("midiin") && !n.starts_with("midiout")
        })
        .or_else(|| candidates.first().copied())
}

/// Een verbonden BCF2000.
pub struct Bcf2000 {
    name: String,
    map: SharedMap,
    _input: MidiInputConnection<()>,
    output: MidiOutputConnection,
    events: Sender<SurfaceMsg>,
    /// BCL-regels die het paneel afkeurde bij het laatste instellen.
    bcl_errors: Arc<AtomicU32>,
    /// Al gemeld dat er onbekende berichten binnenkomen.
    foreign_sent: Arc<AtomicBool>,
}

impl Surface for Bcf2000 {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn layout(&self) -> Layout {
        LAYOUT
    }

    fn send(&mut self, feedback: Feedback) -> io::Result<()> {
        let map = self.map.read().map(|m| *m).unwrap_or_default();
        match map.encode(feedback) {
            Some(msg) => self.output.send(&msg).map_err(|e| io::Error::other(e.to_string())),
            None => Ok(()),
        }
    }

    fn program(&mut self) -> io::Result<()> {
        self.bcl_errors.store(0, Ordering::Relaxed);
        self.foreign_sent.store(false, Ordering::Relaxed);
        let result = (|| {
            let map = self.map.read().map(|m| *m).unwrap_or_default();
            for msg in map.bcl_sysex(1) {
                self.output.send(&msg).map_err(|e| io::Error::other(e.to_string()))?;
                // Het paneel verwerkt elke regel apart; niet te snel achter elkaar.
                thread::sleep(Duration::from_millis(40));
            }
            // Wachten op de laatste antwoorden.
            thread::sleep(Duration::from_millis(300));
            match self.bcl_errors.load(Ordering::Relaxed) {
                0 => Ok(()),
                n => Err(io::Error::other(
                    tr!("het paneel keurde {n} regels af" => "the panel rejected {n} lines"),
                )),
            }
        })();
        let _ =
            self.events.send(SurfaceMsg::Programmed(result.as_ref().err().map(|e| e.to_string())));
        // Alles opnieuw naar het paneel sturen (faders, lampjes).
        let _ = self.events.send(SurfaceMsg::Connected(self.name.clone()));
        result
    }
}

fn port_names(input: &MidiInput) -> Vec<String> {
    input.ports().iter().filter_map(|p| input.port_name(p).ok()).collect()
}

fn connect(wanted: &str, map: SharedMap, events: Sender<SurfaceMsg>) -> Option<Bcf2000> {
    let input = MidiInput::new("Sterklicht in").ok()?;
    let in_ports = input.ports();
    let in_names: Vec<String> =
        in_ports.iter().map(|p| input.port_name(p).unwrap_or_default()).collect();
    let in_port = in_ports.get(pick_port(&in_names, wanted)?)?.clone();

    let output = MidiOutput::new("Sterklicht uit").ok()?;
    let out_ports = output.ports();
    let out_names: Vec<String> =
        out_ports.iter().map(|p| output.port_name(p).unwrap_or_default()).collect();
    let out_port = out_ports.get(pick_port(&out_names, wanted)?)?.clone();

    let name = input.port_name(&in_port).unwrap_or_else(|_| wanted.to_string());
    let tx = events.clone();
    let in_map = map.clone();
    let bcl_errors = Arc::new(AtomicU32::new(0));
    let errors = bcl_errors.clone();
    let foreign = Arc::new(AtomicBool::new(false));
    let foreign_sent = foreign.clone();
    let input_conn = input
        .connect(
            &in_port,
            "sterklicht-bcf2000-in",
            move |_, msg, _| {
                let map = in_map.read().map(|m| *m).unwrap_or_default();
                if let Some(ev) = map.decode(msg) {
                    let _ = tx.send(SurfaceMsg::Event(ev));
                } else if let Some((line, err)) = bcl_reply(msg) {
                    if err != 0 {
                        log::warn!("BCF2000 keurt BCL-regel {line} af (fout {err})");
                        errors.fetch_add(1, Ordering::Relaxed);
                    }
                } else if msg.len() == 3
                    && msg[0] & 0xf0 == 0xB0
                    && !foreign_sent.swap(true, Ordering::Relaxed)
                {
                    log::warn!(
                        "BCF2000 stuurt CC {} op kanaal {}: staat hij op de goede preset?",
                        msg[1],
                        (msg[0] & 0x0f) + 1
                    );
                    let _ = tx.send(SurfaceMsg::Foreign);
                }
            },
            (),
        )
        .map_err(|e| log::warn!("BCF2000-ingang niet te openen: {e}"))
        .ok()?;
    let output_conn = output
        .connect(&out_port, "sterklicht-bcf2000-out")
        .map_err(|e| log::warn!("BCF2000-uitgang niet te openen: {e}"))
        .ok()?;
    Some(Bcf2000 {
        name,
        map,
        _input: input_conn,
        output: output_conn,
        events,
        bcl_errors,
        foreign_sent: foreign,
    })
}

/// Gedeelde toegang tot het verbonden paneel (of niets).
pub type SharedSurface = Arc<Mutex<Option<Box<dyn Surface>>>>;

/// De MIDI-indeling van het paneel, aan te passen terwijl Sterklicht draait.
pub type SharedMap = Arc<RwLock<Bcf2000Map>>;

/// Start de thread die de BCF2000 zoekt en verbonden houdt.
pub fn start_bcf2000(map: SharedMap, events: Sender<SurfaceMsg>) -> SharedSurface {
    let shared: SharedSurface = Arc::new(Mutex::new(None));
    let surface = shared.clone();
    thread::Builder::new()
        .name("bcf2000".into())
        .spawn(move || {
            let wanted = "BCF2000";
            let mut connected = false;
            // Eén vaste MIDI-client om poorten op te zoeken. Lukt dat niet (geen
            // MIDI op dit systeem), dan steeds minder vaak opnieuw proberen.
            let mut lister: Option<MidiInput> = None;
            let mut wait = Duration::from_secs(1);
            loop {
                if lister.is_none() {
                    match MidiInput::new("Sterklicht zoeken") {
                        Ok(i) => {
                            lister = Some(i);
                            wait = Duration::from_secs(1);
                        }
                        Err(e) => {
                            if wait == Duration::from_secs(1) {
                                log::warn!("MIDI is niet beschikbaar: {e}");
                            }
                            thread::sleep(wait);
                            wait = (wait * 2).min(Duration::from_secs(60));
                            continue;
                        }
                    }
                }
                let names = lister.as_ref().map(port_names).unwrap_or_default();
                let present = pick_port(&names, wanted).is_some();
                if connected && !present {
                    if let Ok(mut s) = surface.lock() {
                        *s = None;
                    }
                    connected = false;
                    log::info!("BCF2000 losgekoppeld");
                    if events.send(SurfaceMsg::Disconnected).is_err() {
                        return;
                    }
                }
                if !connected && present {
                    if let Some(dev) = connect(wanted, map.clone(), events.clone()) {
                        let name = dev.name();
                        if let Ok(mut s) = surface.lock() {
                            *s = Some(Box::new(dev));
                        }
                        connected = true;
                        log::info!("BCF2000 verbonden: {name}");
                        if events.send(SurfaceMsg::Connected(name)).is_err() {
                            return;
                        }
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("kan de BCF2000-thread niet starten");
    shared
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn kiest_de_hoofdpoort_op_windows() {
        let n = names(&["Microsoft GS Wavetable", "MIDIIN2 (BCF2000)", "BCF2000"]);
        assert_eq!(pick_port(&n, "BCF2000"), Some(2));
    }

    #[test]
    fn werkt_met_alsa_namen_op_linux() {
        let n = names(&["Midi Through:Midi Through Port-0 14:0", "BCF2000:BCF2000 MIDI 1 24:0"]);
        assert_eq!(pick_port(&n, "BCF2000"), Some(1));
    }

    #[test]
    fn geen_bcf_geeft_niets() {
        assert_eq!(pick_port(&names(&["USB MIDI Keyboard"]), "BCF2000"), None);
        assert_eq!(pick_port(&[], "BCF2000"), None);
    }

    #[test]
    fn alleen_een_extra_poort_is_beter_dan_niets() {
        assert_eq!(pick_port(&names(&["MIDIIN2 (BCF2000)"]), "BCF2000"), Some(0));
    }
}
