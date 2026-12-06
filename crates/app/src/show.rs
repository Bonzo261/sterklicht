//! De show in het programma: patch, programmer, cuelijst en afspelen.
//!
//! Alles staat in één [`Core`] achter een slot. De uitvoer-thread leest hem 44
//! keer per seconde via [`ShowRenderer`]; de schermen sturen er commando's
//! naartoe via de WebSocket ([`ShowCmd`]). Na elke wijziging wordt de show
//! automatisch opgeslagen, zodat er na een crash of herstart niets kwijt is.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sterklicht_core::{Renderer, CHANNELS};
use sterklicht_show::file::load_with_backup;
use sterklicht_show::render::{combine, render};
use sterklicht_show::{
    ofl, Attribute, CueNumber, Group, Levels, PatchedFixture, Playback, PlaybackStatus, PresetKind,
    Programmer, Range, RecordMode, Show, Value, Values,
};

/// Alles wat bij de lopende show hoort.
pub struct Core {
    pub show: Show,
    /// Telt op bij elke wijziging van de show (voor de cache van het afspelen).
    pub rev: u64,
    pub programmer: Programmer,
    pub playback: Playback,
    /// Laatste melding van de commandoregel.
    pub message: Option<String>,
}

impl Core {
    pub fn new(show: Show) -> Self {
        let mut core = Core {
            show,
            rev: 0,
            programmer: Programmer::default(),
            playback: Playback::default(),
            message: None,
        };
        if let Some(n) = core.show.active_cue {
            let Core { show, playback, .. } = &mut core;
            if playback.goto(show, 0, Instant::now(), n, true).is_ok() {
                log::info!("Verder bij cue {n}");
            }
        }
        core
    }

    /// Alle waarden zoals ze nu naar buiten gaan (cuelijst + programmer).
    pub fn levels(&mut self, now: Instant) -> Levels {
        let Core { show, rev, programmer, playback, .. } = self;
        let pb = playback.levels(show, *rev, now);
        let prog = show.palettes.resolve_all(&programmer.values);
        combine(&pb, &prog)
    }
}

pub type SharedCore = Arc<Mutex<Core>>;

fn lock(core: &SharedCore) -> MutexGuard<'_, Core> {
    core.lock().unwrap_or_else(|p| p.into_inner())
}

/// Laat de uitvoer-thread de armaturen in de DMX-frames zetten.
pub struct ShowRenderer(pub SharedCore);

impl Renderer for ShowRenderer {
    fn render(&self, now: Instant, frames: &mut [(u16, [u8; CHANNELS])]) {
        let mut core = lock(&self.0);
        let levels = core.levels(now);
        render(&core.show, &levels, frames);
    }
}

/// Commando's van de schermen.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ShowCmd {
    // Show
    NewShow,
    OpenShow {
        text: String,
    },
    Rename {
        name: String,
    },
    // Patch
    ImportOfl {
        filename: String,
        text: String,
    },
    RemoveType {
        key: String,
    },
    PatchAdd {
        fixture: PatchedFixture,
        count: u32,
    },
    PatchUpdate {
        number: u32,
        fixture: PatchedFixture,
    },
    PatchRemove {
        numbers: Vec<u32>,
    },
    // Programmer
    Select {
        fixtures: Vec<u32>,
    },
    Toggle {
        fixture: u32,
    },
    Command {
        text: String,
    },
    Set {
        attr: Attribute,
        value: u16,
    },
    SetOne {
        fixture: u32,
        attr: Attribute,
        value: u16,
    },
    Release {
        attr: Option<Attribute>,
    },
    Clear,
    Home,
    // Groepen en presets
    StoreGroup {
        id: Option<u32>,
        name: String,
    },
    SelectGroup {
        id: u32,
    },
    DeleteGroup {
        id: u32,
    },
    StorePreset {
        id: Option<u32>,
        name: String,
        kind: PresetKind,
        merge: bool,
    },
    ApplyPreset {
        id: u32,
    },
    DeletePreset {
        id: u32,
    },
    // Cues
    Record {
        number: Option<String>,
        mode: RecordMode,
    },
    Update {
        number: Option<String>,
        mode: RecordMode,
    },
    DeleteCue {
        number: String,
    },
    EditCue {
        number: String,
        new_number: Option<String>,
        label: Option<String>,
        fade_in: Option<f64>,
        fade_out: Option<f64>,
        delay: Option<f64>,
    },
    // Afspelen
    Go,
    Back,
    Pause,
    Goto {
        number: String,
    },
    Reset,
}

/// Wat een commando heeft veranderd: daarvan krijgen de schermen een nieuwe versie.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub show: bool,
    pub programmer: bool,
    pub playback: bool,
}

const SHOW: Changed = Changed { show: true, programmer: true, playback: true };
const PROG: Changed = Changed { show: false, programmer: true, playback: false };
const PLAY: Changed = Changed { show: false, programmer: false, playback: true };

/// De show met opslag.
#[derive(Clone)]
pub struct ShowControl {
    pub core: SharedCore,
    pub path: Option<PathBuf>,
    pub universes: u16,
}

pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Sterklicht").join("show.json"))
}

/// Opent de laatste show (of een nieuwe). Geeft ook een eventuele waarschuwing.
pub fn load(path: Option<&PathBuf>) -> (Show, Option<String>) {
    let Some(path) = path else { return (Show::default(), None) };
    if !path.exists() {
        return (Show::default(), None);
    }
    match load_with_backup(path) {
        Ok((s, warning)) => (s, warning),
        Err(e) => {
            let msg = format!("Show kon niet worden geopend ({e}); een nieuwe show is gestart");
            // De kapotte show bewaren, zodat hij niet wordt overschreven.
            let _ = std::fs::copy(path, path.with_extension("json.kapot"));
            (Show::default(), Some(msg))
        }
    }
}

fn number(s: &str) -> Result<CueNumber, String> {
    s.parse()
}

impl ShowControl {
    pub fn new(show: Show, path: Option<PathBuf>, universes: u16) -> Self {
        Self { core: Arc::new(Mutex::new(Core::new(show))), path, universes }
    }

    pub fn lock(&self) -> MutexGuard<'_, Core> {
        lock(&self.core)
    }

    fn save(&self, core: &mut Core) {
        core.show.active_cue = core.playback.status(&core.show, Instant::now()).current;
        if let Some(path) = &self.path {
            if let Err(e) = core.show.save(path) {
                log::warn!("Show niet opgeslagen: {e}");
                core.message = Some(format!("Let op: show niet opgeslagen ({e})"));
            }
        }
    }

    /// Voert een commando uit.
    pub fn apply(&self, cmd: ShowCmd) -> Result<Changed, String> {
        let mut guard = self.lock();
        let core = &mut *guard;
        let now = Instant::now();
        let changed = self.run(core, cmd, now)?;
        if changed.show {
            core.rev += 1;
            let current = core.show.active_cue;
            core.playback.follow(&core.show, current);
        }
        if changed.show || changed.playback {
            self.save(core);
        }
        Ok(changed)
    }

    fn run(&self, core: &mut Core, cmd: ShowCmd, now: Instant) -> Result<Changed, String> {
        let universes = self.universes;
        let Core { show, rev, programmer, playback, message } = core;
        // Bij een showwijziging: huidige cue onthouden op nummer.
        show.active_cue = playback.status(show, now).current;
        Ok(match cmd {
            ShowCmd::NewShow => {
                *show = Show::default();
                programmer.clear();
                *playback = Playback::default();
                SHOW
            }
            ShowCmd::OpenShow { text } => {
                let new = Show::from_json(&text)?;
                *show = new;
                programmer.clear();
                *playback = Playback::default();
                if let Some(n) = show.active_cue {
                    let _ = playback.goto(show, *rev + 1, now, n, true);
                }
                SHOW
            }
            ShowCmd::Rename { name } => {
                show.name = name.trim().to_string();
                SHOW
            }
            ShowCmd::ImportOfl { filename, text } => {
                let key = filename.trim_end_matches(".json").replace('\\', "/");
                let key = key.rsplit('/').next().unwrap_or("").to_string();
                let t = ofl::parse(&text, &format!("ofl/{key}"))?;
                let name = t.name.clone();
                show.patch.add_type(t)?;
                *message = Some(format!("Profiel \"{name}\" toegevoegd"));
                SHOW
            }
            ShowCmd::RemoveType { key } => {
                show.patch.remove_type(&key)?;
                SHOW
            }
            ShowCmd::PatchAdd { fixture, count } => {
                if count > 512 {
                    return Err("maximaal 512 armaturen tegelijk".into());
                }
                show.patch.add_many(fixture, count, universes)?;
                SHOW
            }
            ShowCmd::PatchUpdate { number, fixture } => {
                let renumber = fixture.number != number;
                show.patch.update(number, fixture.clone(), universes)?;
                if renumber {
                    rename_fixture(show, programmer, number, fixture.number);
                }
                SHOW
            }
            ShowCmd::PatchRemove { numbers } => {
                for n in &numbers {
                    show.patch.remove(*n);
                }
                programmer.selection.retain(|f| !numbers.contains(f));
                programmer.values.retain(|f, _| !numbers.contains(f));
                SHOW
            }
            ShowCmd::Select { fixtures } => {
                programmer.select(show, &fixtures);
                PROG
            }
            ShowCmd::Toggle { fixture } => {
                programmer.toggle(show, fixture);
                PROG
            }
            ShowCmd::Command { text } => {
                *message = Some(programmer.run(show, &text)?);
                PROG
            }
            ShowCmd::Set { attr, value } => {
                if programmer.selection.is_empty() {
                    return Err("selecteer eerst armaturen".into());
                }
                if programmer.set(show, &attr, Value::Raw(value)) == 0 {
                    return Err(format!("de selectie heeft geen {}", attr.label().to_lowercase()));
                }
                PROG
            }
            ShowCmd::SetOne { fixture, attr, value } => {
                if !programmer.set_one(show, fixture, &attr, Value::Raw(value)) {
                    return Err(format!(
                        "armatuur {fixture} heeft geen {}",
                        attr.label().to_lowercase()
                    ));
                }
                PROG
            }
            ShowCmd::Release { attr } => {
                programmer.release(attr.as_ref());
                PROG
            }
            ShowCmd::Clear => {
                programmer.clear();
                *message = Some("Programmer leeg".into());
                PROG
            }
            ShowCmd::Home => {
                programmer.home(show);
                PROG
            }
            ShowCmd::StoreGroup { id, name } => {
                let id = id.unwrap_or_else(|| show.palettes.next_group_id());
                show.palettes.store_group(id, name, programmer.selection.clone())?;
                *message = Some(format!("Groep {id} opgeslagen"));
                SHOW
            }
            ShowCmd::SelectGroup { id } => {
                let g =
                    show.palettes.group(id).ok_or_else(|| format!("groep {id} bestaat niet"))?;
                let list = g.fixtures.clone();
                programmer.select(show, &list);
                PROG
            }
            ShowCmd::DeleteGroup { id } => {
                show.palettes.groups.retain(|g| g.id != id);
                SHOW
            }
            ShowCmd::StorePreset { id, name, kind, merge } => {
                let id = id.unwrap_or_else(|| show.palettes.next_preset_id());
                let levels = programmer.levels_for(show, kind);
                show.palettes.store_preset(id, name, kind, levels, merge)?;
                *message = Some(format!("{}-preset {id} opgeslagen", kind.label()));
                SHOW
            }
            ShowCmd::ApplyPreset { id } => {
                if programmer.selection.is_empty() {
                    return Err("selecteer eerst armaturen".into());
                }
                programmer.apply_preset(show, id)?;
                PROG
            }
            ShowCmd::DeletePreset { id } => {
                if let Some(n) = show.cues.uses_preset(id) {
                    return Err(format!("preset {id} wordt nog gebruikt in cue {n}"));
                }
                if show.palettes.preset_used_in(id, &programmer.values) {
                    return Err(format!("preset {id} staat nog in de programmer"));
                }
                show.palettes.presets.retain(|p| p.id != id);
                SHOW
            }
            ShowCmd::Record { number, mode } => {
                if programmer.is_empty() {
                    return Err("de programmer is leeg; zet eerst iets klaar".into());
                }
                let current = playback.status(show, now).current;
                let n = match number.filter(|s| !s.trim().is_empty()) {
                    Some(s) => self::number(&s)?,
                    None => show.cues.number_after(current),
                };
                let values = std::mem::take(&mut programmer.values);
                let defaults = defaults(show);
                let result = show
                    .cues
                    .record(n, values.clone(), mode, &|f, a| default_from(&defaults, f, a));
                if let Err(e) = result {
                    programmer.values = values;
                    return Err(e);
                }
                // Direct naar de nieuwe cue, zodat het toneel er hetzelfde uitziet.
                show.active_cue = Some(n);
                *message = Some(format!("Cue {n} opgeslagen"));
                SHOW
            }
            ShowCmd::Update { number, mode } => {
                if programmer.is_empty() {
                    return Err("de programmer is leeg; er is niets om bij te werken".into());
                }
                let n = match number.filter(|s| !s.trim().is_empty()) {
                    Some(s) => self::number(&s)?,
                    None => playback
                        .status(show, now)
                        .current
                        .ok_or("er is geen cue actief om bij te werken")?,
                };
                let values = std::mem::take(&mut programmer.values);
                let defaults = defaults(show);
                let result = show
                    .cues
                    .update(n, values.clone(), mode, &|f, a| default_from(&defaults, f, a));
                if let Err(e) = result {
                    programmer.values = values;
                    return Err(e);
                }
                *message = Some(format!("Cue {n} bijgewerkt"));
                SHOW
            }
            ShowCmd::DeleteCue { number } => {
                let n = self::number(&number)?;
                show.cues.delete(n)?;
                if show.active_cue == Some(n) {
                    show.active_cue = None;
                }
                SHOW
            }
            ShowCmd::EditCue { number, new_number, label, fade_in, fade_out, delay } => {
                let n = self::number(&number)?;
                let new = new_number.as_deref().map(self::number).transpose()?;
                show.cues.edit(n, new, label, (fade_in, fade_out, delay))?;
                if show.active_cue == Some(n) {
                    show.active_cue = new.or(Some(n));
                }
                SHOW
            }
            ShowCmd::Go => {
                playback.go(show, *rev, now)?;
                PLAY
            }
            ShowCmd::Back => {
                playback.back(show, *rev, now)?;
                PLAY
            }
            ShowCmd::Pause => {
                if !playback.pause(now) {
                    return Err("er loopt geen fade".into());
                }
                PLAY
            }
            ShowCmd::Goto { number } => {
                playback.goto(show, *rev, now, self::number(&number)?, false)?;
                PLAY
            }
            ShowCmd::Reset => {
                playback.reset(show, *rev, now, 2.0);
                PLAY
            }
        })
    }

    // --- Berichten voor de schermen -----------------------------------------

    pub fn data(&self) -> ShowData {
        let core = self.lock();
        show_data(&core.show)
    }

    pub fn programmer(&self) -> ProgrammerData {
        let mut core = self.lock();
        let message = core.message.take();
        ProgrammerData {
            selection: core.programmer.selection.clone(),
            values: core.programmer.values.clone(),
            message,
        }
    }

    pub fn playback(&self) -> PlaybackStatus {
        let core = self.lock();
        core.playback.status(&core.show, Instant::now())
    }

    /// Huidige uitvoer per armatuur (voor de tegels op het scherm).
    pub fn output(&self) -> Levels {
        self.lock().levels(Instant::now())
    }
}

type Defaults = BTreeMap<u32, BTreeMap<Attribute, u16>>;

fn defaults(show: &Show) -> Defaults {
    show.patch
        .resolved()
        .map(|r| {
            let m: BTreeMap<Attribute, u16> =
                r.mode.controls().into_iter().map(|a| (a.clone(), r.mode.default_of(&a))).collect();
            (r.fixture.number, m)
        })
        .collect()
}

fn default_from(d: &Defaults, f: u32, a: &Attribute) -> u16 {
    d.get(&f).and_then(|m| m.get(a)).copied().unwrap_or(0)
}

/// Een armatuur krijgt een ander nummer: overal meenemen.
fn rename_fixture(show: &mut Show, programmer: &mut Programmer, from: u32, to: u32) {
    let move_key = |v: &mut Values| {
        if let Some(x) = v.remove(&from) {
            v.insert(to, x);
        }
    };
    for c in &mut show.cues.cues {
        move_key(&mut c.values);
    }
    for p in &mut show.palettes.presets {
        if let Some(x) = p.values.remove(&from) {
            p.values.insert(to, x);
        }
    }
    for g in &mut show.palettes.groups {
        for f in &mut g.fixtures {
            if *f == from {
                *f = to;
            }
        }
    }
    move_key(&mut programmer.values);
    for f in &mut programmer.selection {
        if *f == from {
            *f = to;
        }
    }
}

// --- Gegevens voor de schermen ---------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct ControlInfo {
    pub attr: Attribute,
    pub label: String,
    pub group: Group,
    pub fine: bool,
    pub default: u16,
    pub ranges: Vec<Range>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModeInfo {
    pub name: String,
    pub footprint: u16,
    pub channels: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypeInfo {
    pub key: String,
    pub manufacturer: String,
    pub name: String,
    pub moving_head: bool,
    pub builtin: bool,
    pub modes: Vec<ModeInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FixtureInfo {
    #[serde(flatten)]
    pub fixture: PatchedFixture,
    pub type_name: String,
    pub footprint: u16,
    pub moving_head: bool,
    pub controls: Vec<ControlInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CueInfo {
    pub number: CueNumber,
    pub label: String,
    pub fade_in: f64,
    pub fade_out: f64,
    pub delay: f64,
    pub changes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetInfo {
    pub id: u32,
    pub name: String,
    pub kind: PresetKind,
    pub fixtures: Vec<u32>,
    /// Kleur om op de knop te tonen (alleen bij kleurpresets), als "#rrggbb".
    pub swatch: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShowData {
    pub name: String,
    pub types: Vec<TypeInfo>,
    pub fixtures: Vec<FixtureInfo>,
    pub groups: Vec<sterklicht_show::FixtureGroup>,
    pub presets: Vec<PresetInfo>,
    pub cues: Vec<CueInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgrammerData {
    pub selection: Vec<u32>,
    pub values: Values,
    pub message: Option<String>,
}

fn swatch(values: &Levels) -> Option<String> {
    let attrs = values.values().next()?;
    let get = |a: Attribute| attrs.get(&a).map(|v| (*v >> 8) as f64);
    let (r, g, b) = (get(Attribute::Red), get(Attribute::Green), get(Attribute::Blue));
    let (c, m, y) = (get(Attribute::Cyan), get(Attribute::Magenta), get(Attribute::Yellow));
    let w = get(Attribute::White).unwrap_or(0.0);
    let (r, g, b) = if r.is_some() || g.is_some() || b.is_some() {
        (r.unwrap_or(0.0), g.unwrap_or(0.0), b.unwrap_or(0.0))
    } else if c.is_some() || m.is_some() || y.is_some() {
        (255.0 - c.unwrap_or(0.0), 255.0 - m.unwrap_or(0.0), 255.0 - y.unwrap_or(0.0))
    } else if w > 0.0 {
        (w, w, w)
    } else {
        return None;
    };
    let mix = |x: f64| (x + w * 0.5).min(255.0) as u8;
    Some(format!("#{:02x}{:02x}{:02x}", mix(r), mix(g), mix(b)))
}

pub fn show_data(show: &Show) -> ShowData {
    let types = show
        .patch
        .types
        .iter()
        .map(|t| TypeInfo {
            key: t.key.clone(),
            manufacturer: t.manufacturer.clone(),
            name: t.name.clone(),
            moving_head: t.is_moving_head(),
            builtin: t.key.starts_with("sterklicht/"),
            modes: t
                .modes
                .iter()
                .map(|m| ModeInfo {
                    name: m.name.clone(),
                    footprint: m.footprint(),
                    channels: m.channels.iter().map(|c| c.name.clone()).collect(),
                })
                .collect(),
        })
        .collect();
    let fixtures = show
        .patch
        .resolved()
        .map(|r| FixtureInfo {
            fixture: r.fixture.clone(),
            type_name: r.kind.name.clone(),
            footprint: r.mode.footprint(),
            moving_head: r.kind.is_moving_head(),
            controls: r
                .mode
                .controls()
                .into_iter()
                .map(|a| ControlInfo {
                    label: a.label(),
                    group: a.group(),
                    fine: r.mode.is_16bit(&a),
                    default: r.mode.default_of(&a),
                    ranges: r.mode.ranges_of(&a).to_vec(),
                    attr: a,
                })
                .collect(),
        })
        .collect();
    let presets = show
        .palettes
        .presets
        .iter()
        .map(|p| PresetInfo {
            id: p.id,
            name: p.name.clone(),
            kind: p.kind,
            fixtures: p.values.keys().copied().collect(),
            swatch: if p.kind == PresetKind::Color { swatch(&p.values) } else { None },
        })
        .collect();
    let cues = show
        .cues
        .cues
        .iter()
        .map(|c| CueInfo {
            number: c.number,
            label: c.label.clone(),
            fade_in: c.fade_in,
            fade_out: c.fade_out,
            delay: c.delay,
            changes: sterklicht_show::values::count(&c.values),
        })
        .collect();
    ShowData {
        name: show.name.clone(),
        types,
        fixtures,
        groups: show.palettes.groups.clone(),
        presets,
        cues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> ShowControl {
        ShowControl::new(Show::default(), None, 2)
    }

    fn cmd(json: &str) -> ShowCmd {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn van_patch_tot_cue() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 2 @ 50"}"#)).unwrap();
        assert!(c.programmer().message.unwrap().contains("50%"));
        // Uitvoer: 1 en 2 op 50%.
        let mut frames = vec![(1u16, [0u8; CHANNELS]), (2u16, [0u8; CHANNELS])];
        ShowRenderer(c.core.clone()).render(Instant::now(), &mut frames);
        assert_eq!(&frames[0].1[..3], &[128, 128, 0]);
        // Opnemen als cue 1: programmer leeg, licht blijft gelijk.
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        assert!(c.lock().programmer.is_empty());
        assert_eq!(c.playback().current, Some("1".parse().unwrap()));
        let mut frames = vec![(1u16, [0u8; CHANNELS])];
        ShowRenderer(c.core.clone()).render(Instant::now(), &mut frames);
        assert_eq!(frames[0].1[0], 128);
        // Cue 2 maken en terug naar het begin.
        c.apply(cmd(r#"{"op":"command","text":"3 @ vol"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        let data = c.data();
        assert_eq!(data.cues.len(), 2);
        assert_eq!(data.cues[1].number.to_string(), "2");
        assert!(c.apply(cmd(r#"{"op":"go"}"#)).unwrap_err().contains("laatste"));
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        assert_eq!(c.playback().current, Some("1".parse().unwrap()));
    }

    #[test]
    fn fouten_laten_de_programmer_heel() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":"5","mode":"track"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 20"}"#)).unwrap();
        let e = c.apply(cmd(r#"{"op":"record","number":"5","mode":"track"}"#)).unwrap_err();
        assert!(e.contains("bestaat al"));
        assert!(!c.lock().programmer.is_empty(), "waarden niet kwijt na een fout");
        assert!(c.apply(cmd(r#"{"op":"record","number":"x","mode":"track"}"#)).is_err());
    }

    #[test]
    fn hernummeren_neemt_cues_mee() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"patch_update","number":1,"fixture":{"number":7,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        assert!(c.lock().show.cues.cues[0].values.contains_key(&7));
    }

    #[test]
    fn opslaan_en_verder_na_herstart() {
        let dir = std::env::temp_dir().join(format!("sterklicht-app-show-{}", std::process::id()));
        let path = dir.join("show.json");
        let _ = std::fs::remove_dir_all(&dir);
        let c = ShowControl::new(Show::default(), Some(path.clone()), 1);
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 80"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        // "Herstart"
        let (show, warning) = load(Some(&path));
        assert!(warning.is_none());
        let c2 = ShowControl::new(show, Some(path), 1);
        assert_eq!(c2.playback().current, Some("1".parse().unwrap()));
        assert_eq!(c2.data().cues.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kleurvlakje_voor_presets() {
        let mut l = Levels::new();
        l.entry(1).or_default().insert(Attribute::Red, u16::MAX);
        l.entry(1).or_default().insert(Attribute::Blue, 0);
        assert_eq!(swatch(&l).unwrap(), "#ff0000");
    }
}
