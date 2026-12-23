//! Functies die je op een paneel kunt leggen: GO, Back, Pause, blackout,
//! grandmaster, submasters, groepen, presets en macro's. De BCF2000, de Stream Deck en
//! andere MIDI-apparaten gebruiken dezelfde functies.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use sterklicht_show::{CueNumber, TimeCode};

use crate::show::{ShowCmd, ShowControl};
use crate::web::{show_msgs, ServerMsg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fn", content = "id", rename_all = "lowercase")]
pub enum Action {
    Go,
    Back,
    Pause,
    /// Blackout aan/uit (wisselt bij elke druk).
    Blackout,
    /// Grandmaster op de stand van de fader.
    Grandmaster,
    /// Submaster op de stand van de fader (knop: vol zolang ingedrukt).
    Sub(u32),
    /// GO op een cuelijst-fader.
    SubGo(u32),
    /// Submaster vol of weer uit; bij een cuelijst-fader GO.
    SubToggle(u32),
    /// Alle effecten uit de programmer stoppen.
    FxStop,
    /// Snelheid van alle effecten (fader: midden = normaal).
    FxSpeed,
    /// Snelheid van de effecten op een submaster (fader: midden = normaal).
    SubSpeed(u32),
    /// Noodstop rook aan/uit.
    SmokeStop,
    /// Rookstoot (standaard van de show).
    SmokeBurst,
    /// Rook zolang de knop ingedrukt is.
    SmokeHold,
    /// Haze-timer aan/uit.
    HazeTimer,
    /// Groep selecteren (in de programmer).
    Group(u32),
    /// Preset toepassen op de selectie.
    Preset(u32),
    /// Programmer wissen.
    Clear,
    /// GO naar een bepaalde cue.
    Cue(CueNumber),
    /// Eigen tijdcodeklok starten of stoppen.
    TcStart,
    /// Eigen tijdcodeklok terug naar het begin.
    TcReset,
    /// Meetikken met de muziek (de eerste tik is de 1).
    BeatTap,
    /// Macro starten, of stoppen als hij loopt.
    Macro(u32),
    /// Alle lopende macro's stoppen.
    MacroStop,
}

impl Action {
    /// Heeft deze functie een stand (fader) of is het een knop?
    pub fn is_level(self) -> bool {
        matches!(
            self,
            Action::Grandmaster
                | Action::Sub(_)
                | Action::FxSpeed
                | Action::SubSpeed(_)
                | Action::SmokeHold
        )
    }

    /// Naam voor op het scherm.
    pub fn label(self) -> String {
        match self {
            Action::Go => "GO".into(),
            Action::Back => "Back".into(),
            Action::Pause => "Pause".into(),
            Action::Blackout => "Blackout".into(),
            Action::Grandmaster => "Grandmaster".into(),
            Action::Sub(id) => format!("Submaster {id}"),
            Action::SubGo(id) => tr!("GO cuelijst-fader {id}" => "GO cue list fader {id}"),
            Action::SubToggle(id) => tr!("Submaster {id} aan/uit" => "Submaster {id} on/off"),
            Action::FxStop => tr("Effecten stoppen", "Stop effects").into(),
            Action::FxSpeed => tr("Snelheid alle effecten", "Speed of all effects").into(),
            Action::SubSpeed(id) => {
                tr!("Snelheid effecten submaster {id}" => "Speed of submaster {id} effects")
            }
            Action::SmokeStop => tr("Rook uit (noodstop)", "Smoke off (emergency stop)").into(),
            Action::SmokeBurst => tr("Rookstoot", "Smoke burst").into(),
            Action::SmokeHold => tr("Rook (vasthouden)", "Smoke (hold)").into(),
            Action::HazeTimer => tr("Haze-timer aan/uit", "Haze timer on/off").into(),
            Action::Group(id) => tr!("Groep {id}" => "Group {id}"),
            Action::Preset(id) => format!("Preset {id}"),
            Action::Clear => tr("Programmer wissen", "Clear programmer").into(),
            Action::Cue(n) => tr!("GO naar cue {n}" => "GO to cue {n}"),
            Action::TcStart => tr("Tijdcode start/stop", "Timecode start/stop").into(),
            Action::TcReset => tr("Tijdcode naar begin", "Timecode to start").into(),
            Action::BeatTap => tr("Maat tikken", "Tap the beat").into(),
            Action::Macro(id) => format!("Macro {id}"),
            Action::MacroStop => tr("Macro's stoppen", "Stop macros").into(),
        }
    }
}

/// Voert een functie uit. `level` (0..=255) is de stand van een fader;
/// `None` bij een knop. Geeft de berichten voor de schermen.
pub fn run(show: &ShowControl, action: Action, level: Option<u8>) -> Vec<ServerMsg> {
    try_run(show, action, level).unwrap_or_else(|e| {
        log::debug!("{}: {e}", action.label());
        Vec::new()
    })
}

/// Als [`run`], maar geeft de reden als het niet lukt.
pub fn try_run(
    show: &ShowControl,
    action: Action,
    level: Option<u8>,
) -> Result<Vec<ServerMsg>, String> {
    let full = |l: Option<u8>| l.unwrap_or(255) as u16 * 257;
    let cmd = match action {
        Action::Go => ShowCmd::Go,
        Action::Back => ShowCmd::Back,
        Action::Pause => ShowCmd::Pause,
        Action::Blackout => ShowCmd::Blackout { on: None },
        Action::Grandmaster => ShowCmd::Grandmaster { level: full(level) },
        Action::Sub(id) => ShowCmd::SubLevel { id, level: full(level) },
        Action::SubGo(id) => ShowCmd::SubGo { id },
        Action::SubToggle(id) => {
            let core = show.lock();
            let list = core.show.submasters.get(id).is_some_and(|s| s.cues.is_some());
            let on = core.sub_level(id) > 0;
            drop(core);
            if list {
                ShowCmd::SubGo { id }
            } else {
                ShowCmd::SubLevel { id, level: if on { 0 } else { 65535 } }
            }
        }
        Action::FxStop => ShowCmd::EffectStopAll,
        Action::FxSpeed => ShowCmd::FxSpeed { speed: speed_of(level.unwrap_or(128)) },
        Action::SubSpeed(id) => ShowCmd::SubSpeed { id, speed: speed_of(level.unwrap_or(128)) },
        Action::SmokeStop => ShowCmd::SmokeStop { on: None },
        Action::SmokeBurst => ShowCmd::SmokeBurst { burst: None },
        Action::SmokeHold => ShowCmd::SmokeHold { on: level.unwrap_or(255) >= 128, latch: true },
        Action::HazeTimer => {
            let on = show.smoke().timer.is_none();
            ShowCmd::SmokeTimer { on, timer: None }
        }
        Action::Group(id) => ShowCmd::SelectGroup { id },
        Action::Preset(id) => ShowCmd::ApplyPreset { id },
        Action::Clear => ShowCmd::Clear,
        Action::Cue(n) => ShowCmd::GoTo { number: n.to_string() },
        Action::TcStart => ShowCmd::TcRun { on: None },
        Action::TcReset => ShowCmd::TcLocate { at: TimeCode::default() },
        Action::BeatTap => ShowCmd::BeatTap,
        Action::Macro(id) => ShowCmd::MacroRun { id },
        Action::MacroStop => ShowCmd::MacroStop { id: None },
    };
    Ok(show_msgs(show, show.apply(cmd)?))
}

/// Fader of draaiknop (0..=255) naar een snelheid: ¼× tot 4×, midden = 1×.
pub fn speed_of(level: u8) -> f64 {
    if (125..=131).contains(&level) {
        return 1.0;
    }
    0.25 * 16f64.powf(level as f64 / 255.0)
}

/// Snelheid terug naar een stand (voor de lichtkrans van de draaiknop).
pub fn level_of(speed: f64) -> u8 {
    if (speed - 1.0).abs() < 0.02 {
        return 128;
    }
    ((speed / 0.25).max(1.0).ln() / 16f64.ln() * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functies_als_json() {
        assert_eq!(serde_json::to_string(&Action::Go).unwrap(), r#"{"fn":"go"}"#);
        assert_eq!(serde_json::to_string(&Action::Sub(3)).unwrap(), r#"{"fn":"sub","id":3}"#);
        let a: Action = serde_json::from_str(r#"{"fn":"grandmaster"}"#).unwrap();
        assert_eq!(a, Action::Grandmaster);
        assert_eq!(serde_json::to_string(&Action::Group(2)).unwrap(), r#"{"fn":"group","id":2}"#);
        assert_eq!(serde_json::to_string(&Action::Clear).unwrap(), r#"{"fn":"clear"}"#);
        let cue: Action = serde_json::from_str(r#"{"fn":"cue","id":"2.5"}"#).unwrap();
        assert_eq!(cue.label(), "GO naar cue 2.5");
        assert_eq!(serde_json::to_string(&Action::TcStart).unwrap(), r#"{"fn":"tcstart"}"#);
        assert_eq!(serde_json::to_string(&Action::Macro(4)).unwrap(), r#"{"fn":"macro","id":4}"#);
        assert_eq!(serde_json::to_string(&Action::MacroStop).unwrap(), r#"{"fn":"macrostop"}"#);
    }

    #[test]
    fn grandmaster_en_blackout() {
        let show = ShowControl::new(sterklicht_show::Show::default(), None, 1);
        run(&show, Action::Grandmaster, Some(0));
        assert_eq!(show.lock().grandmaster, 0);
        run(&show, Action::Blackout, None);
        assert!(show.lock().blackout);
        run(&show, Action::Blackout, None);
        assert!(!show.lock().blackout);
        // Snelheid: midden = normaal, randen = ¼× en 4×.
        assert_eq!(speed_of(128), 1.0);
        assert!((speed_of(0) - 0.25).abs() < 1e-9 && (speed_of(255) - 4.0).abs() < 1e-9);
        for l in [0u8, 40, 128, 200, 255] {
            assert!(level_of(speed_of(l)).abs_diff(l) <= 1, "stand {l}");
        }
        run(&show, Action::FxSpeed, Some(255));
        assert_eq!(show.lock().fx_speed, 4.0);
        // Een submaster die niet bestaat: geen fout naar de schermen.
        assert!(run(&show, Action::Sub(5), Some(255)).is_empty());
    }
}
