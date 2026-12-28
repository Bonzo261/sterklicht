//! De schoolstand van de Android-app: alleen de scèneknoppen, de rest achter
//! een pincode.
//!
//! Een tablet op een school moet vanzelf weer licht geven als hij opnieuw
//! start. Daarom staat naast de instellingen `schoolstand.json`, met welke
//! scènes aan stonden. De app zelf (Kotlin) leest dat bestand ook: is het er,
//! dan staat de schoolstand aan, en `home` zegt of Sterklicht het startscherm
//! van de tablet mag zijn.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sterklicht_core::Sending;
use sterklicht_lang::tr;

use crate::phone;
use crate::show::{SceneMemory, ShowCmd, ShowControl};
use crate::web::{self, AppState, ClientMsg, ServerMsg};

/// Zoveel keer mis, dan even wachten.
const TRIES: u32 = 5;
const WAIT: Duration = Duration::from_secs(30);

/// Bewaard bij de instellingen; ontbreekt dit, dan staat de schoolstand uit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchoolSettings {
    /// De pincode staat leesbaar in de eigen map van de app, waar andere apps
    /// niet bij kunnen. Hij houdt kinderen tegen, geen inbrekers.
    pub pin: String,
    /// Sterklicht openen als de tablet aangaat.
    pub home: bool,
}

/// Wat er in `schoolstand.json` staat.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    home: bool,
    scenes: Option<SceneMemory>,
}

/// Berichten van het scherm.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SchoolCmd {
    /// Aanzetten, of een andere pincode kiezen.
    On {
        pin: String,
    },
    Off,
    Home {
        on: bool,
    },
    Unlock {
        pin: String,
    },
    /// Terug naar de knoppen: de rest weer op slot.
    Lock,
}

/// Voor het scherm; de pincode gaat nooit mee.
#[derive(Debug, Clone, Serialize)]
pub struct SchoolInfo {
    pub home: bool,
    pub locked: bool,
}

#[derive(Debug, Default)]
struct Inner {
    unlocked: bool,
    wrong: u32,
    wait_until: Option<Instant>,
    saved: Option<Stored>,
}

/// Of de instellingen nu open zijn. Na het starten altijd op slot.
#[derive(Debug, Clone, Default)]
pub struct SchoolLock(Arc<Mutex<Inner>>);

impl SchoolLock {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn settings(state: &AppState) -> Option<SchoolSettings> {
    state.settings().phone.school.filter(|_| state.is_phone())
}

pub fn info(state: &AppState) -> Option<SchoolInfo> {
    settings(state)
        .map(|s| SchoolInfo { home: s.home, locked: !state.school_lock().lock().unlocked })
}

/// Staat de schoolstand aan, en is de pincode niet gegeven?
pub fn locked(state: &AppState) -> bool {
    info(state).is_some_and(|i| i.locked)
}

/// Mag dit bericht ook zonder pincode?
pub fn allows(msg: &ClientMsg) -> bool {
    match msg {
        ClientMsg::Show { cmd } => matches!(
            **cmd,
            ShowCmd::SceneTap { .. }
                | ShowCmd::SceneMode { .. }
                | ShowCmd::ScenesOff
                | ShowCmd::Grandmaster { .. }
        ),
        ClientMsg::School { cmd } => matches!(cmd, SchoolCmd::Unlock { .. } | SchoolCmd::Lock),
        _ => false,
    }
}

pub fn refused() -> String {
    tr("Geef eerst de pincode.", "Enter the PIN first.").into()
}

fn check_pin(pin: &str) -> Result<(), String> {
    if (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err(tr("Kies een pincode van 4 tot 8 cijfers.", "Choose a PIN of 4 to 8 digits.").into())
    }
}

pub fn apply(state: &AppState, cmd: SchoolCmd) -> Result<Vec<ServerMsg>, String> {
    if !state.is_phone() {
        return Err(
            tr("dit kan alleen in de telefoon-app", "only the phone app can do this").into()
        );
    }
    let show = state.show_control();
    let now = settings(state);
    let mut out = Vec::new();
    match (cmd, now) {
        (SchoolCmd::On { pin }, now) => {
            check_pin(&pin)?;
            if show.lock().show.scenes.buttons.is_empty() {
                return Err(tr(
                    "Deze show heeft nog geen scèneknoppen. Maak ze eerst op de pc.",
                    "This show has no scene buttons yet. Create them on the PC first.",
                )
                .into());
            }
            let fresh = now.is_none();
            let home = now.is_some_and(|s| s.home);
            let school = SchoolSettings { pin, home };
            web::save_settings(state, |s| s.phone.school = Some(school))?;
            state.school_lock().lock().unlocked = true;
            if fresh {
                log::info!("Schoolstand aan");
                out.extend(only_scenes(show));
            }
            store(state);
        }
        (SchoolCmd::Off, _) => {
            web::save_settings(state, |s| s.phone.school = None)?;
            show.set_scenes_only(false);
            store(state);
            log::info!("Schoolstand uit");
        }
        (_, None) => {
            return Err(tr("De schoolstand staat uit.", "School mode is off.").into());
        }
        (SchoolCmd::Home { on }, Some(_)) => {
            web::save_settings(state, |s| {
                if let Some(x) = &mut s.phone.school {
                    x.home = on;
                }
            })?;
            store(state);
        }
        (SchoolCmd::Unlock { pin }, Some(s)) => unlock(state, &pin, &s.pin, Instant::now())?,
        (SchoolCmd::Lock, Some(_)) => {
            state.school_lock().lock().unlocked = false;
            // Een net geopende show kan met een cue begonnen zijn.
            if show.playback().current.is_some() {
                out.extend(only_scenes(show));
            }
            state.reserve().gate().set(Sending::All);
        }
    }
    out.push(ServerMsg::Phone(phone::info(state)));
    Ok(out)
}

fn only_scenes(show: &ShowControl) -> Vec<ServerMsg> {
    let memory = show.scene_memory();
    web::show_msgs(show, show.start_scenes(&memory))
}

fn unlock(state: &AppState, given: &str, pin: &str, now: Instant) -> Result<(), String> {
    let lock = state.school_lock();
    let mut l = lock.lock();
    if let Some(left) = l.wait_until.and_then(|t| t.checked_duration_since(now)) {
        let s = left.as_secs() + 1;
        return Err(
            tr!("Te vaak mis. Probeer het over {s} seconden opnieuw." => "Too many wrong attempts. Try again in {s} seconds."),
        );
    }
    l.wait_until = None;
    if given == pin {
        l.unlocked = true;
        l.wrong = 0;
        return Ok(());
    }
    l.wrong += 1;
    if l.wrong >= TRIES {
        l.wrong = 0;
        l.wait_until = Some(now + WAIT);
    }
    Err(tr("Dat is niet de goede pincode.", "That is not the right PIN.").into())
}

fn file(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("schoolstand.json")
}

/// Schrijft de stand weg als er iets veranderd is. Het slot blijft zolang
/// dicht, zodat uitzetten en wegschrijven elkaar niet kruisen.
fn store(state: &AppState) {
    let Some(path) = state.settings_path().map(|p| file(&p)) else { return };
    let lock = state.school_lock();
    let mut l = lock.lock();
    let Some(school) = settings(state) else {
        l.saved = None;
        if let Err(e) = std::fs::remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("Schoolstand niet opgeruimd: {e}");
            }
        }
        return;
    };
    let new = Stored { home: school.home, scenes: Some(state.show_control().scene_memory()) };
    if l.saved.as_ref() == Some(&new) {
        return;
    }
    let tmp = path.with_extension("json.tmp");
    let done = serde_json::to_string(&new)
        .map_err(std::io::Error::other)
        .and_then(|t| sterklicht_show::file::write_synced(&tmp, t.as_bytes()))
        .and_then(|_| std::fs::rename(&tmp, &path));
    match done {
        Ok(()) => {
            sterklicht_show::file::sync_dir(&path);
            l.saved = Some(new);
        }
        Err(e) => log::warn!("Schoolstand niet bewaard: {e}"),
    }
}

/// Bij het starten, vóór er licht naar buiten gaat: dezelfde scènes weer aan.
pub fn resume(show: &ShowControl, settings_path: Option<&Path>) {
    let stored: Stored = settings_path
        .and_then(|p| std::fs::read_to_string(file(p)).ok())
        .and_then(|t| {
            serde_json::from_str(&t)
                .inspect_err(|e| log::warn!("Schoolstand onleesbaar ({e}); alles begint uit"))
                .ok()
        })
        .unwrap_or_default();
    let memory = stored.scenes.unwrap_or_else(|| show.scene_memory());
    log::info!("Schoolstand: scènes {:?} weer aan", memory.on);
    show.start_scenes(&memory);
}

/// Houdt bij welke scènes aan staan.
pub fn watch(state: AppState) {
    // Als taak, niet als thread: hij moet stoppen als de kern stopt.
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if settings(&state).is_some() {
                store(&state);
            }
        }
    });
}
