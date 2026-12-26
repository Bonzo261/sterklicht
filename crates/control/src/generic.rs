//! Andere MIDI-apparaten dan de BCF2000 (keyboards, padcontrollers, faderboxen).
//!
//! Een achtergrondthread luistert naar alle MIDI-ingangen, behalve de poorten
//! die worden overgeslagen (zoals de BCF2000, die zijn eigen driver heeft). Komt
//! er een apparaat bij of gaat er een weg, dan volgt de thread dat vanzelf.
//! Wat een knop of fader doet, bepaalt de app (met "leren").

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use crate::midi_ports::{MidiInput, MidiInputConnection};

/// Wat de MIDI-thread meldt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiInMsg {
    /// De lijst met aangesloten apparaten is veranderd.
    Ports(Vec<String>),
    /// Een bericht van een apparaat.
    Message { port: String, bytes: Vec<u8> },
}

/// Moet deze poort worden overgeslagen?
pub fn skip_port(name: &str, skip: &[String]) -> bool {
    let n = name.to_lowercase();
    n.contains("midi through")
        || n.contains("sterklicht")
        || skip.iter().any(|s| n.contains(&s.to_lowercase()))
}

/// Delen van poortnamen die niet meedoen, aan te passen terwijl Sterklicht draait.
pub type SharedSkip = Arc<RwLock<Vec<String>>>;

/// Start de thread. `skip`: delen van poortnamen die niet meedoen, bijv.
/// "BCF2000" en "MIDIcon" (die hebben hun eigen driver).
pub fn start_midi_inputs(skip: SharedSkip, events: Sender<MidiInMsg>) {
    thread::Builder::new()
        .name("midi".into())
        .spawn(move || {
            let mut open: BTreeMap<String, MidiInputConnection<()>> = BTreeMap::new();
            let mut wait = Duration::from_secs(2);
            let mut warned = false;
            loop {
                let lister = match MidiInput::new("Sterklicht apparaten") {
                    Ok(l) => l,
                    Err(e) => {
                        if !warned {
                            log::warn!("MIDI is niet beschikbaar: {e}");
                            warned = true;
                        }
                        thread::sleep(wait);
                        wait = (wait * 2).min(Duration::from_secs(60));
                        continue;
                    }
                };
                let skip = skip.read().map(|s| s.clone()).unwrap_or_default();
                let ports = lister.ports();
                let names: Vec<(String, crate::midi_ports::MidiInputPort)> = ports
                    .into_iter()
                    .filter_map(|p| Some((lister.port_name(&p).ok()?, p)))
                    .filter(|(n, _)| !skip_port(n, &skip))
                    .collect();
                let before: Vec<String> = open.keys().cloned().collect();
                open.retain(|name, _| names.iter().any(|(n, _)| n == name));
                for (name, port) in names {
                    if open.contains_key(&name) {
                        continue;
                    }
                    let Ok(input) = MidiInput::new("Sterklicht in") else { continue };
                    let tx = events.clone();
                    let port_name = name.clone();
                    match input.connect(
                        &port,
                        "sterklicht-midi-in",
                        move |_, msg, _| {
                            let _ = tx.send(MidiInMsg::Message {
                                port: port_name.clone(),
                                bytes: msg.to_vec(),
                            });
                        },
                        (),
                    ) {
                        Ok(conn) => {
                            log::info!("MIDI-apparaat verbonden: {name}");
                            open.insert(name, conn);
                        }
                        Err(e) => log::debug!("MIDI-ingang {name} niet te openen: {e}"),
                    }
                }
                let now: Vec<String> = open.keys().cloned().collect();
                if now != before && events.send(MidiInMsg::Ports(now)).is_err() {
                    return;
                }
                thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("kan de MIDI-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slaat_bcf_en_doorgeefpoorten_over() {
        let skip = vec!["BCF2000".to_string()];
        assert!(skip_port("BCF2000:BCF2000 MIDI 1 24:0", &skip));
        assert!(skip_port("Midi Through:Midi Through Port-0 14:0", &skip));
        assert!(!skip_port("nanoKONTROL2", &skip));
    }
}
