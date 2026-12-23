//! Elgato Stream Deck via USB (HID), zonder de Elgato-software.
//!
//! Een achtergrondthread zoekt elke 2 seconden naar een Stream Deck. Is er
//! een, dan meldt hij het model ([`DeckMsg::Connected`]) en daarna elke
//! knop die ingedrukt of losgelaten wordt. Beelden en helderheid gaan via
//! [`DeckCmd`] naar dezelfde thread, zodat er maar één plek met het apparaat
//! praat. Wordt de Stream Deck losgetrokken, dan meldt de thread
//! [`DeckMsg::Disconnected`] en zoekt hij opnieuw.
//!
//! Werkt met elk model met knopschermpjes (Original/MK1, MK.2, Mini, XL,
//! Neo, Plus); de knopbeelden tekent [`crate::deckface`].

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use elgato_streamdeck::info::Kind;
use elgato_streamdeck::{StreamDeck, StreamDeckInput};
use image::{DynamicImage, RgbImage};

/// Hoe vaak de thread zoekt als er geen Stream Deck is.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// Hoe lang één keer lezen van de knoppen mag wachten.
const READ_WAIT: Duration = Duration::from_millis(15);

/// Model en indeling van een verbonden Stream Deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckModel {
    /// Naam voor op het scherm, bijv. "Stream Deck Original".
    pub name: String,
    pub keys: u8,
    pub cols: u8,
    pub rows: u8,
    /// Breedte (= hoogte) van een knopbeeld in pixels.
    pub image_size: u32,
}

/// Wat de Stream Deck-thread meldt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckMsg {
    Connected(DeckModel),
    Disconnected,
    /// Knop `index` (vanaf 0, links boven, rij voor rij) ingedrukt of losgelaten.
    Key {
        index: u8,
        pressed: bool,
    },
    /// Er is een Stream Deck, maar Sterklicht kan hem niet openen.
    Problem(String),
}

/// Opdrachten voor de Stream Deck.
#[derive(Debug, Clone)]
pub enum DeckCmd {
    /// Beeld voor één knop (vierkant, wordt zo nodig geschaald).
    Image { key: u8, image: RgbImage },
    /// Helderheid in procent (0–100).
    Brightness(u8),
}

/// Naam van een model voor op het scherm.
pub fn model_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Original => "Stream Deck Original (MK1)",
        Kind::OriginalV2 => "Stream Deck Original V2",
        Kind::Mk2 | Kind::Mk2Scissor => "Stream Deck MK.2",
        Kind::Mk2Module | Kind::Mk2ModuleScissor => "Stream Deck MK.2 (module)",
        Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord | Kind::MiniMk2Module => "Stream Deck Mini",
        Kind::Xl | Kind::XlV2 | Kind::XlV2Module => "Stream Deck XL",
        Kind::Neo => "Stream Deck Neo",
        Kind::Plus => "Stream Deck +",
        Kind::PlusXl => "Stream Deck + XL",
        Kind::Pedal => "Stream Deck Pedal",
    }
}

fn model(kind: Kind) -> DeckModel {
    DeckModel {
        name: model_name(kind).to_string(),
        keys: kind.key_count(),
        cols: kind.column_count(),
        rows: kind.row_count(),
        image_size: kind.key_image_format().size.0 as u32,
    }
}

/// Uitleg als een gevonden Stream Deck niet open wil.
fn open_problem(err: &str) -> String {
    let mut text = tr!("Stream Deck gevonden, maar Sterklicht kan hem niet openen ({err}). " => "Stream Deck found, but Sterklicht cannot open it ({err}). ");
    if cfg!(target_os = "linux") {
        text.push_str(tr(
            "Op Linux is daar een udev-regel voor nodig; zie Beheer > Bediening > Stream Deck. ",
            "On Linux this needs a udev rule; see Settings > Control > Stream Deck. ",
        ));
    }
    text.push_str(tr(
        "Draait de Elgato Stream Deck-app nog? Sluit die dan af.",
        "Is the Elgato Stream Deck app still running? If so, close it.",
    ));
    text
}

/// Welke knoppen zijn veranderd tussen twee keer lezen.
pub fn changes(before: &[bool], now: &[bool]) -> Vec<(u8, bool)> {
    now.iter()
        .enumerate()
        .filter(|(i, s)| before.get(*i).copied().unwrap_or(false) != **s)
        .map(|(i, s)| (i as u8, *s))
        .collect()
}

/// Start de Stream Deck-thread. Geeft het kanaal voor beelden en helderheid.
pub fn start_streamdeck(events: Sender<DeckMsg>) -> Sender<DeckCmd> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("streamdeck".into())
        .spawn(move || run(events, rx))
        .expect("kan de Stream Deck-thread niet starten");
    tx
}

fn run(events: Sender<DeckMsg>, cmds: Receiver<DeckCmd>) {
    let mut hid = None;
    let mut brightness = 60u8;
    let mut last_problem: Option<String> = None;
    let mut last_scan: Option<Instant> = None;
    loop {
        // Zoeken (niet vaker dan elke 2 seconden).
        if last_scan.is_some_and(|t| t.elapsed() < SCAN_EVERY) {
            // Intussen opdrachten weggooien (beelden komen opnieuw na Connected),
            // maar de helderheid onthouden.
            match cmds.recv_timeout(Duration::from_millis(200)) {
                Ok(DeckCmd::Brightness(b)) => brightness = b,
                Ok(DeckCmd::Image { .. }) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            continue;
        }
        last_scan = Some(Instant::now());
        if hid.is_none() {
            match elgato_streamdeck::new_hidapi() {
                Ok(h) => hid = Some(h),
                Err(e) => {
                    log::warn!("USB-HID niet beschikbaar ({e}); geen Stream Deck");
                    continue;
                }
            }
        }
        let Some(api) = hid.as_mut() else { continue };
        if let Err(e) = elgato_streamdeck::refresh_device_list(api) {
            log::debug!("Stream Deck zoeken: {e}");
            continue;
        }
        let mut found = elgato_streamdeck::list_devices(api);
        found.retain(|(k, _)| k.is_visual() && k.key_count() > 0);
        found.sort_by(|a, b| a.1.cmp(&b.1));
        let Some((kind, serial)) = found.into_iter().next() else {
            last_problem = None;
            continue;
        };
        let deck = match StreamDeck::connect(api, kind, &serial) {
            Ok(d) => d,
            Err(e) => {
                let p = open_problem(&e.to_string());
                if last_problem.as_ref() != Some(&p) {
                    log::warn!("{p}");
                    let _ = events.send(DeckMsg::Problem(p.clone()));
                    last_problem = Some(p);
                }
                continue;
            }
        };
        last_problem = None;
        let m = model(kind);
        log::info!("{} verbonden ({} knoppen)", m.name, m.keys);
        let _ = deck.set_brightness(brightness);
        let _ = deck.clear_all_button_images();
        let _ = deck.flush();
        if events.send(DeckMsg::Connected(m.clone())).is_err() {
            return;
        }
        match serve(&deck, &m, &events, &cmds, &mut brightness) {
            Served::Lost(e) => {
                log::warn!("{} losgekoppeld ({e})", m.name);
                if events.send(DeckMsg::Disconnected).is_err() {
                    return;
                }
            }
            Served::Stop => {
                let _ = deck.reset();
                return;
            }
        }
    }
}

enum Served {
    Lost(String),
    Stop,
}

/// Bedient een verbonden Stream Deck tot hij weg is.
fn serve(
    deck: &StreamDeck,
    m: &DeckModel,
    events: &Sender<DeckMsg>,
    cmds: &Receiver<DeckCmd>,
    brightness: &mut u8,
) -> Served {
    let mut states = vec![false; m.keys as usize];
    loop {
        let mut wrote = false;
        loop {
            match cmds.try_recv() {
                Ok(DeckCmd::Image { key, image }) => {
                    if key >= m.keys {
                        continue;
                    }
                    let img = if image.width() != m.image_size || image.height() != m.image_size {
                        image::imageops::resize(
                            &image,
                            m.image_size,
                            m.image_size,
                            image::imageops::FilterType::Triangle,
                        )
                    } else {
                        image
                    };
                    if let Err(e) = deck.set_button_image(key, DynamicImage::ImageRgb8(img)) {
                        return Served::Lost(e.to_string());
                    }
                    wrote = true;
                }
                Ok(DeckCmd::Brightness(b)) => {
                    *brightness = b;
                    if let Err(e) = deck.set_brightness(b) {
                        return Served::Lost(e.to_string());
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Served::Stop,
            }
        }
        if wrote {
            if let Err(e) = deck.flush() {
                return Served::Lost(e.to_string());
            }
        }
        match deck.read_input(Some(READ_WAIT)) {
            Ok(StreamDeckInput::ButtonStateChange(now)) => {
                for (index, pressed) in changes(&states, &now) {
                    if events.send(DeckMsg::Key { index, pressed }).is_err() {
                        return Served::Stop;
                    }
                }
                states = now;
            }
            Ok(_) => {}
            Err(e) => return Served::Lost(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_veranderde_knoppen() {
        let before = [false, true, false];
        let now = [true, true, false];
        assert_eq!(changes(&before, &now), vec![(0, true)]);
        assert_eq!(changes(&now, &before), vec![(0, false)]);
        assert!(changes(&now, &now).is_empty());
    }

    #[test]
    fn mk1_heeft_15_knoppen_van_72_pixels() {
        let m = model(Kind::Original);
        assert_eq!((m.keys, m.cols, m.rows, m.image_size), (15, 5, 3, 72));
        assert_eq!(m.name, "Stream Deck Original (MK1)");
    }

    #[test]
    fn uitleg_noemt_de_elgato_app() {
        assert!(open_problem("x").contains("Elgato"));
    }
}
