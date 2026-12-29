//! Het show-bestand: alles van één voorstelling in één leesbaar JSON-bestand.
//!
//! Opslaan gaat veilig: eerst naar een tijdelijk bestand, dan hernoemen. De
//! vorige versie blijft bewaard als `.bak`, zodat een stroomstoring of crash
//! tijdens het opslaan nooit de hele show kost.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

use crate::cue::{CueList, CueNumber};
use crate::fixture::builtin_types;
use crate::master::Submasters;
use crate::palette::{Palettes, PresetKind};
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
    /// Tabbladen in volgorde: "play", "prog", "presets", "stage", "faders", "patch",
    /// "chan", "out".
    pub tabs: Vec<String>,
}

/// Bekende tabbladen.
pub const TABS: &[&str] = &["play", "prog", "faders", "patch", "chan", "out", "stage", "presets"];

/// Tabbladen van vóór het Toneel: oudere shows kenden alleen deze. Wat een
/// show nog niet kende, komt er bij het openen bij (zie [`Show::add_new_tabs`]).
fn tabs_before_stage() -> Vec<String> {
    ["play", "prog", "faders", "patch", "chan", "out"].iter().map(|t| t.to_string()).collect()
}

fn all_tabs() -> Vec<String> {
    TABS.iter().map(|t| t.to_string()).collect()
}

/// Standaard: drie schermen zoals in het plan. Met één venster zie je scherm 1
/// met alle tabbladen.
pub fn default_screens() -> Vec<Screen> {
    let s = |id: u32, name: &str, tabs: &[&str]| Screen {
        id,
        name: name.into(),
        tabs: tabs.iter().map(|t| t.to_string()).collect(),
    };
    vec![
        s(
            1,
            tr("Afspelen", "Playback"),
            &["play", "prog", "presets", "stage", "faders", "patch", "chan", "out"],
        ),
        s(
            2,
            tr("Programmeren", "Programming"),
            &["prog", "presets", "stage", "patch", "chan", "out"],
        ),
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
    /// Vaste plekken van groepen, presets en macro's op het tabblad Presets.
    #[serde(default, skip_serializing_if = "crate::pools::Places::is_empty")]
    pub places: crate::pools::Places,
    #[serde(default)]
    pub cues: CueList,
    #[serde(default)]
    pub submasters: Submasters,
    /// Virtuele tape onder de faders op de tablet.
    #[serde(default, skip_serializing_if = "crate::tape::Tapes::is_empty")]
    pub tapes: crate::tape::Tapes,
    /// Knoppen die een submaster met één tik in- en uit laten lopen.
    #[serde(default, skip_serializing_if = "crate::scene::Scenes::is_default")]
    pub scenes: crate::scene::Scenes,
    /// Indeling van de schermen (welke tabbladen op welk scherm).
    #[serde(default = "default_screens")]
    pub screens: Vec<Screen>,
    /// Tabbladen die deze show al kende toen de schermindeling werd bewaard.
    #[serde(default = "tabs_before_stage")]
    pub known_tabs: Vec<String>,
    /// Het toneel en de plek van de lampen (bovenaanzicht).
    #[serde(default)]
    pub stage: crate::stage::Stage,
    /// De cue die actief was bij het opslaan; na een herstart gaat Sterklicht
    /// daar direct verder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_cue: Option<CueNumber>,
    /// Rook en haze: maximale duur en standaardwaarden.
    #[serde(default)]
    pub smoke: crate::smoke::SmokeSettings,
    /// Move in Black: lampen in het donker alvast klaarzetten voor de volgende cue.
    #[serde(default)]
    pub mib: crate::playback::MoveInBlack,
    /// Macro's: meerdere handelingen onder één knop.
    #[serde(default)]
    pub macros: crate::macros::Macros,
    /// Foto's, GIF's en video's voor effecten.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<crate::media::Media>,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            name: tr("Nieuwe show", "New show").into(),
            patch: Patch { types: builtin_types(), fixtures: Vec::new() },
            palettes: Palettes::default(),
            places: Default::default(),
            cues: CueList::default(),
            submasters: Submasters::default(),
            tapes: Default::default(),
            scenes: Default::default(),
            screens: default_screens(),
            known_tabs: all_tabs(),
            stage: Default::default(),
            active_cue: None,
            smoke: Default::default(),
            mib: Default::default(),
            macros: Default::default(),
            media: Vec::new(),
        }
    }
}

impl Show {
    /// Lees een show uit tekst.
    pub fn from_json(text: &str) -> Result<Show, String> {
        let mut show: Show = serde_json::from_str(text)
            .map_err(|e| tr!("geen geldig show-bestand: {e}" => "not a valid show file: {e}"))?;
        if show.format != FORMAT {
            return Err(tr("dit is geen Sterklicht-show", "this is not a Sterklicht show").into());
        }
        if show.version > VERSION {
            return Err(tr!(
                "deze show is gemaakt met een nieuwere Sterklicht (formaat {}); werk Sterklicht bij" => "this show was made with a newer Sterklicht (format {}); update Sterklicht",
                show.version
            ));
        }
        show.add_new_tabs();
        show.tidy_places();
        show.refresh_default_names();
        Ok(show)
    }

    /// Nieuwe ingebouwde profielen (zoals de rookmachine) ook in oude shows, en
    /// de namen die Sterklicht zelf gaf in de gekozen taal.
    pub fn refresh_default_names(&mut self) {
        for t in builtin_types() {
            match self.patch.types.iter_mut().find(|x| x.key == t.key) {
                Some(x) => *x = t,
                None => self.patch.types.push(t),
            }
        }
        // Alleen de standaardnamen; een eigen naam blijft zoals hij is.
        let own = |name: &mut String, nl: &'static str, en: &'static str| {
            if name == nl || name == en {
                *name = tr(nl, en).into();
            }
        };
        own(&mut self.name, "Nieuwe show", "New show");
        for s in &mut self.screens {
            own(&mut s.name, "Afspelen", "Playback");
            own(&mut s.name, "Programmeren", "Programming");
        }
    }

    /// Iets nieuws op een gekozen plek in zijn raster zetten.
    pub fn set_place(&mut self, pool: crate::pools::Pool, place: Option<u32>, id: u32) {
        if let Some(place) = place {
            self.places.put(pool, place, id);
        }
    }

    /// De rasters gelijk maken aan de groepen, presets en macro's die er zijn.
    pub fn tidy_places(&mut self) {
        use crate::pools::Pool;
        let groups: Vec<u32> = self.palettes.groups.iter().map(|g| g.id).collect();
        self.places.tidy(Pool::Group, &groups);
        for kind in
            [PresetKind::Intensity, PresetKind::Color, PresetKind::Position, PresetKind::Beam]
        {
            let of_kind = self.palettes.presets.iter().filter(|p| p.kind == kind);
            let ids: Vec<u32> = of_kind.map(|p| p.id).collect();
            self.places.tidy(kind.into(), &ids);
        }
        let macros: Vec<u32> = self.macros.list.iter().map(|m| m.id).collect();
        self.places.tidy(Pool::Macro, &macros);
    }

    /// Nieuwe tabbladen (zoals Toneel) ook tonen in een show die van vóór dat
    /// tabblad is: op dezelfde schermen als in de standaardindeling, en anders
    /// op het eerste scherm. Wat iemand zelf heeft uitgezet blijft uit.
    pub fn add_new_tabs(&mut self) {
        let defaults = default_screens();
        for tab in TABS {
            if self.known_tabs.iter().any(|k| k == tab) {
                continue;
            }
            let mut placed = false;
            for sc in &mut self.screens {
                let Some(def) = defaults.iter().find(|d| d.id == sc.id) else { continue };
                let Some(pos) = def.tabs.iter().position(|t| t == tab) else { continue };
                if sc.tabs.iter().any(|t| t == tab) {
                    placed = true;
                    continue;
                }
                // Na het tabblad dat er in de standaardindeling voor staat.
                let at = def.tabs[..pos]
                    .iter()
                    .rev()
                    .find_map(|p| sc.tabs.iter().position(|t| t == p).map(|i| i + 1))
                    .unwrap_or(sc.tabs.len());
                sc.tabs.insert(at, tab.to_string());
                placed = true;
            }
            if !placed {
                if let Some(first) = self.screens.first_mut() {
                    first.tabs.push(tab.to_string());
                }
            }
        }
        self.known_tabs = all_tabs();
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("show is altijd te serialiseren")
    }

    /// Voor downloaden: ook de video's zitten erin, zodat de show op een andere
    /// computer compleet is.
    pub fn to_json_complete(&self) -> String {
        let mut show = self.clone();
        show.media.iter_mut().for_each(|m| m.embed = true);
        show.to_json()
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
        write_synced(&tmp, self.to_json().as_bytes())?;
        if path.exists() {
            let _ = fs::copy(path, backup_path(path));
        }
        fs::rename(&tmp, path)?;
        sync_dir(path);
        Ok(())
    }
}

/// Schrijf een bestand en wacht tot het echt op schijf staat, zodat stroom
/// eraf vlak na het opslaan niets kost (belangrijk op een lichttafel die
/// met de stekker wordt uitgezet).
pub fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut f = fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Ook de map bijwerken, zodat het hernoemen zelf bewaard blijft (Linux).
pub fn sync_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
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
                Ok(s) => {
                    Ok((s, Some(tr!("{e}; de back-up is geopend" => "{e}; the backup was opened"))))
                }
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
    fn effecten_blijven_bewaard() {
        use crate::cue::{Cue, CueNumber};
        use crate::effect::{Effect, Kind, Preset, Step};
        use crate::values::{Value, Values};
        let mut show = Show::default();
        let mut cue = Cue::new(CueNumber::whole(1));
        let mut steps = Effect::new(3, vec![1, 2], Preset::Steps);
        let mut v = Values::new();
        v.entry(2)
            .or_default()
            .insert(crate::fixture::Attribute::Dimmer, Value::Preset { preset: 5 });
        if let Kind::Steps { steps: list, .. } = &mut steps.kind {
            list.push(Step { values: v });
        }
        cue.effects = vec![steps, Effect::new(4, vec![1], Preset::Rainbow)];
        cue.effects_off = true;
        show.cues.cues.push(cue);
        show.submasters
            .store(
                1,
                "Fx".into(),
                Values::new(),
                vec![Effect::new(9, vec![1], Preset::Strobe)],
                false,
            )
            .unwrap();
        let back = Show::from_json(&show.to_json()).unwrap();
        assert_eq!(back.cues, show.cues);
        assert_eq!(back.submasters, show.submasters);
    }

    #[test]
    fn oude_show_krijgt_het_toneel_erbij() {
        let old = Show {
            screens: vec![
                Screen {
                    id: 1,
                    name: "A".into(),
                    tabs: vec!["play".into(), "prog".into(), "faders".into()],
                },
                Screen { id: 2, name: "B".into(), tabs: vec!["prog".into(), "patch".into()] },
                Screen { id: 3, name: "C".into(), tabs: vec!["faders".into()] },
            ],
            ..Show::default()
        };
        let mut v: serde_json::Value = serde_json::from_str(&old.to_json()).unwrap();
        v.as_object_mut().unwrap().remove("known_tabs");
        let show = Show::from_json(&v.to_string()).unwrap();
        assert_eq!(show.screens[0].tabs, ["play", "prog", "presets", "stage", "faders"]);
        assert_eq!(show.screens[1].tabs, ["prog", "presets", "stage", "patch"]);
        assert_eq!(show.screens[2].tabs, ["faders"]);

        // Zelf uitgezet na het bijwerken: blijft uit.
        let mut s = show.clone();
        s.screens[0].tabs.retain(|t| t != "stage");
        let again = Show::from_json(&s.to_json()).unwrap();
        assert_eq!(again.screens[0].tabs, ["play", "prog", "presets", "faders"]);
    }

    #[test]
    fn opslaan_en_openen() {
        let path = temp("roundtrip");
        let mut show = Show::default();
        show.patch
            .add(
                PatchedFixture {
                    options: Default::default(),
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
