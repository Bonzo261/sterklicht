//! Functies die je op een paneel kunt leggen: GO, Back, Pause, blackout,
//! grandmaster en submasters. De BCF2000 en andere MIDI-apparaten gebruiken
//! dezelfde functies.

use serde::{Deserialize, Serialize};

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
}

impl Action {
    /// Heeft deze functie een stand (fader) of is het een knop?
    pub fn is_level(self) -> bool {
        matches!(self, Action::Grandmaster | Action::Sub(_))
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
        }
    }
}

/// Voert een functie uit. `level` (0..=255) is de stand van een fader;
/// `None` bij een knop. Geeft de berichten voor de schermen.
pub fn run(show: &ShowControl, action: Action, level: Option<u8>) -> Vec<ServerMsg> {
    let full = |l: Option<u8>| l.unwrap_or(255) as u16 * 257;
    let cmd = match action {
        Action::Go => ShowCmd::Go,
        Action::Back => ShowCmd::Back,
        Action::Pause => ShowCmd::Pause,
        Action::Blackout => ShowCmd::Blackout { on: None },
        Action::Grandmaster => ShowCmd::Grandmaster { level: full(level) },
        Action::Sub(id) => ShowCmd::SubLevel { id, level: full(level) },
    };
    match show.apply(cmd) {
        Ok(changed) => show_msgs(show, changed),
        Err(e) => {
            log::debug!("{}: {e}", action.label());
            Vec::new()
        }
    }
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
        // Een submaster die niet bestaat: geen fout naar de schermen.
        assert!(run(&show, Action::Sub(5), Some(255)).is_empty());
    }
}
