//! Het show-bestand: alles van één voorstelling in één leesbaar JSON-bestand.
//!
//! Opslaan gaat veilig: eerst naar een tijdelijk bestand, dan hernoemen. De
//! vorige versie blijft bewaard als `.bak`, zodat een stroomstoring of crash
//! tijdens het opslaan nooit de hele show kost.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cue::{CueList, CueNumber};
use crate::fixture::builtin_types;
use crate::master::Submasters;
use crate::palette::Palettes;
use crate::patch::Patch;

/// Herkenning van een Sterklicht-show.
pub const FORMAT: &str = "sterklicht-show";
/// Huidige versie van het bestandsformaat.
pub const VERSION: u32 = 1;

/// Eén scherm (venster) met zijn tabbladen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub id: u32,
    pub name: String,
    /// Tabbladen in volgorde: "play", "prog", "stage", "faders", "patch", "chan", "out".
    pub tabs: Vec<String>,
}

/// Bekende tabbladen.
pub const TABS: &[&str] = &["play", "prog", "faders", "patch", "chan", "out", "stage"];

/// Standaard: drie schermen zoals in het plan. Met één venster zie je scherm 1
/// met alle tabbladen.
pub fn default_screens() -> Vec<Screen> {
    let s = |id: u32, name: &str, tabs: &[&str]| Screen {
        id,
        name: name.into(),
        tabs: tabs.iter().map(|t| t.to_string()).collect(),
    };
    vec![
        s(1, "Afspelen", &["play", "prog", "stage", "faders", "patch", "chan", "out"]),
        s(2, "Programmeren", &["prog", "stage", "patch", "chan", "out"]),
        s(3, "Faders", &["faders", "chan", "out"]),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Show {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub patch: Patch,
    #[serde(default)]
    pub palettes: Palettes,
    #[serde(default)]
    pub cues: CueList,
    #[serde(default)]
    pub submasters: Submasters,
    /// Indeling van de schermen (welke tabbladen op welk scherm).
    #[serde(default = "default_screens")]
    pub screens: Vec<Screen>,
    /// Het toneel en de plek van de lampen (bovenaanzicht).
    #[serde(default)]
    pub stage: crate::stage::Stage,
    /// De cue die actief was bij het opslaan; na een herstart gaat Sterklicht
    /// daar direct verder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_cue: Option<CueNumber>,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            name: "Nieuwe show".into(),
            patch: Patch { types: builtin_types(), fixtures: Vec::new() },
            palettes: Palettes::default(),
            cues: CueList::default(),
            submasters: Submasters::default(),
            screens: default_screens(),
            stage: Default::default(),
            active_cue: None,
        }
    }
}

impl Show {
    /// Lees een show uit tekst.
    pub fn from_json(text: &str) -> Result<Show, String> {
        let show: Show =
            serde_json::from_str(text).map_err(|e| format!("geen geldig show-bestand: {e}"))?;
        if show.format != FORMAT {
            return Err("dit is geen Sterklicht-show".into());
        }
        if show.version > VERSION {
            return Err(format!(
                "deze show is gemaakt met een nieuwere Sterklicht (formaat {}); werk Sterklicht bij",
                show.version
            ));
        }
        Ok(show)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("show is altijd te serialiseren")
    }

    pub fn load(path: &Path) -> Result<Show, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Show::from_json(&text)
    }

    /// Opslaan, met de vorige versie als `.bak`.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, self.to_json())?;
        if path.exists() {
            let _ = fs::copy(path, backup_path(path));
        }
        fs::rename(&tmp, path)
    }
}

pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

/// Open de show, of de back-up als de show zelf beschadigd is.
pub fn load_with_backup(path: &Path) -> Result<(Show, Option<String>), String> {
    match Show::load(path) {
        Ok(s) => Ok((s, None)),
        Err(e) => {
            let bak = backup_path(path);
            match Show::load(&bak) {
                Ok(s) => Ok((s, Some(format!("{e}; de back-up is geopend")))),
                Err(_) => Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch::PatchedFixture;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sterklicht-show-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("show.json")
    }

    #[test]
    fn opslaan_en_openen() {
        let path = temp("roundtrip");
        let mut show = Show::default();
        show.patch
            .add(
                PatchedFixture {
                    number: 1,
                    label: "Front".into(),
                    type_key: "sterklicht/dimmer".into(),
                    mode: "1-kanaals".into(),
                    universe: 1,
                    address: 1,
                },
                1,
            )
            .unwrap();
        show.save(&path).unwrap();
        assert_eq!(Show::load(&path).unwrap(), show);
        // Tweede keer opslaan maakt een back-up.
        show.name = "Versie 2".into();
        show.save(&path).unwrap();
        assert_eq!(Show::load(&backup_path(&path)).unwrap().name, "Nieuwe show");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn beschadigde_show_valt_terug_op_back_up() {
        let path = temp("backup");
        let show = Show::default();
        show.save(&path).unwrap();
        show.save(&path).unwrap();
        fs::write(&path, "{kapot").unwrap();
        let (s, warning) = load_with_backup(&path).unwrap();
        assert_eq!(s, show);
        assert!(warning.unwrap().contains("back-up"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn vreemde_bestanden_worden_geweigerd() {
        assert!(Show::from_json(r#"{"format":"iets","version":1}"#)
            .unwrap_err()
            .contains("geen Sterklicht"));
        assert!(Show::from_json(r#"{"format":"sterklicht-show","version":99}"#)
            .unwrap_err()
            .contains("nieuwere"));
    }
}
