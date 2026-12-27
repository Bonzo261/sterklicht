//! Macro's: meerdere handelingen onder één knop.
//!
//! Een macro is een lijst stappen die na elkaar worden uitgevoerd. Elke stap
//! kan een wachttijd hebben, gerekend vanaf het begin van de vorige stap. Een
//! fader kan in een stap in een aantal seconden naar zijn nieuwe stand lopen;
//! de volgende stap wacht daar niet op.
//!
//! Het uitvoeren zelf zit in het programma (`crates/app/src/macros.rs`).

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::cue::CueNumber;

/// Meeste macro's in een show (net zoveel als er op een paneelknop passen).
pub const MAX_MACROS: usize = 99;
/// Meeste stappen in een macro.
pub const MAX_STEPS: usize = 100;
/// Langste wachttijd en langste fade, in seconden.
pub const MAX_SECONDS: f64 = 3600.0;

/// Wat een stap doet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum MacroAction {
    // Cuelijst
    Go,
    Back,
    Pause,
    Goto {
        cue: CueNumber,
    },
    // Submasters en masters
    /// Submaster naar `level`% in `fade` seconden.
    Sub {
        id: u32,
        level: f64,
        #[serde(default)]
        fade: f64,
    },
    /// GO, Back of een vaste cue op een cuelijst-fader.
    SubGo {
        id: u32,
    },
    SubBack {
        id: u32,
    },
    SubGoto {
        id: u32,
        cue: CueNumber,
    },
    /// Grandmaster naar `level`% in `fade` seconden.
    Grandmaster {
        level: f64,
        #[serde(default)]
        fade: f64,
    },
    /// Blackout aan, uit of (zonder `on`) omzetten.
    Blackout {
        #[serde(default)]
        on: Option<bool>,
    },
    // Programmer
    Group {
        id: u32,
    },
    Preset {
        id: u32,
    },
    /// Een regel zoals op de commandoregel, bijv. "1 thru 4 @ 50".
    Command {
        text: String,
    },
    Clear,
    // Effecten
    FxStop,
    /// Snelheid van alle effecten (1 = normaal).
    FxSpeed {
        speed: f64,
    },
    // Rook
    SmokeBurst,
    /// Haze-timer aan of uit.
    Haze {
        on: bool,
    },
    /// Noodstop rook aan of uit.
    SmokeStop {
        on: bool,
    },
}

/// Eén stap van een macro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroStep {
    /// Seconden wachten vóór deze stap, vanaf het begin van de vorige.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wait: f64,
    #[serde(flatten)]
    pub action: MacroAction,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Macro {
    pub id: u32,
    pub name: String,
    pub steps: Vec<MacroStep>,
}

impl MacroStep {
    fn check(&self) -> Result<(), String> {
        seconds(self.wait, tr("de wachttijd", "the wait time"))?;
        match &self.action {
            MacroAction::Sub { level, fade, .. } | MacroAction::Grandmaster { level, fade } => {
                if !(0.0..=100.0).contains(level) {
                    return Err(
                        tr("een stand gaat van 0 tot 100%", "a level goes from 0 to 100%").into()
                    );
                }
                seconds(*fade, tr("de fadetijd", "the fade time"))
            }
            MacroAction::FxSpeed { speed } if !(0.25..=4.0).contains(speed) => {
                Err(tr("de effectsnelheid gaat van ¼ tot 4", "the effect speed goes from ¼ to 4")
                    .into())
            }
            MacroAction::Command { text } if text.trim().is_empty() => {
                Err(tr("vul een commando in", "enter a command").into())
            }
            MacroAction::Command { text } if text.chars().count() > 200 => {
                Err(tr("het commando is te lang", "the command is too long").into())
            }
            _ => Ok(()),
        }
    }
}

fn seconds(v: f64, what: &str) -> Result<(), String> {
    if (0.0..=MAX_SECONDS).contains(&v) {
        Ok(())
    } else {
        Err(
            tr!("{what} gaat van 0 tot {MAX_SECONDS} seconden" => "{what} goes from 0 to {MAX_SECONDS} seconds"),
        )
    }
}

/// Alle macro's van een show, op nummer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Macros {
    pub list: Vec<Macro>,
}

impl Macros {
    pub fn get(&self, id: u32) -> Option<&Macro> {
        self.list.iter().find(|m| m.id == id)
    }

    /// Bewaart een macro. Zonder `id` komt hij achteraan; anders vervangt hij
    /// de macro met dat nummer. Geeft het nummer.
    pub fn store(
        &mut self,
        id: Option<u32>,
        name: &str,
        steps: Vec<MacroStep>,
    ) -> Result<u32, String> {
        let id = id.unwrap_or_else(|| self.list.iter().map(|m| m.id).max().unwrap_or(0) + 1);
        if id == 0 {
            return Err(tr("macronummers beginnen bij 1", "macro numbers start at 1").into());
        }
        if steps.is_empty() {
            return Err(tr(
                "een macro heeft minstens één stap nodig",
                "a macro needs at least one step",
            )
            .into());
        }
        if steps.len() > MAX_STEPS {
            return Err(
                tr!("een macro heeft hooguit {MAX_STEPS} stappen" => "a macro has at most {MAX_STEPS} steps"),
            );
        }
        for (i, s) in steps.iter().enumerate() {
            s.check().map_err(|e| tr!("stap {}: {e}" => "step {}: {e}", i + 1))?;
        }
        if self.get(id).is_none() && self.list.len() >= MAX_MACROS {
            return Err(tr!("hooguit {MAX_MACROS} macro's" => "at most {MAX_MACROS} macros"));
        }
        let name: String = name.trim().chars().take(40).collect();
        let name = if name.is_empty() { format!("Macro {id}") } else { name };
        self.list.retain(|m| m.id != id);
        self.list.push(Macro { id, name, steps });
        self.list.sort_by_key(|m| m.id);
        Ok(id)
    }

    pub fn rename(&mut self, id: u32, name: &str) -> bool {
        let Some(m) = self.list.iter_mut().find(|m| m.id == id) else { return false };
        m.name = name.trim().chars().take(40).collect();
        true
    }

    pub fn remove(&mut self, id: u32) {
        self.list.retain(|m| m.id != id);
    }

    /// Een cue uit de hoofdcuelijst kreeg een ander nummer: "Ga naar cue" gaat mee.
    pub fn renumber_cue(&mut self, from: CueNumber, to: CueNumber) {
        for s in self.list.iter_mut().flat_map(|m| &mut m.steps) {
            if let MacroAction::Goto { cue } = &mut s.action {
                if *cue == from {
                    *cue = to;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(wait: f64, action: MacroAction) -> MacroStep {
        MacroStep { wait, action }
    }

    #[test]
    fn leesbaar_in_het_showbestand() {
        let steps = vec![
            step(0.0, MacroAction::Go),
            step(1.5, MacroAction::Sub { id: 2, level: 80.0, fade: 3.0 }),
            step(0.0, MacroAction::Goto { cue: "2.5".parse().unwrap() }),
        ];
        let json = serde_json::to_string(&steps).unwrap();
        assert_eq!(
            json,
            r#"[{"do":"go"},{"wait":1.5,"do":"sub","id":2,"level":80.0,"fade":3.0},{"do":"goto","cue":"2.5"}]"#
        );
        assert_eq!(serde_json::from_str::<Vec<MacroStep>>(&json).unwrap(), steps);
    }

    #[test]
    fn bewaren_en_nummeren() {
        let mut m = Macros::default();
        let go = || vec![step(0.0, MacroAction::Go)];
        assert_eq!(m.store(None, "  Applaus ", go()), Ok(1));
        assert_eq!(m.get(1).unwrap().name, "Applaus");
        assert_eq!(m.store(None, "", go()), Ok(2));
        assert_eq!(m.get(2).unwrap().name, "Macro 2");
        m.remove(1);
        // Een vrijgekomen nummer komt niet terug: er kan nog een knop aan hangen.
        assert_eq!(m.store(None, "", go()), Ok(3));
        assert_eq!(m.store(Some(2), "Anders", go()), Ok(2));
        assert_eq!(m.list.len(), 2);
    }

    #[test]
    fn foute_stappen_geweigerd() {
        let mut m = Macros::default();
        assert!(m.store(None, "x", vec![]).is_err());
        for bad in [
            step(-1.0, MacroAction::Go),
            step(f64::NAN, MacroAction::Go),
            step(0.0, MacroAction::Sub { id: 1, level: 101.0, fade: 0.0 }),
            step(0.0, MacroAction::Grandmaster { level: 50.0, fade: 9999.0 }),
            step(0.0, MacroAction::FxSpeed { speed: 0.0 }),
            step(0.0, MacroAction::Command { text: " ".into() }),
        ] {
            let e = m.store(None, "x", vec![step(0.0, MacroAction::Go), bad]).unwrap_err();
            assert!(e.starts_with("stap 2: "), "{e}");
        }
        assert!(m.list.is_empty());
    }

    #[test]
    fn cue_hernummeren_gaat_mee() {
        let mut m = Macros::default();
        let n = |s: &str| s.parse::<CueNumber>().unwrap();
        let steps = vec![
            step(0.0, MacroAction::Goto { cue: n("3") }),
            step(0.0, MacroAction::SubGoto { id: 1, cue: n("3") }),
        ];
        m.store(None, "x", steps).unwrap();
        m.renumber_cue(n("3"), n("4"));
        let s = &m.get(1).unwrap().steps;
        assert_eq!(s[0].action, MacroAction::Goto { cue: n("4") });
        assert_eq!(s[1].action, MacroAction::SubGoto { id: 1, cue: n("3") }, "andere lijst");
    }
}
