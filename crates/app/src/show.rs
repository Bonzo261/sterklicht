//! De show in het programma: patch, programmer, cuelijst en afspelen.
//!
//! Alles staat in één [`Core`] achter een slot. De uitvoer-thread leest hem 44
//! keer per seconde via [`ShowRenderer`]; de schermen sturen er commando's
//! naartoe via de WebSocket ([`ShowCmd`]). Na elke wijziging wordt de show
//! automatisch opgeslagen, zodat er na een crash of herstart niets kwijt is.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use crate::macros::{self, Fade, Fader, Runner};
use crate::music::BeatClock;
use crate::smoke::{self, Smoke, SmokeStatus};
use serde::{Deserialize, Serialize};
use sterklicht_core::{Renderer, SharedState, CHANNELS};
use sterklicht_show::effect::{self, Effect};
use sterklicht_show::file::load_with_backup;
use sterklicht_show::master::{
    apply_fader, apply_group_masters, apply_master, apply_submasters, scale_direct,
};
use sterklicht_show::render::{combine, render};
use sterklicht_show::scene::apply_scenes;
use sterklicht_show::smoke::{Burst, CueSmoke, SmokeSettings, Timer};
use sterklicht_show::values::has_pixels;
use sterklicht_show::{
    file::{Screen, TABS},
    media, mvr, ofl, park, Attribute, CueNumber, Group, Levels, ListPlayback, Macro, MacroAction,
    MacroStep, PatchedFixture, Playback, PlaybackStatus, Pool, PresetKind, Programmer, Range,
    RecordMode, Show, Value, Values, FULL,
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
    /// Stand van de submasterfaders (0..=65535). Begint altijd op 0.
    pub sub_levels: BTreeMap<u32, u16>,
    pub grandmaster: u16,
    pub blackout: bool,
    /// Stellen: lampen vol aan om te richten, los van de show.
    pub check: Check,
    /// Blind: de programmer komt niet op het toneel (wel op de schermen).
    pub blind: bool,
    /// Lopende effecten (uit de programmer).
    pub effects: Effects,
    /// Effecten uit de cuelijst, en voor welke stand (show-versie, cue) ze gelden.
    pub cue_fx: Effects,
    cue_fx_for: Option<(u64, Option<usize>)>,
    /// Effecten op submasters.
    pub sub_fx: Effects,
    /// Rook en haze (na grandmaster en blackout).
    pub smoke: Smoke,
    /// Snelheid van alle effecten (1 = zoals ingesteld).
    pub fx_speed: f64,
    /// Snelheid van de effecten per submaster.
    pub sub_speed: BTreeMap<u32, f64>,
    /// Afspelen van de cuelijst-faders.
    pub sub_play: BTreeMap<u32, ListPlayback>,
    /// Stand van de scèneknoppen.
    scenes: SceneState,
    /// De eigen tijdcodeklok.
    pub clock: crate::timecode::Clock,
    /// De maat van de muziek.
    pub beat: BeatClock,
    /// Lopende macro's.
    pub macros: Runner,
    /// Ongedaan maken en opnieuw doen.
    pub history: History,
    /// Uitgezocht per effect: uit de cuelijst, van submasters en uit de programmer.
    fx_cache: (effect::Cache, effect::Cache, effect::Cache),
    /// Wat het laatst naar buiten ging, voor de schermen.
    last: Option<(Instant, Arc<Levels>)>,
}

/// Hoeveel stappen terug er bewaard blijven.
const UNDO_MAX: usize = 50;
/// Dezelfde soort wijziging binnen deze tijd telt als één stap (slepen aan een schuif).
const UNDO_MERGE: Duration = Duration::from_millis(2000);

/// Eén stap terug: de show, de programmer en zijn effecten van vóór een commando.
#[derive(Clone)]
pub struct UndoStep {
    pub label: String,
    show: Show,
    programmer: Programmer,
    effects: Effects,
}

/// Ongedaan maken (Oops) en opnieuw doen.
#[derive(Default)]
pub struct History {
    undo: Vec<UndoStep>,
    redo: Vec<UndoStep>,
    /// De laatste reeks die samengevoegd mag worden, en wanneer.
    last: Option<(String, Instant)>,
}

impl History {
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }
    fn merges(&self, key: &Option<String>, now: Instant) -> bool {
        match (key, &self.last) {
            (Some(k), Some((l, t))) => k == l && now.saturating_duration_since(*t) < UNDO_MERGE,
            _ => false,
        }
    }
    fn push(&mut self, step: UndoStep) {
        self.undo.push(step);
        if self.undo.len() > UNDO_MAX {
            self.undo.remove(0);
        }
    }
}

/// Welke commando's je ongedaan kunt maken: een naam voor de knop, en een
/// sleutel als opvolgende commando's van dezelfde soort samen één stap zijn.
/// Afspelen, masters, Stellen en rook horen er niet bij.
fn undo_info(cmd: &ShowCmd) -> Option<(String, Option<String>)> {
    use ShowCmd::*;
    let (label, key): (&str, Option<String>) = match cmd {
        NewShow => (tr("nieuwe show", "new show"), None),
        OpenShow { .. } => (tr("show openen", "open show"), None),
        RestoreBackup { .. } => (tr("back-up terugzetten", "restore backup"), None),
        Rename { .. } => (tr("naam van de show", "name of the show"), Some("rename".into())),
        MediaAdd { .. } => (tr("beeld toevoegen", "add image"), None),
        MediaRemove { .. } => (tr("beeld verwijderen", "delete image"), None),
        EffectMedia { .. } => (tr("effect starten", "start effect"), None),
        ImportPlan { .. } => (tr("lichtplan inlezen", "import lighting plan"), None),
        ImportOfl { .. } | AddLibraryType { .. } => (tr("profiel toevoegen", "add profile"), None),
        RemoveType { .. } => (tr("profiel verwijderen", "delete profile"), None),
        SaveType { .. } => (tr("profiel bewaren", "save profile"), None),
        PatchAdd { .. } => (tr("patchen", "patch"), None),
        PatchUpdate { .. } => (tr("patch wijzigen", "edit patch"), None),
        PatchRemove { .. } => (tr("uit de patch halen", "remove from patch"), None),
        PatchOptions { .. } => (tr("omkeren en grenzen", "invert and limits"), None),
        PatchSwap { .. } => (tr("armatuur wisselen", "swap fixture"), None),
        StageSize { .. } => (tr("toneelmaat", "stage size"), Some("stage".into())),
        RigAdd { .. } => (tr("ophangpunt toevoegen", "add hanging position"), None),
        RigUpdate { position } => (
            tr("ophangpunt verplaatsen", "move hanging position"),
            Some(format!("rig:{}", position.id)),
        ),
        RigRemove { .. } => (tr("ophangpunt verwijderen", "delete hanging position"), None),
        DecorAdd { .. } => (tr("decor toevoegen", "add scenery"), None),
        DecorUpdate { decor } => {
            (tr("decor wijzigen", "edit scenery"), Some(format!("decor:{}", decor.id)))
        }
        DecorRemove { .. } => (tr("decor verwijderen", "delete scenery"), None),
        Place { fixture, .. } => {
            (tr("lamp verplaatsen", "move fixture"), Some(format!("place:{fixture}")))
        }
        PlaceMany { .. } => (tr("lampen verplaatsen", "move fixtures"), Some("placemany".into())),
        Unplace { .. } => (tr("lampen van het toneel halen", "remove fixtures from stage"), None),
        Select { .. } | Toggle { .. } | SelectGroup { .. } => {
            (tr("selectie", "selection"), Some("select".into()))
        }
        SelectPixels { .. } => (tr("pixels kiezen", "choose pixels"), Some("select".into())),
        AddStrip { .. } => (tr("ledstrip maken", "create LED strip"), None),
        Command { .. } => (tr("commando", "command"), None),
        Set { attr, .. } => (tr("waarde", "value"), Some(format!("set:{}", attr.key()))),
        SetOne { fixture, attr, .. } => {
            (tr("waarde", "value"), Some(format!("one:{fixture}:{}", attr.key())))
        }
        Aim { .. } => (tr("richten", "aim"), Some("aim".into())),
        Release { .. } => (tr("loslaten", "release"), None),
        Park { on: true, .. } => (tr("parkeren", "park"), None),
        Park { .. } => (tr("losmaken", "unpark"), None),
        MoveInBlack { .. } => ("move in black", Some("mib".into())),
        Step { .. } => (tr("volgende lamp", "next fixture"), Some("select".into())),
        Fan { attr, .. } => ("fan", Some(format!("fan:{}", attr.key()))),
        Clear => ("clear", None),
        Home => ("home", None),
        StoreGroup { .. } => (tr("groep opslaan", "store group"), None),
        DeleteGroup { .. } => (tr("groep verwijderen", "delete group"), None),
        StorePreset { .. } => (tr("preset opslaan", "store preset"), None),
        PoolMove { .. } => (tr("verplaatsen in raster", "move in grid"), None),
        PoolRename { .. } => (tr("naam wijzigen", "rename"), None),
        ApplyPreset { .. } => (tr("preset toepassen", "apply preset"), None),
        DeletePreset { .. } => (tr("preset verwijderen", "delete preset"), None),
        Record { .. } => (tr("cue opnemen", "record cue"), None),
        Update { .. } => (tr("cue bijwerken", "update cue"), None),
        DeleteCue { .. } => (tr("cue verwijderen", "delete cue"), None),
        CopyCue { .. } => (tr("cue kopiëren", "copy cue"), None),
        EditCue { .. } => (tr("cue wijzigen", "edit cue"), None),
        CueRemoveEffect { .. } | SubRemoveEffect { .. } => {
            (tr("effect weghalen", "remove effect"), None)
        }
        StoreSub { .. } => (tr("submaster opslaan", "store submaster"), None),
        DeleteSub { .. } => (tr("submaster verwijderen", "delete submaster"), None),
        SubList { .. } => (tr("cuelijst-fader maken", "create cue list fader"), None),
        SubGroup { .. } => (tr("groepsmaster maken", "create group master"), None),
        SubRecord { .. } => (tr("cue opnemen op fader", "record cue on fader"), None),
        SubCueDelete { .. } => (tr("cue van fader verwijderen", "delete cue from fader"), None),
        SubCueEdit { .. } => (tr("cue van fader wijzigen", "edit cue on fader"), None),
        TapeStore { .. } => (tr("tape plakken", "stick tape"), None),
        TapeRemove { .. } => (tr("tape lostrekken", "pull off tape"), None),
        ScenesStore { .. } => (tr("scèneknoppen wijzigen", "edit scene buttons"), None),
        Screens { .. } => (tr("schermindeling", "screen layout"), None),
        EffectStart { .. } => (tr("effect starten", "start effect"), None),
        EffectEdit { effect } => {
            (tr("effect wijzigen", "edit effect"), Some(format!("fx:{}", effect.id)))
        }
        EffectStop { .. } | EffectStopAll => (tr("effect stoppen", "stop effect"), None),
        EffectAddStep { .. } => (tr("stap toevoegen", "add step"), None),
        EffectRemoveStep { .. } => (tr("stap weghalen", "remove step"), None),
        SmokeSettings { .. } => (tr("rookinstellingen", "smoke settings"), None),
        CueSmoke { .. } => (tr("rook in cue", "smoke in cue"), None),
        MacroStore { .. } => (tr("macro bewaren", "save macro"), None),
        MacroDelete { .. } => (tr("macro verwijderen", "delete macro"), None),
        _ => return None,
    };
    Some((label.to_string(), key))
}

/// Een lopend effect met zijn eigen klok.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectRun {
    pub effect: Effect,
    /// Hoeveel rondjes al gedraaid (loopt door bij een andere snelheid).
    phase: f64,
    /// Hoe sterk het nu meedoet (0..=1).
    amount: f64,
    /// Wordt gestopt: zakt weg en verdwijnt dan.
    pub stopping: bool,
    /// Extra schaal (de stand van een submasterfader).
    scale: f64,
    /// Loopt op de maat; sinds welke tel, als hij niet op de 1 begint.
    #[serde(default)]
    synced: bool,
    #[serde(default)]
    start: Option<BeatStart>,
}

/// Een stappen-chase begint bij zijn eerste stap, ook halverwege de maat.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct BeatStart {
    at: f64,
    /// De 1 die toen gold.
    one: u64,
}

impl EffectRun {
    /// Zet het rondje op de plek die bij de maat hoort. `pos` is het aantal
    /// tellen tot nu.
    fn on_beat(&mut self, beats: f64, beat: &BeatClock, pos: f64, speed: f64) {
        // Anders dan op de maat kan niet: alleen half zo snel, dubbel, enzovoort.
        let beats = beats / speed.log2().round().exp2();
        let once = self.effect.once();
        if !self.synced {
            self.synced = true;
            let every = if once { 1.0 } else { beats };
            self.start = matches!(self.effect.kind, effect::Kind::Steps { .. }).then(|| {
                let from = pos - beat.one();
                BeatStart { at: beat.one() + (from / every).round() * every, one: beat.ones() }
            });
        }
        // Tikt iemand de 1, dan begint alles daar opnieuw.
        let start = self.start.filter(|s| once || s.one == beat.ones());
        let from = start.map_or(beat.one(), |s| s.at);
        self.phase = (pos - from) / beats + self.effect.beat_offset();
    }
}

/// Alle lopende effecten.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Effects {
    pub runs: Vec<EffectRun>,
    #[serde(with = "sterklicht_show::ago::option")]
    last: Option<Instant>,
}

impl Effects {
    /// Een nieuw effect met een id boven `min_id` (de ids in de show) en boven
    /// de lopende effecten, zodat opnemen in een cue nooit een ander effect raakt.
    pub fn start(&mut self, mut effect: Effect, min_id: u32) -> u32 {
        effect.id = self.runs.iter().map(|r| r.effect.id + 1).max().unwrap_or(1).max(min_id);
        effect.clamp();
        let id = effect.id;
        self.push(effect, false);
        id
    }

    fn push(&mut self, effect: Effect, instant: bool) {
        let amount = if instant || effect.fade <= 0.0 { 1.0 } else { 0.0 };
        self.runs.push(EffectRun {
            effect,
            phase: 0.0,
            amount,
            stopping: false,
            scale: 1.0,
            synced: false,
            start: None,
        });
    }

    /// Laat de lopende effecten een lijst volgen (op id): nieuwe beginnen,
    /// ontbrekende stoppen, bestaande nemen de nieuwe instellingen over en
    /// lopen in hun eigen fase door. `instant`: direct vol in plaats van aanzwellen.
    pub fn follow(&mut self, wanted: &[Effect], instant: bool) {
        for r in &mut self.runs {
            if !wanted.iter().any(|e| e.id == r.effect.id) {
                r.stopping = true;
            }
        }
        for e in wanted {
            match self.runs.iter_mut().find(|r| r.effect.id == e.id) {
                Some(r) => {
                    if r.effect != *e {
                        r.effect = e.clone();
                        r.effect.clamp();
                    }
                    r.stopping = false;
                }
                None => {
                    let mut e = e.clone();
                    e.clamp();
                    self.push(e, instant);
                }
            }
        }
    }

    /// Neemt de lopende effecten van `other` over (bij opnemen in een cue), met
    /// fase en al, zodat er niets verspringt.
    fn adopt(&mut self, other: &mut Effects) {
        for r in other.runs.drain(..).filter(|r| !r.stopping) {
            self.runs.retain(|x| x.effect.id != r.effect.id);
            self.runs.push(r);
        }
    }

    /// De effecten die nu meedoen (niet aan het stoppen).
    pub fn active(&self) -> Vec<Effect> {
        self.runs.iter().filter(|r| !r.stopping).map(|r| r.effect.clone()).collect()
    }

    /// Instellingen aanpassen; de fase loopt gewoon door.
    pub fn edit(&mut self, mut effect: Effect) -> Result<(), String> {
        effect.clamp();
        let run = self
            .runs
            .iter_mut()
            .find(|r| r.effect.id == effect.id && !r.stopping)
            .ok_or(tr("dat effect loopt niet meer", "that effect is no longer running"))?;
        run.effect = effect;
        Ok(())
    }

    /// Loopt er een effect op de maat?
    pub fn on_beat(&self) -> bool {
        self.runs.iter().any(|r| r.effect.beats.is_some())
    }

    pub fn stop(&mut self, id: u32) {
        for r in self.runs.iter_mut().filter(|r| r.effect.id == id) {
            r.stopping = true;
        }
    }

    pub fn stop_all(&mut self) {
        for r in &mut self.runs {
            r.stopping = true;
        }
    }

    /// Klok vooruit: fase en aanzwellen/wegzakken. `speed` geeft per effect-id
    /// een extra snelheid (fader of draaiknop).
    fn advance(&mut self, now: Instant, beat: &BeatClock, speed: &dyn Fn(u32) -> f64) {
        let pos = beat.position(now);
        let dt = match self.last {
            Some(t) if now > t => (now - t).min(Duration::from_secs(1)).as_secs_f64(),
            Some(_) => 0.0,
            None => 0.0,
        };
        if self.last.is_none_or(|t| now > t) {
            self.last = Some(now);
        }
        for r in &mut self.runs {
            let speed = speed(r.effect.id);
            match r.effect.beats {
                Some(b) => r.on_beat(b, beat, pos, speed),
                None => {
                    r.synced = false;
                    r.phase += dt * r.effect.bpm / 60.0 * speed;
                }
            }
            let target = if r.stopping { 0.0 } else { 1.0 };
            let step = if r.effect.fade > 0.0 { dt / r.effect.fade } else { 1.0 };
            r.amount = if r.amount < target {
                (r.amount + step).min(target)
            } else {
                (r.amount - step).max(target)
            };
        }
        self.runs.retain(|r| !(r.stopping && r.amount <= 0.0));
    }

    pub fn running(&self) -> Vec<effect::Running<'_>> {
        self.runs
            .iter()
            .map(|r| effect::Running {
                effect: &r.effect,
                phase: r.phase,
                amount: r.amount * r.scale,
            })
            .collect()
    }
}

/// Hoe de scèneknoppen er nu voor staan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneState {
    /// Eén tegelijk, of samen.
    single: bool,
    /// Submasters op volgorde van aanzetten; de laatste bepaalt de kleur.
    order: Vec<u32>,
}

impl SceneState {
    /// De beginstand die bij deze show hoort.
    fn follow(&mut self, show: &Show) {
        *self = SceneState { single: show.scenes.single, order: Vec::new() };
    }

    fn on_top(&mut self, sub: u32) {
        self.order.retain(|s| *s != sub);
        self.order.push(sub);
    }

    /// Plek in de volgorde; wie er niet in staat, ligt onderop.
    fn rank(&self, sub: u32) -> Option<usize> {
        self.order.iter().position(|s| *s == sub)
    }
}

/// Welke scènes aan staan, voor de knoppen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SceneInfo {
    pub single: bool,
    /// Submasters die aan staan of inlopen.
    pub on: Vec<u32>,
}

/// De stand van het afspelen en de bediening, zonder de show zelf: alles wat
/// een reservecomputer nodig heeft om op dit punt verder te gaan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    programmer: Programmer,
    playback: Playback,
    sub_levels: BTreeMap<u32, u16>,
    grandmaster: u16,
    blackout: bool,
    check: Check,
    blind: bool,
    effects: Effects,
    cue_fx: Effects,
    sub_fx: Effects,
    smoke: Smoke,
    fx_speed: f64,
    sub_speed: BTreeMap<u32, f64>,
    sub_play: BTreeMap<u32, ListPlayback>,
    scenes: SceneState,
    clock: crate::timecode::Clock,
    beat: Option<BeatClock>,
    macros: Runner,
}

/// Lampen stellen (richten): de gekozen lampen vol in open wit, moving heads
/// in het midden (of waar de programmer ze heeft), en eventueel de rest uit.
/// Wordt niet bewaard en verandert niets aan cues of programmer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub fixtures: Vec<u32>,
    /// Alle andere lampen uit.
    #[serde(default)]
    pub solo: bool,
}

/// Zet de stel-laag over de uitvoer.
fn apply_check(out: &mut Levels, show: &Show, prog: &Levels, check: &Check) {
    if check.fixtures.is_empty() {
        return;
    }
    for r in show.patch.resolved() {
        let n = r.fixture.number;
        if !check.fixtures.contains(&n) {
            if check.solo {
                out.entry(n).or_default().insert(Attribute::Dimmer, 0);
            }
            continue;
        }
        let mut v: BTreeMap<Attribute, u16> = BTreeMap::new();
        for ch in r.mode.channels.iter().filter(|c| !c.fine) {
            let level = match ch.attribute.base() {
                Attribute::Red | Attribute::Green | Attribute::Blue | Attribute::White => FULL,
                Attribute::Cyan | Attribute::Magenta | Attribute::Yellow => 0,
                Attribute::Pan | Attribute::Tilt => FULL / 2 + 1,
                _ => continue,
            };
            v.insert(ch.attribute.base().clone(), level);
        }
        if let Some(p) = prog.get(&n) {
            v.extend(p.iter().map(|(a, x)| (a.clone(), *x)));
            // Ook pixels die in de programmer uit staan gaan aan.
            v.retain(|a, _| a.pixel().is_none() || a.is_color_mix());
        }
        v.insert(Attribute::Dimmer, FULL);
        // Stellen raakt rook nooit.
        if let Some(old) = out.get(&n) {
            for a in [Attribute::Fog, Attribute::Fan] {
                if let Some(x) = old.get(&a) {
                    v.insert(a, *x);
                }
            }
        }
        out.insert(n, v);
    }
}

impl Core {
    pub fn new(show: Show) -> Self {
        let mut core = Core {
            show,
            rev: 0,
            programmer: Programmer::default(),
            playback: Playback::default(),
            message: None,
            sub_levels: BTreeMap::new(),
            grandmaster: FULL,
            blackout: false,
            check: Check::default(),
            blind: false,
            effects: Effects::default(),
            cue_fx: Effects::default(),
            cue_fx_for: None,
            sub_fx: Effects::default(),
            smoke: Smoke::default(),
            fx_speed: 1.0,
            sub_speed: BTreeMap::new(),
            sub_play: BTreeMap::new(),
            scenes: SceneState::default(),
            clock: Default::default(),
            beat: BeatClock::new(Instant::now()),
            macros: Runner::default(),
            history: History::default(),
            fx_cache: Default::default(),
            last: None,
        };
        core.scenes.follow(&core.show);
        if let Some(n) = core.show.active_cue {
            let Core { show, playback, .. } = &mut core;
            if playback.goto(show, 0, Instant::now(), n, true).is_ok() {
                log::info!("Verder bij cue {n}");
            }
        }
        core
    }

    /// De stand van nu, voor een andere computer.
    pub fn live(&self, now: Instant) -> Live {
        Live {
            programmer: self.programmer.clone(),
            playback: self.playback.snapshot(),
            sub_levels: self.sub_levels.clone(),
            grandmaster: self.grandmaster,
            blackout: self.blackout,
            check: self.check.clone(),
            blind: self.blind,
            effects: self.effects.clone(),
            cue_fx: self.cue_fx.clone(),
            sub_fx: self.sub_fx.clone(),
            smoke: self.smoke.snapshot(now),
            fx_speed: self.fx_speed,
            sub_speed: self.sub_speed.clone(),
            sub_play: self.sub_play.clone(),
            scenes: self.scenes.clone(),
            clock: self.clock.snapshot(now),
            beat: Some(self.beat.snapshot(now)),
            macros: self.macros.clone(),
        }
    }

    /// Neemt de stand van een andere computer over (die dezelfde show heeft).
    fn set_live(&mut self, live: Live) {
        self.programmer = live.programmer;
        self.playback.adopt(live.playback);
        self.sub_levels = live.sub_levels;
        self.grandmaster = live.grandmaster;
        self.blackout = live.blackout;
        self.check = live.check;
        self.blind = live.blind;
        self.effects = live.effects;
        self.cue_fx = live.cue_fx;
        self.sub_fx = live.sub_fx;
        self.smoke = live.smoke;
        self.fx_speed = live.fx_speed;
        self.sub_speed = live.sub_speed;
        self.sub_play = live.sub_play;
        self.scenes = live.scenes;
        self.clock = live.clock;
        if let Some(b) = live.beat {
            self.beat.adopt(b);
        }
        self.macros = live.macros;
        self.show.active_cue = self.playback.status(&self.show, Instant::now()).current;
    }

    /// Alle waarden zoals ze nu naar buiten gaan: cuelijst, submasters,
    /// programmer, en daarna grandmaster en blackout.
    pub fn levels(&mut self, now: Instant) -> Levels {
        let Core {
            show,
            rev,
            programmer,
            playback,
            sub_levels,
            grandmaster,
            blackout,
            check,
            blind,
            effects,
            cue_fx,
            cue_fx_for,
            sub_fx,
            smoke,
            fx_speed,
            sub_speed,
            sub_play,
            beat,
            fx_cache,
            scenes,
            ..
        } = self;
        let fx_speed = *fx_speed;
        // Cues op Follow of Wait starten vanzelf.
        if playback.auto(show, *rev, now) {
            cue_smoke(show, playback, smoke, now);
        }
        let mut pb = playback.levels(show, *rev, now);
        if !smoke.armed {
            smoke::disarm(show, &mut pb);
        }
        // Effecten uit de cuelijst: alleen opnieuw opzoeken als er iets veranderd is.
        let at = (*rev, playback.current());
        if *cue_fx_for != Some(at) {
            let wanted = at.1.map(|i| show.cues.tracked_effects(i)).unwrap_or_default();
            cue_fx.follow(&wanted, false);
            *cue_fx_for = Some(at);
        }
        cue_fx.advance(now, beat, &|_| fx_speed);
        effect::apply(show, *rev, &mut fx_cache.0, &mut pb, &cue_fx.running());
        apply_submasters(
            &mut pb,
            &show.submasters,
            // Scènes komen hieronder, in de volgorde waarin ze zijn aangezet.
            &|id| match show.scenes.get(id) {
                Some(_) => 0,
                None => sub_levels.get(&id).copied().unwrap_or(0),
            },
            &show.palettes,
        );
        let mut layers = Vec::new();
        // Cuelijst-faders: hun eigen cue, met de fader als sterkte.
        let mut list_fx: BTreeMap<u32, Vec<Effect>> = BTreeMap::new();
        for s in &show.submasters.list {
            let Some(list) = &s.cues else { continue };
            let level = sub_levels.get(&s.id).copied().unwrap_or(0);
            let lp = sub_play.entry(s.id).or_default();
            lp.auto(list, &show.palettes, now);
            if level == 0 {
                continue;
            }
            let content = lp.levels(list, &show.palettes, now);
            if show.scenes.get(s.id).is_some() {
                layers.push((scenes.rank(s.id), content, level));
            } else {
                apply_fader(&mut pb, content, level);
            }
            if let Some(i) = lp.current() {
                list_fx.insert(s.id, list.tracked_effects(i));
            }
        }
        for b in &show.scenes.buttons {
            let level = sub_levels.get(&b.sub).copied().unwrap_or(0);
            let Some(s) = show.submasters.get(b.sub).filter(|s| s.cues.is_none()) else { continue };
            if level > 0 {
                layers.push((scenes.rank(s.id), show.palettes.resolve_all(&s.values), level));
            }
        }
        layers.sort_by_key(|l| l.0);
        apply_scenes(
            &mut pb,
            layers.into_iter().map(|(_, content, level)| (content, level)).collect(),
        );
        // Effecten op submasters: de fader is de sterkte.
        let mut wanted = Vec::new();
        let mut scales = BTreeMap::new();
        for s in &show.submasters.list {
            let level = sub_levels.get(&s.id).copied().unwrap_or(0);
            if level == 0 {
                continue;
            }
            for e in s.effects.iter().chain(list_fx.get(&s.id).into_iter().flatten()) {
                let mut e = e.clone();
                e.id = sub_effect_id(s.id, e.id);
                scales.insert(e.id, level as f64 / FULL as f64);
                wanted.push(e);
            }
        }
        sub_fx.follow(&wanted, true);
        for r in &mut sub_fx.runs {
            if let Some(v) = scales.get(&r.effect.id) {
                r.scale = *v;
            }
        }
        sub_fx.advance(now, beat, &|id| {
            fx_speed * sub_speed.get(&(id >> 24)).copied().unwrap_or(1.0)
        });
        effect::apply(show, *rev, &mut fx_cache.1, &mut pb, &sub_fx.running());
        let prog = show.palettes.resolve_all(&programmer.values);
        effects.advance(now, beat, &|_| fx_speed);
        // Blind: programmer, zijn effecten en highlight blijven van het toneel af.
        let mut out = if *blind { pb } else { combine(&pb, &prog) };
        if !*blind {
            effect::apply(show, *rev, &mut fx_cache.2, &mut out, &effects.running());
        }
        // Groepsmasters dimmen hun groep, ook wat uit de programmer komt.
        apply_group_masters(
            &mut out,
            &show.submasters,
            &|id| group_level(sub_levels, id),
            &show.palettes,
        );
        if programmer.highlight && !*blind {
            let hl = Check { fixtures: programmer.active(), solo: false };
            apply_check(&mut out, show, &prog, &hl);
        }
        if programmer.solo && !*blind {
            park::solo(&mut out, &programmer.active());
        }
        apply_check(&mut out, show, &prog, check);
        apply_master(&mut out, *grandmaster, *blackout);
        // Geparkeerd gaat voor alles, behalve voor de rook.
        park::apply(&mut out, &show.parked);
        smoke.apply(show, &mut out, now);
        out
    }

    /// Stand van een fader. Een groepsmaster staat vol tot je hem verschuift.
    pub fn sub_level(&self, id: u32) -> u16 {
        match self.show.submasters.get(id) {
            Some(s) if s.group.is_some() => group_level(&self.sub_levels, id),
            _ => self.sub_levels.get(&id).copied().unwrap_or(0),
        }
    }

    fn scene_info(&self) -> SceneInfo {
        let ids = self.show.scenes.buttons.iter().map(|b| b.sub);
        SceneInfo {
            single: self.scenes.single,
            on: ids.filter(|id| self.macros.heads_up(*id, &self.sub_levels)).collect(),
        }
    }

    pub fn masters(&self) -> Masters {
        let mut subs: BTreeMap<u32, u16> =
            self.sub_levels.iter().filter(|(_, v)| **v > 0).map(|(k, v)| (*k, *v)).collect();
        for s in self.show.submasters.list.iter().filter(|s| s.group.is_some()) {
            subs.insert(s.id, self.sub_level(s.id));
        }
        Masters {
            grandmaster: self.grandmaster,
            blackout: self.blackout,
            subs,
            fx_speed: self.fx_speed,
            sub_speed: self.sub_speed.clone(),
            scenes: self.scene_info(),
        }
    }
}

/// Zet een effectsnelheid, binnen ¼× tot 4×.
fn core_speed(target: &mut f64, speed: f64) {
    *target = if speed.is_finite() { speed.clamp(0.25, 4.0) } else { 1.0 };
}

/// Na GO naar een cue: de rook van die cue starten.
fn cue_smoke(show: &Show, playback: &Playback, smoke: &mut Smoke, now: Instant) {
    smoke.armed = true;
    let c = playback.current().and_then(|i| show.cues.cues.get(i)).and_then(|c| c.smoke);
    if let Some(c) = c {
        smoke.cue(&c, now);
    }
}

/// Id van een submaster-effect tijdens het spelen (uniek over alle submasters).
fn sub_effect_id(sub: u32, effect: u32) -> u32 {
    sub.wrapping_mul(1 << 24).wrapping_add(effect)
}

/// Hoogste effect-id in de show: nieuwe effecten krijgen een hoger id.
fn max_effect_id(show: &Show) -> u32 {
    show.cues.max_effect_id().max(show.submasters.max_effect_id())
}

/// Gebruikt dit effect beeld `id`?
fn shows_media(e: &Effect, id: u32) -> bool {
    matches!(e.kind, effect::Kind::Media { media, .. } if media == id)
}

/// Gebruikt een cue of fader beeld `id`?
fn media_in_show(show: &Show, id: u32) -> bool {
    let in_cues = |l: &sterklicht_show::CueList| {
        l.cues.iter().flat_map(|c| &c.effects).any(|e| shows_media(e, id))
    };
    in_cues(&show.cues)
        || show.submasters.list.iter().any(|s| {
            s.effects.iter().any(|e| shows_media(e, id)) || s.cues.as_ref().is_some_and(in_cues)
        })
}

pub type SharedCore = Arc<Mutex<Core>>;

fn lock(core: &SharedCore) -> MutexGuard<'_, Core> {
    core.lock().unwrap_or_else(|p| p.into_inner())
}

/// Laat de uitvoer-thread de armaturen in de DMX-frames zetten.
pub struct ShowRenderer {
    core: SharedCore,
    frames: SharedFrames,
    duty: Arc<Duty>,
}

/// Zo oud mag een frame zijn om op de schermen te tonen (de uitvoer rekent er
/// een kleine 44 per seconde uit).
const RECENT: Duration = Duration::from_millis(100);

/// De laatste DMX-frames zoals ze echt naar buiten gingen (voor het uitvoerscherm).
pub type SharedFrames = Arc<Mutex<Vec<(u16, [u8; CHANNELS])>>>;

impl Renderer for ShowRenderer {
    fn render(&self, now: Instant, frames: &mut [(u16, [u8; CHANNELS])]) {
        {
            let mut core = lock(&self.core);
            scale_direct(frames, core.grandmaster, core.blackout);
            let levels = core.levels(now);
            render(&core.show, &levels, frames);
            core.last = Some((now, Arc::new(levels)));
        }
        if let Ok(mut last) = self.frames.lock() {
            last.clear();
            last.extend_from_slice(frames);
        }
        self.duty.frames.fetch_add(1, Ordering::Relaxed);
    }

    fn used(&self) -> Option<Vec<u16>> {
        let core = lock(&self.core);
        let mut list: Vec<u16> = Vec::new();
        for f in &core.show.patch.fixtures {
            if !list.contains(&f.universe) {
                list.push(f.universe);
            }
        }
        list.sort_unstable();
        Some(list)
    }
}

/// Een lamp met zijn plek op het toneel.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FixtureAim {
    pub fixture: u32,
    pub pan: u16,
    pub tilt: u16,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FixturePlace {
    pub fixture: u32,
    pub place: sterklicht_show::Place,
}

/// Commando's van de schermen.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ShowCmd {
    /// Laatste wijziging terugdraaien (Oops).
    Undo,
    /// Een ongedaan gemaakte wijziging opnieuw doen.
    Redo,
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
    /// Profiel voor een ledstrip of pixelbar maken, bijv. 60 pixels "GRB".
    AddStrip {
        pixels: u16,
        order: String,
        length_cm: u16,
    },
    /// Profiel uit de ingebouwde bibliotheek (de kern vult het in, niet de schermen).
    #[serde(skip_deserializing)]
    AddLibraryType {
        fixture_type: sterklicht_show::FixtureType,
    },
    /// Een lichtplan (MVR) in de show zetten (de kern leest het bestand).
    #[serde(skip_deserializing)]
    ImportPlan {
        plan: Arc<mvr::Plan>,
        options: mvr::Options,
    },
    RemoveType {
        key: String,
    },
    /// Eigen armatuur opslaan (fixture builder). Zonder `key`: nieuw type.
    SaveType {
        key: Option<String>,
        fixture_type: sterklicht_show::FixtureType,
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
    /// Armatuur wisselen: ander type of andere modus; waarden gaan mee.
    /// Met `readdress` komen de lampen achter elkaar, vanaf het adres van de eerste.
    PatchSwap {
        fixtures: Vec<u32>,
        type_key: String,
        mode: String,
        #[serde(default)]
        readdress: bool,
    },
    /// Omkeren, wisselen en grenzen voor één of meer lampen.
    PatchOptions {
        fixtures: Vec<u32>,
        options: sterklicht_show::FixtureOptions,
    },
    // Toneel (bovenaanzicht)
    StageSize {
        width: f32,
        depth: f32,
        #[serde(default)]
        audience: Option<f32>,
        #[serde(default)]
        wings: Option<f32>,
    },
    /// Ophangpunten (trekken, bruggen, torens).
    RigAdd {
        position: sterklicht_show::RigPosition,
    },
    RigUpdate {
        position: sterklicht_show::RigPosition,
    },
    RigRemove {
        id: u32,
    },
    /// Decorstukken (blokken, zuilen, poppetjes) voor de 3D-weergave.
    DecorAdd {
        decor: sterklicht_show::Decor,
    },
    DecorUpdate {
        decor: sterklicht_show::Decor,
    },
    DecorRemove {
        id: u32,
    },
    Place {
        fixture: u32,
        place: sterklicht_show::Place,
    },
    /// Meerdere lampen tegelijk neerzetten of verplaatsen (alles of niets).
    PlaceMany {
        places: Vec<FixturePlace>,
    },
    Unplace {
        fixtures: Vec<u32>,
    },
    // Programmer
    Select {
        fixtures: Vec<u32>,
    },
    Toggle {
        fixture: u32,
    },
    /// Alleen deze pixels (vanaf 1) van de selectie; leeg = de hele lamp.
    SelectPixels {
        pixels: Vec<u16>,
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
    /// Moving heads richten (3D-weergave): pan en tilt per lamp, alles of niets.
    Aim {
        aims: Vec<FixtureAim>,
    },
    Release {
        attr: Option<Attribute>,
    },
    /// Volgende (1) of vorige (-1) lamp uit de selectie; 0 = weer allemaal.
    Step {
        dir: i32,
    },
    /// Blind aan, uit of (zonder `on`) omzetten.
    Blind {
        #[serde(default)]
        on: Option<bool>,
    },
    /// Highlight aan, uit of (zonder `on`) omzetten.
    Highlight {
        #[serde(default)]
        on: Option<bool>,
    },
    /// Solo aan, uit of (zonder `on`) omzetten.
    Solo {
        #[serde(default)]
        on: Option<bool>,
    },
    /// Lampen vastzetten zoals ze nu op het toneel staan, of weer losmaken.
    Park {
        fixtures: Vec<u32>,
        on: bool,
    },
    /// Fan: een attribuut uitgespreid over de lampen, van `from` tot `to`.
    Fan {
        attr: Attribute,
        from: u16,
        to: u16,
    },
    Clear,
    Home,
    // Groepen en presets
    StoreGroup {
        id: Option<u32>,
        name: String,
        /// Plek in het raster op Presets, als hij nieuw is.
        #[serde(default)]
        place: Option<u32>,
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
        #[serde(default)]
        place: Option<u32>,
    },
    /// Verplaatsen in een raster op Presets; op een bezette plek wisselen ze.
    PoolMove {
        pool: Pool,
        from: u32,
        to: u32,
    },
    /// Groep, preset of macro een andere naam geven.
    PoolRename {
        pool: Pool,
        id: u32,
        name: String,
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
    /// Cue kopiëren naar een nieuwe cue (zonder nummer: achteraan).
    CopyCue {
        number: String,
        #[serde(default)]
        new_number: Option<String>,
    },
    EditCue {
        number: String,
        new_number: Option<String>,
        label: Option<String>,
        fade_in: Option<f64>,
        fade_out: Option<f64>,
        delay: Option<f64>,
        /// Stopt deze cue de effecten van eerdere cues?
        #[serde(default)]
        effects_off: Option<bool>,
        /// Met GO, of vanzelf na de vorige cue.
        #[serde(default)]
        trigger: Option<sterklicht_show::Trigger>,
        /// Eigen tijden voor kleur, positie en beam.
        #[serde(default)]
        times: Option<sterklicht_show::GroupTimes>,
        /// Part cues: lampen met eigen tijden.
        #[serde(default)]
        parts: Option<Vec<sterklicht_show::Part>>,
        /// Scènekop boven deze cue (leeg = geen).
        #[serde(default)]
        scene: Option<String>,
        /// Notitie voor de operator.
        #[serde(default)]
        note: Option<String>,
    },
    /// Haalt een effect uit een cue.
    CueRemoveEffect {
        number: String,
        id: u32,
    },
    /// Haalt een effect van een submaster.
    SubRemoveEffect {
        id: u32,
        effect: u32,
    },
    // Submasters en masters
    StoreSub {
        id: Option<u32>,
        name: String,
        merge: bool,
    },
    DeleteSub {
        id: u32,
    },
    /// Maakt een groepsmaster.
    SubGroup {
        id: Option<u32>,
        group: u32,
        #[serde(default)]
        name: String,
    },
    /// Plakt of wijzigt een stuk virtuele tape onder de faders.
    TapeStore {
        tape: sterklicht_show::Tape,
    },
    /// Trekt het stuk tape los dat op fader `from` begint.
    TapeRemove {
        from: u32,
    },
    /// Bewaart welke submasters een scèneknop zijn, op volgorde.
    ScenesStore {
        scenes: sterklicht_show::Scenes,
    },
    /// Tik op een scèneknop: aan, of uit als hij al aan stond.
    SceneTap {
        sub: u32,
    },
    /// Eén tegelijk (`true`) of samen.
    SceneMode {
        single: bool,
    },
    /// Alle scènes laten uitlopen.
    ScenesOff,
    /// Maakt een lege cuelijst-fader.
    SubList {
        id: Option<u32>,
        #[serde(default)]
        name: String,
    },
    /// Neemt de programmer op als cue in de lijst van fader `id`.
    SubRecord {
        id: u32,
        #[serde(default)]
        number: Option<String>,
        #[serde(default)]
        label: String,
    },
    SubCueDelete {
        id: u32,
        number: String,
    },
    SubCueEdit {
        id: u32,
        number: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        fade_in: Option<f64>,
        #[serde(default)]
        fade_out: Option<f64>,
        #[serde(default)]
        delay: Option<f64>,
    },
    /// Volgende cue, vorige cue of naar een cue op een cuelijst-fader.
    SubGo {
        id: u32,
    },
    SubBack {
        id: u32,
    },
    SubGoto {
        id: u32,
        number: String,
    },
    SubLevel {
        id: u32,
        level: u16,
    },
    Grandmaster {
        level: u16,
    },
    Blackout {
        on: Option<bool>,
    },
    // Schermen
    Screens {
        screens: Vec<Screen>,
    },
    // Back-ups
    RestoreBackup {
        name: String,
    },
    // Afspelen
    Go,
    Back,
    Pause,
    Goto {
        number: String,
    },
    /// GO naar een bepaalde cue: tijdcode, tijdstip, MIDI, OSC. Cues op Volgt
    /// of Na … s erna starten gewoon vanzelf.
    GoTo {
        number: String,
    },
    Reset,
    /// Eigen tijdcodeklok starten, stoppen of (zonder `on`) omzetten.
    TcRun {
        #[serde(default)]
        on: Option<bool>,
    },
    /// Eigen tijdcodeklok op een tijd zetten.
    TcLocate {
        at: sterklicht_show::TimeCode,
    },
    /// Meetikken met de muziek. De eerste tik is de 1 van de maat, vanaf vier
    /// tikken geldt ook het tempo.
    BeatTap,
    /// Move in Black aan of uit, met wachttijd en duur (seconden).
    MoveInBlack {
        on: bool,
        #[serde(default)]
        delay: Option<f64>,
        #[serde(default)]
        fade: Option<f64>,
    },
    /// Lampen stellen (lege lijst = stoppen).
    Check {
        #[serde(default)]
        fixtures: Vec<u32>,
        #[serde(default)]
        solo: bool,
    },
    // Effecten
    /// Nieuw effect op de geselecteerde lampen.
    EffectStart {
        preset: effect::Preset,
    },
    /// Een foto of GIF over de geselecteerde lampen.
    EffectMedia {
        media: u32,
    },
    /// Foto of GIF in de show (de kern leest het bestand, niet de schermen).
    #[serde(skip_deserializing)]
    MediaAdd {
        name: String,
        frames: Arc<sterklicht_show::media::Frames>,
    },
    MediaRemove {
        id: u32,
    },
    EffectEdit {
        effect: Effect,
    },
    EffectStop {
        id: u32,
    },
    /// Stap aan een stappen-chase toevoegen: de stand uit de programmer, of
    /// (met `preset`) een verwijzing naar een preset.
    EffectAddStep {
        id: u32,
        #[serde(default)]
        preset: Option<u32>,
    },
    EffectRemoveStep {
        id: u32,
        index: usize,
    },
    EffectStopAll,
    // Rook en haze
    /// Noodstop aan/uit (`None` = omzetten).
    SmokeStop {
        #[serde(default)]
        on: Option<bool>,
    },
    /// Rookstoot (zonder waarden: de standaard van de show).
    SmokeBurst {
        #[serde(default)]
        burst: Option<Burst>,
    },
    /// Rook zolang de knop wordt vastgehouden. Een scherm herhaalt dit
    /// steeds; een MIDI-knop (`latch`) blijft aan tot hij loslaat.
    SmokeHold {
        on: bool,
        #[serde(default)]
        latch: bool,
    },
    /// Snelheid van alle effecten (1 = normaal, ¼ tot 4).
    FxSpeed {
        speed: f64,
    },
    /// Snelheid van de effecten op een submaster.
    SubSpeed {
        id: u32,
        speed: f64,
    },
    /// Haze-timer aan (met of zonder eigen waarden) of uit.
    SmokeTimer {
        on: bool,
        #[serde(default)]
        timer: Option<Timer>,
    },
    SmokeSettings {
        settings: SmokeSettings,
    },
    /// Rook bij GO naar een cue (`None` = geen).
    CueSmoke {
        number: String,
        smoke: Option<CueSmoke>,
    },
    // Macro's
    /// Macro bewaren (zonder `id`: een nieuwe).
    MacroStore {
        #[serde(default)]
        id: Option<u32>,
        #[serde(default)]
        name: String,
        steps: Vec<MacroStep>,
        #[serde(default)]
        place: Option<u32>,
    },
    MacroDelete {
        id: u32,
    },
    /// Macro starten, of stoppen als hij al loopt.
    MacroRun {
        id: u32,
    },
    /// Eén macro of (zonder `id`) alle macro's stoppen.
    MacroStop {
        #[serde(default)]
        id: Option<u32>,
    },
}

/// Wat een commando heeft veranderd: daarvan krijgen de schermen een nieuwe versie.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub show: bool,
    pub programmer: bool,
    pub playback: bool,
    pub masters: bool,
}

impl Changed {
    fn or(self, o: Changed) -> Changed {
        Changed {
            show: self.show || o.show,
            programmer: self.programmer || o.programmer,
            playback: self.playback || o.playback,
            masters: self.masters || o.masters,
        }
    }
}

const SHOW: Changed = Changed { show: true, programmer: true, playback: true, masters: true };
const PROG: Changed = Changed { show: false, programmer: true, playback: false, masters: false };
const PLAY: Changed = Changed { show: false, programmer: false, playback: true, masters: false };
const MASTERS: Changed = Changed { show: false, programmer: false, playback: false, masters: true };
/// Niets om te sturen (de rookstand gaat elke 100 ms mee).
const NONE: Changed = Changed { show: false, programmer: false, playback: false, masters: false };

/// Heeft deze computer het licht, of loopt hij mee met een andere?
#[derive(Debug, Default)]
pub struct Duty {
    /// Loopt mee: bediening doet hier niets.
    passive: AtomicBool,
    /// Telt de uitgerekende frames: zo zie je dat de uitvoerlus nog leeft.
    frames: AtomicU64,
    /// Wanneer hier voor het laatst iets is bediend.
    operated: Mutex<Option<Instant>>,
}

/// De show met opslag.
#[derive(Clone)]
pub struct ShowControl {
    duty: Arc<Duty>,
    pub core: SharedCore,
    /// Wat er bij het laatste frame naar buiten ging.
    pub frames: SharedFrames,
    pub path: Option<PathBuf>,
    universes: Arc<AtomicU16>,
    /// De losse kanalen: die groeien mee met het aantal universes.
    dmx: Option<SharedState>,
}

/// Meer universes maakt een show er nooit vanzelf (een showbestand kan van alles bevatten).
const UNIVERSE_LIMIT: u16 = 64;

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
            let msg = tr!("Show kon niet worden geopend ({e}); een nieuwe show is gestart" => "The show could not be opened ({e}); a new show was started");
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
    pub fn new(mut show: Show, path: Option<PathBuf>, universes: u16) -> Self {
        show.tidy_places();
        let needed = show.patch.highest_universe().min(UNIVERSE_LIMIT);
        Self {
            duty: Arc::default(),
            core: Arc::new(Mutex::new(Core::new(show))),
            frames: Arc::new(Mutex::new(Vec::new())),
            path,
            universes: Arc::new(AtomicU16::new(universes.max(needed))),
            dmx: None,
        }
    }

    /// Met de losse kanalen; die krijgen meteen het goede aantal universes.
    pub fn with_dmx(mut self, dmx: SharedState) -> Self {
        self.dmx = Some(dmx);
        self.set_universes(self.universes());
        self
    }

    /// Aantal universes.
    pub fn universes(&self) -> u16 {
        self.universes.load(Ordering::SeqCst)
    }

    /// Ander aantal universes. Nooit minder dan de lampen in de show nodig hebben.
    pub fn set_universes(&self, count: u16) {
        let needed = self.lock().show.patch.highest_universe().min(UNIVERSE_LIMIT);
        self.store_universes(count.max(needed).max(1));
    }

    fn store_universes(&self, count: u16) {
        self.universes.store(count, Ordering::SeqCst);
        if let Some(dmx) = &self.dmx {
            dmx.write().unwrap_or_else(|p| p.into_inner()).resize(count);
        }
    }

    /// Meer universes als de lampen in de show dat vragen.
    fn fit_universes(&self, show: &Show) {
        let needed = show.patch.highest_universe().min(UNIVERSE_LIMIT);
        if needed > self.universes() {
            log::info!("{needed} universes, omdat de show ze gebruikt");
            self.store_universes(needed);
        }
    }

    /// De renderer voor de uitvoerlus.
    pub fn renderer(&self) -> ShowRenderer {
        ShowRenderer {
            core: self.core.clone(),
            frames: self.frames.clone(),
            duty: self.duty.clone(),
        }
    }

    /// Loopt deze computer mee met een andere, die het licht heeft?
    pub fn passive(&self) -> bool {
        self.duty.passive.load(Ordering::SeqCst)
    }

    /// Als [`Self::passive`], met de uitleg voor op het scherm.
    pub fn check_active(&self) -> Result<(), String> {
        if self.passive() {
            Err(tr("Deze computer loopt mee met de andere en bedient nu niets. Neem eerst het licht over (Beheer › Reservecomputer).", "This computer is following the other one and cannot operate anything now. Take over the light first (Settings › Backup computer).").into())
        } else {
            Ok(())
        }
    }

    pub fn set_passive(&self, on: bool) {
        self.duty.passive.store(on, Ordering::SeqCst);
    }

    /// Aantal uitgerekende frames sinds het starten.
    pub fn frame_count(&self) -> u64 {
        self.duty.frames.load(Ordering::Relaxed)
    }

    /// Hoeveel seconden geleden hier iets is bediend, als dat na `since` was.
    pub fn operated_since(&self, since: Instant) -> Option<f64> {
        let at = self.duty.operated.lock().ok().and_then(|o| *o)?;
        (at > since).then(|| sterklicht_show::ago::seconds(at))
    }

    /// Iemand haalde het licht met de hand hierheen: dat telt als bedienen.
    pub fn mark_operated(&self) {
        if let Ok(mut o) = self.duty.operated.lock() {
            *o = Some(Instant::now());
        }
    }

    /// Neemt show en stand over van de computer die het licht heeft. Een nieuwe
    /// show wordt meteen bewaard, zodat hij ook na een herstart hier staat.
    pub fn follow(&self, show: Option<Show>, live: Option<Live>) {
        let mut core = self.lock();
        let new_show = show.is_some();
        if let Some(s) = show {
            core.show = s;
            core.rev += 1;
            core.cue_fx_for = None;
            // Ongedaan maken zou hier een andere show terughalen.
            core.history = History::default();
        }
        if let Some(l) = live {
            core.set_live(l);
        }
        if new_show {
            self.fit_universes(&core.show);
            self.save(&mut core);
        }
    }

    /// De DMX-waarden van het laatste frame, per universe (leeg als de uitvoer nog niet liep).
    pub fn dmx_out(&self) -> Vec<Vec<u8>> {
        self.frames.lock().map(|f| f.iter().map(|(_, d)| d.to_vec()).collect()).unwrap_or_default()
    }

    /// Map met automatische back-ups (naast het show-bestand).
    pub fn backup_dir(&self) -> Option<PathBuf> {
        self.path.as_ref().and_then(|p| p.parent()).map(|d| d.join("back-ups"))
    }

    fn backup_file(&self, name: &str) -> Result<PathBuf, String> {
        if name.contains(['/', '\\']) || name.contains("..") || !name.ends_with(".json") {
            return Err(tr("ongeldige naam", "invalid name").into());
        }
        let path = self.backup_dir().ok_or(tr("geen back-upmap", "no backup folder"))?.join(name);
        if !path.exists() {
            return Err(tr!("back-up {name} bestaat niet" => "backup {name} does not exist"));
        }
        Ok(path)
    }

    /// Maakt een back-up met datum en tijd in de naam. Bewaart de laatste 50.
    pub fn backup(&self, show: &Show, reason: &str) {
        let Some(dir) = self.backup_dir() else { return };
        if show.patch.fixtures.is_empty() && show.cues.cues.is_empty() {
            return; // lege show: niets om te bewaren
        }
        let name = format!("{}-{reason}.json", timestamp(std::time::SystemTime::now()));
        if let Err(e) = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(dir.join(&name), show.to_json()))
        {
            log::warn!("Back-up mislukt: {e}");
            return;
        }
        let mut list = self.backups();
        while list.len() > 50 {
            if let Some(old) = list.pop() {
                let _ = std::fs::remove_file(dir.join(old.name));
            }
        }
    }

    /// Alle back-ups, nieuwste eerst.
    pub fn backups(&self) -> Vec<BackupInfo> {
        let Some(dir) = self.backup_dir() else { return Vec::new() };
        let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
        let mut out: Vec<BackupInfo> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if !name.ends_with(".json") {
                    return None;
                }
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                Some(BackupInfo { name, size })
            })
            .collect();
        out.sort_by(|a, b| b.name.cmp(&a.name));
        out
    }

    pub fn lock(&self) -> MutexGuard<'_, Core> {
        lock(&self.core)
    }

    /// Nu bewaren (bij het afsluiten), met de cue waar de show staat.
    pub fn save_now(&self) {
        let mut core = self.lock();
        self.save(&mut core);
    }

    fn save(&self, core: &mut Core) {
        core.show.active_cue = core.playback.status(&core.show, Instant::now()).current;
        if let Some(path) = &self.path {
            if let Err(e) = core.show.save(path) {
                log::warn!("Show niet opgeslagen: {e}");
                core.message = Some(
                    tr!("Let op: show niet opgeslagen ({e})" => "Warning: show not saved ({e})"),
                );
            }
        }
    }

    /// Wat er gebeurt als je dit lichtplan inleest, zonder iets te veranderen.
    pub fn preview_plan(
        &self,
        plan: &mvr::Plan,
        options: mvr::Options,
    ) -> Result<mvr::Report, String> {
        let mut copy = self.lock().show.clone();
        plan.import(&mut copy, options, self.universes())
    }

    /// Voert een commando uit.
    pub fn apply(&self, cmd: ShowCmd) -> Result<Changed, String> {
        self.apply_at(cmd, Instant::now())
    }

    fn apply_at(&self, cmd: ShowCmd, now: Instant) -> Result<Changed, String> {
        self.check_active()?;
        let mut guard = self.lock();
        let core = &mut *guard;
        let started = matches!(cmd, ShowCmd::MacroRun { .. });
        let changed = self.apply_core(core, cmd, now, None)?;
        self.mark_operated();
        // Stappen zonder wachttijd gaan meteen.
        Ok(if started { changed.or(self.run_macros(core, now)) } else { changed })
    }

    /// Voert een commando uit. `step`: het is een stap van deze macro (naam);
    /// die stappen zijn samen één keer ongedaan te maken.
    fn apply_core(
        &self,
        core: &mut Core,
        cmd: ShowCmd,
        now: Instant,
        step: Option<&str>,
    ) -> Result<Changed, String> {
        let changed = match cmd {
            ShowCmd::Undo => self.step_back(core, now, true)?,
            ShowCmd::Redo => self.step_back(core, now, false)?,
            cmd => {
                let mut info = undo_info(&cmd);
                if let (Some(i), Some(name)) = (&mut info, step) {
                    let label = format!("macro {name}");
                    *i = (label.clone(), Some(label));
                }
                let snap = match &info {
                    Some((label, key)) if !core.history.merges(key, now) => Some(UndoStep {
                        label: label.clone(),
                        show: core.show.clone(),
                        programmer: core.programmer.clone(),
                        effects: core.effects.clone(),
                    }),
                    _ => None,
                };
                let changed = self.run(core, cmd, now)?;
                if let Some((_, key)) = info {
                    if changed.show || changed.programmer {
                        if let Some(s) = snap {
                            core.history.push(s);
                        }
                        core.history.last = key.map(|k| (k, now));
                        core.history.redo.clear();
                    }
                }
                changed
            }
        };
        if changed.show {
            core.show.tidy_places();
            self.fit_universes(&core.show);
            core.rev += 1;
            let current = core.show.active_cue;
            core.playback.follow(&core.show, current);
        }
        if changed.show || changed.playback {
            self.save(core);
        }
        Ok(changed)
    }

    /// Loopt er een fader van een macro of scène?
    pub fn fading(&self) -> bool {
        !self.lock().macros.fades.is_empty()
    }

    /// Macro's bijwerken: stappen die aan de beurt zijn en lopende faders.
    /// Geeft wat er veranderde, stappen die niet lukten en wat er nog loopt.
    pub fn macro_tick(&self, now: Instant) -> (Changed, Vec<String>, Vec<macros::RunInfo>) {
        let mut guard = self.lock();
        let core = &mut *guard;
        if !core.macros.busy() {
            return Default::default();
        }
        // De computer die het licht heeft, voert de stappen uit.
        if self.passive() {
            return (Changed::default(), Vec::new(), core.macros.status(now));
        }
        let changed = self.run_macros(core, now);
        (changed, std::mem::take(&mut core.macros.errors), core.macros.status(now))
    }

    fn run_macros(&self, core: &mut Core, now: Instant) -> Changed {
        let mut changed = Changed::default();
        while let Some(due) = core.macros.take_due(now) {
            match self.macro_step(core, &due, now) {
                Ok(c) => changed = changed.or(c),
                Err(e) => {
                    let text = tr!("Macro \"{}\", stap {}: {e}" => "Macro \"{}\", step {}: {e}", due.name, due.number);
                    log::warn!("{text}");
                    core.macros.errors.push(text);
                }
            }
        }
        for (fader, fade) in core.macros.fades.clone() {
            let (level, done) = fade.at(now);
            let cmd = match fader {
                Fader::Sub(id) => ShowCmd::SubLevel { id, level },
                Fader::Grandmaster => ShowCmd::Grandmaster { level },
            };
            // Eerst weghalen: het commando zelf doet dat ook (zie `run`), en
            // bestaat de fader niet meer, dan houdt het hier op.
            core.macros.fades.remove(&fader);
            if let Ok(c) = self.apply_core(core, cmd, now, None) {
                changed = changed.or(c);
                if !done {
                    core.macros.fades.insert(fader, fade);
                }
            }
        }
        changed
    }

    /// Eén stap van een macro.
    fn macro_step(
        &self,
        core: &mut Core,
        due: &macros::Due,
        now: Instant,
    ) -> Result<Changed, String> {
        let cmd = match due.step.action.clone() {
            MacroAction::Sub { id, level, fade } => {
                if core.show.submasters.get(id).is_none() {
                    return Err(
                        tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"),
                    );
                }
                if fade > 0.0 {
                    let from = core.sub_level(id);
                    start_fade(core, due.id, Fader::Sub(id), from, level, fade, now);
                    return Ok(NONE);
                }
                ShowCmd::SubLevel { id, level: macros::level_of(level) }
            }
            MacroAction::Grandmaster { level, fade } => {
                if fade > 0.0 {
                    let from = core.grandmaster;
                    start_fade(core, due.id, Fader::Grandmaster, from, level, fade, now);
                    return Ok(NONE);
                }
                ShowCmd::Grandmaster { level: macros::level_of(level) }
            }
            MacroAction::Go => ShowCmd::Go,
            MacroAction::Back => ShowCmd::Back,
            MacroAction::Pause => ShowCmd::Pause,
            MacroAction::Goto { cue } => ShowCmd::Goto { number: cue.to_string() },
            MacroAction::SubGo { id } => ShowCmd::SubGo { id },
            MacroAction::SubBack { id } => ShowCmd::SubBack { id },
            MacroAction::SubGoto { id, cue } => ShowCmd::SubGoto { id, number: cue.to_string() },
            MacroAction::Blackout { on } => ShowCmd::Blackout { on },
            MacroAction::Group { id } => ShowCmd::SelectGroup { id },
            MacroAction::Preset { id } => ShowCmd::ApplyPreset { id },
            MacroAction::Command { text } => ShowCmd::Command { text },
            MacroAction::Clear => ShowCmd::Clear,
            MacroAction::FxStop => ShowCmd::EffectStopAll,
            MacroAction::FxSpeed { speed } => ShowCmd::FxSpeed { speed },
            MacroAction::SmokeBurst => ShowCmd::SmokeBurst { burst: None },
            MacroAction::Haze { on } => ShowCmd::SmokeTimer { on, timer: None },
            MacroAction::SmokeStop { on } => ShowCmd::SmokeStop { on: Some(on) },
        };
        self.apply_core(core, cmd, now, Some(&due.name))
    }

    /// Ongedaan maken (`undo`) of opnieuw doen: wisselt show, programmer en
    /// effecten met de bewaarde stap. De cuelijst blijft bij dezelfde cue.
    fn step_back(&self, core: &mut Core, now: Instant, undo: bool) -> Result<Changed, String> {
        let h = &mut core.history;
        let step = if undo { h.undo.pop() } else { h.redo.pop() };
        let step = step.ok_or(if undo {
            tr("niets om ongedaan te maken", "nothing to undo")
        } else {
            tr("niets om opnieuw te doen", "nothing to redo")
        })?;
        let active = core.playback.status(&core.show, now).current;
        let label = step.label.clone();
        let back = UndoStep {
            label: step.label,
            show: std::mem::replace(&mut core.show, step.show),
            programmer: std::mem::replace(&mut core.programmer, step.programmer),
            effects: std::mem::replace(&mut core.effects, step.effects),
        };
        let h = &mut core.history;
        if undo {
            h.redo.push(back)
        } else {
            h.undo.push(back)
        }
        h.last = None;
        core.show.active_cue = active;
        core.message = Some(if undo {
            tr!("Ongedaan: {label}" => "Undone: {label}")
        } else {
            tr!("Opnieuw: {label}" => "Redone: {label}")
        });
        Ok(SHOW)
    }

    fn run(&self, core: &mut Core, cmd: ShowCmd, now: Instant) -> Result<Changed, String> {
        let universes = self.universes();
        // Parkeren zet vast wat er op dit moment naar buiten gaat.
        let out = match &cmd {
            ShowCmd::Park { on: true, .. } => core.levels(now),
            _ => Levels::new(),
        };
        let Core {
            show,
            rev,
            programmer,
            playback,
            message,
            sub_levels,
            grandmaster,
            blackout,
            check,
            blind,
            effects,
            cue_fx,
            cue_fx_for: _,
            sub_fx: _,
            smoke,
            fx_speed,
            sub_speed,
            sub_play,
            scenes,
            clock,
            beat,
            macros,
            history: _,
            fx_cache: _,
            last: _,
        } = core;
        // Bij een showwijziging: huidige cue onthouden op nummer.
        show.active_cue = playback.status(show, now).current;
        Ok(match cmd {
            // Gaan via `apply` (ze hebben de geschiedenis nodig).
            ShowCmd::Undo | ShowCmd::Redo => NONE,
            ShowCmd::NewShow => {
                self.backup(show, "voor-nieuwe-show");
                close_scenes(show, sub_levels, sub_play);
                *show = Show::default();
                clock.stop_at_start();
                programmer.clear();
                effects.stop_all();
                *playback = Playback::default();
                macros.reset();
                scenes.follow(show);
                SHOW
            }
            ShowCmd::OpenShow { text } => {
                let new = Show::from_json(&text)?;
                self.backup(show, "voor-openen");
                close_scenes(show, sub_levels, sub_play);
                *show = new;
                clock.stop_at_start();
                programmer.clear();
                effects.stop_all();
                *playback = Playback::default();
                macros.reset();
                scenes.follow(show);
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
                add_type_checked(show, t, universes, message)?;
                SHOW
            }
            ShowCmd::AddLibraryType { fixture_type } => {
                add_type_checked(show, fixture_type, universes, message)?;
                SHOW
            }
            ShowCmd::ImportPlan { plan, options } => {
                let report = plan.import(show, options, universes)?;
                if report.done == 0 {
                    return Err(tr(
                        "geen enkele lamp uit dit plan kon worden ingelezen",
                        "not a single fixture from this plan could be imported",
                    )
                    .into());
                }
                for (n, old) in report.swapped {
                    if let Some(new) = show.patch.get(n).map(|r| r.mode.clone()) {
                        convert_fixture(show, programmer, n, &old, &new);
                    }
                }
                let n = report.done;
                *message = Some(
                    tr!("Lichtplan ingelezen: {n} lampen" => "Lighting plan imported: {n} fixtures"),
                );
                SHOW
            }
            ShowCmd::AddStrip { pixels, order, length_cm } => {
                let t = sterklicht_show::fixture::strip_type(pixels, &order, length_cm)?;
                add_type_checked(show, t, universes, message)?;
                SHOW
            }
            ShowCmd::SaveType { key, fixture_type } => {
                let mut t = fixture_type;
                t.name = t.name.trim().to_string();
                t.manufacturer = t.manufacturer.trim().to_string();
                if t.manufacturer.is_empty() {
                    t.manufacturer = tr("Eigen", "Own").into();
                }
                for m in &mut t.modes {
                    m.name = m.name.trim().to_string();
                    for c in &mut m.channels {
                        c.name = c.name.trim().to_string();
                        c.ranges.retain(|r| !r.name.trim().is_empty());
                    }
                }
                t.check()?;
                t.key = match key {
                    Some(k) if k.starts_with("sterklicht/") => {
                        return Err(tr(
                            "ingebouwde typen kun je niet wijzigen; maak een kopie",
                            "built-in types cannot be edited; make a copy",
                        )
                        .into())
                    }
                    Some(k) => k,
                    None => {
                        let base = sterklicht_show::fixture::custom_key(&t.manufacturer, &t.name);
                        let mut k = base.clone();
                        let mut i = 2;
                        while show.patch.kind(&k).is_some() {
                            k = format!("{base}-{i}");
                            i += 1;
                        }
                        k
                    }
                };
                let name = t.name.clone();
                let key = t.key.clone();
                let before = show.patch.clone();
                show.patch.add_type(t)?;
                // Gepatchte armaturen van dit type moeten nog passen (meer kanalen = mogelijk overlap).
                let users: Vec<_> =
                    show.patch.fixtures.iter().filter(|f| f.type_key == key).cloned().collect();
                for f in users {
                    if let Err(e) = show.patch.check(&f, universes, Some(f.number)) {
                        show.patch = before;
                        return Err(
                            tr!("armatuur {} past niet meer: {e}" => "fixture {} no longer fits: {e}", f.number),
                        );
                    }
                }
                *message =
                    Some(tr!("Armatuur \"{name}\" opgeslagen" => "Fixture \"{name}\" saved"));
                SHOW
            }
            ShowCmd::RemoveType { key } => {
                show.patch.remove_type(&key)?;
                SHOW
            }
            ShowCmd::PatchAdd { fixture, count } => {
                if count > 512 {
                    return Err(tr(
                        "maximaal 512 armaturen tegelijk",
                        "at most 512 fixtures at once",
                    )
                    .into());
                }
                show.patch.add_many(fixture, count, universes)?;
                SHOW
            }
            ShowCmd::PatchOptions { fixtures, options } => {
                options.check()?;
                if fixtures.is_empty() {
                    return Err(tr(
                        "kies eerst een of meer armaturen",
                        "choose one or more fixtures first",
                    )
                    .into());
                }
                for n in &fixtures {
                    if show.patch.get(*n).is_none() {
                        return Err(
                            tr!("armatuur {n} bestaat niet" => "fixture {n} does not exist"),
                        );
                    }
                }
                for f in show.patch.fixtures.iter_mut().filter(|f| fixtures.contains(&f.number)) {
                    f.options = options;
                }
                SHOW
            }
            ShowCmd::PatchUpdate { number, fixture } => {
                let renumber = fixture.number != number;
                let old = show.patch.get(number).map(|r| r.mode.clone());
                show.patch.update(number, fixture.clone(), universes)?;
                if renumber {
                    rename_fixture(show, programmer, number, fixture.number);
                }
                let new = show.patch.get(fixture.number).map(|r| r.mode.clone());
                if let (Some(old), Some(new)) = (old, new) {
                    if old != new {
                        let st = convert_fixture(show, programmer, fixture.number, &old, &new);
                        *message = Some(swap_message(1, st));
                    }
                }
                SHOW
            }
            ShowCmd::PatchSwap { fixtures, type_key, mode, readdress } => {
                let mut nums = fixtures;
                nums.sort_unstable();
                nums.dedup();
                if nums.is_empty() {
                    return Err(tr(
                        "kies eerst een of meer armaturen",
                        "choose one or more fixtures first",
                    )
                    .into());
                }
                let kind = show.patch.kind(&type_key).ok_or_else(
                    || tr!("onbekend type \"{type_key}\"" => "unknown type \"{type_key}\""),
                )?;
                let new = kind
                    .mode(&mode)
                    .ok_or_else(|| tr!("{} heeft geen modus \"{mode}\"" => "{} has no mode \"{mode}\"", kind.name))?
                    .clone();
                let mut olds = Vec::new();
                for n in &nums {
                    let r = show.patch.get(*n).ok_or_else(
                        || tr!("armatuur {n} bestaat niet" => "fixture {n} does not exist"),
                    )?;
                    olds.push((*n, r.mode.clone()));
                }
                let mut trial = show.patch.clone();
                let (mut universe, mut address) = (0, 0);
                for (i, n) in nums.iter().enumerate() {
                    let f = trial.fixtures.iter_mut().find(|f| f.number == *n).expect("bestaat");
                    f.type_key = type_key.clone();
                    f.mode = mode.clone();
                    if readdress {
                        if i == 0 {
                            (universe, address) = (f.universe, f.address);
                        }
                        f.universe = universe;
                        f.address = address;
                        let next = address as u32 + new.footprint().max(1) as u32;
                        address = next.min(u16::MAX as u32) as u16;
                    }
                }
                for n in &nums {
                    let f = trial.fixtures.iter().find(|f| f.number == *n).expect("bestaat");
                    trial
                        .check(f, universes, Some(*n))
                        .map_err(|e| tr!("armatuur {n}: {e}" => "fixture {n}: {e}"))?;
                }
                show.patch = trial;
                let mut st = sterklicht_show::SwapStats::default();
                for (n, old) in olds {
                    st.add(convert_fixture(show, programmer, n, &old, &new));
                }
                *message = Some(swap_message(nums.len(), st));
                SHOW
            }
            ShowCmd::StageSize { width, depth, audience, wings } => {
                show.stage.resize(width, depth, audience, wings)?;
                SHOW
            }
            ShowCmd::RigAdd { position } => {
                show.stage.add_position(position)?;
                SHOW
            }
            ShowCmd::RigUpdate { position } => {
                show.stage.update_position(position)?;
                SHOW
            }
            ShowCmd::RigRemove { id } => {
                show.stage.remove_position(id);
                SHOW
            }
            ShowCmd::DecorAdd { decor } => {
                show.stage.add_decor(decor)?;
                SHOW
            }
            ShowCmd::DecorUpdate { decor } => {
                show.stage.update_decor(decor)?;
                SHOW
            }
            ShowCmd::DecorRemove { id } => {
                show.stage.remove_decor(id);
                SHOW
            }
            ShowCmd::Place { fixture, place } => {
                if show.patch.get(fixture).is_none() {
                    return Err(
                        tr!("armatuur {fixture} bestaat niet" => "fixture {fixture} does not exist"),
                    );
                }
                show.stage.place(fixture, place)?;
                SHOW
            }
            ShowCmd::PlaceMany { places } => {
                if let Some(p) = places.iter().find(|p| show.patch.get(p.fixture).is_none()) {
                    return Err(
                        tr!("armatuur {} bestaat niet" => "fixture {} does not exist", p.fixture),
                    );
                }
                let mut stage = show.stage.clone();
                for p in places {
                    stage.place(p.fixture, p.place)?;
                }
                show.stage = stage;
                SHOW
            }
            ShowCmd::Unplace { fixtures } => {
                for f in fixtures {
                    show.stage.remove(f);
                }
                SHOW
            }
            ShowCmd::PatchRemove { numbers } => {
                for n in &numbers {
                    show.patch.remove(*n);
                    show.stage.remove(*n);
                }
                programmer.selection.retain(|f| !numbers.contains(f));
                programmer.values.retain(|f, _| !numbers.contains(f));
                show.parked.retain(|f, _| !numbers.contains(f));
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
            ShowCmd::SelectPixels { pixels } => {
                programmer.select_pixels(pixels);
                PROG
            }
            ShowCmd::Command { text } => {
                *message = Some(programmer.run(show, &text)?);
                PROG
            }
            ShowCmd::Set { attr, value } => {
                if programmer.selection.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                if programmer.set(show, &attr, Value::Raw(value)) == 0 {
                    return Err(
                        tr!("de selectie heeft geen {}" => "the selection has no {}", attr.label().to_lowercase()),
                    );
                }
                PROG
            }
            ShowCmd::SetOne { fixture, attr, value } => {
                if !programmer.set_one(show, fixture, &attr, Value::Raw(value)) {
                    return Err(tr!(
                        "armatuur {fixture} heeft geen {}" => "fixture {fixture} has no {}",
                        attr.label().to_lowercase()
                    ));
                }
                PROG
            }
            ShowCmd::Aim { aims } => {
                let moves = |n: u32| {
                    show.patch.get(n).is_some_and(|r| {
                        let c = r.mode.controls();
                        c.contains(&Attribute::Pan) && c.contains(&Attribute::Tilt)
                    })
                };
                if let Some(a) = aims.iter().find(|a| !moves(a.fixture)) {
                    return Err(
                        tr!("armatuur {} heeft geen pan en tilt" => "fixture {} has no pan and tilt", a.fixture),
                    );
                }
                for a in aims {
                    programmer.set_one(show, a.fixture, &Attribute::Pan, Value::Raw(a.pan));
                    programmer.set_one(show, a.fixture, &Attribute::Tilt, Value::Raw(a.tilt));
                }
                PROG
            }
            ShowCmd::Release { attr } => {
                programmer.release(attr.as_ref());
                PROG
            }
            ShowCmd::MoveInBlack { on, delay, fade } => {
                for v in [delay, fade].into_iter().flatten() {
                    if !v.is_finite() || !(0.0..=60.0).contains(&v) {
                        return Err(tr(
                            "tijden voor Move in Black: 0 tot 60 seconden",
                            "times for Move in Black: 0 to 60 seconds",
                        )
                        .into());
                    }
                }
                show.mib.on = on;
                if let Some(d) = delay {
                    show.mib.delay = d;
                }
                if let Some(f) = fade {
                    show.mib.fade = f;
                }
                SHOW
            }
            ShowCmd::Step { dir } => {
                if programmer.selection.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                programmer.step(dir);
                PROG
            }
            ShowCmd::Blind { on } => {
                *blind = on.unwrap_or(!*blind);
                PROG
            }
            ShowCmd::Highlight { on } => {
                programmer.highlight = on.unwrap_or(!programmer.highlight);
                PROG
            }
            ShowCmd::Solo { on } => {
                programmer.solo = on.unwrap_or(!programmer.solo);
                PROG
            }
            ShowCmd::Park { fixtures, on: false } => {
                show.parked.retain(|n, _| !fixtures.contains(n));
                SHOW
            }
            ShowCmd::Park { fixtures, on: true } => {
                if fixtures.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                let held: Levels = fixtures
                    .iter()
                    .filter(|n| show.patch.get(**n).is_some())
                    .filter_map(|n| Some((*n, park::hold(&out, *n)?)))
                    .collect();
                if held.is_empty() {
                    return Err(tr(
                        "deze lampen kun je niet parkeren (rook en haze blijven altijd los)",
                        "these fixtures cannot be parked (smoke and haze always stay free)",
                    )
                    .into());
                }
                let n = held.len();
                *message = Some(tr!("{n} geparkeerd" => "{n} parked"));
                show.parked.extend(held);
                SHOW
            }
            ShowCmd::Fan { attr, from, to } => {
                if programmer.selection.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                if programmer.fan(show, &attr, from, to) == 0 {
                    return Err(
                        tr!("de selectie heeft geen {}" => "the selection has no {}", attr.label().to_lowercase()),
                    );
                }
                PROG
            }
            ShowCmd::Clear => {
                programmer.clear();
                effects.stop_all();
                *message = Some(tr("Programmer leeg", "Programmer cleared").into());
                PROG
            }
            ShowCmd::Home => {
                programmer.home(show);
                PROG
            }
            ShowCmd::StoreGroup { id, name, place } => {
                let id = id.unwrap_or_else(|| show.palettes.next_group_id());
                show.palettes.store_group(id, name, programmer.selection.clone())?;
                show.set_place(Pool::Group, place, id);
                *message = Some(tr!("Groep {id} opgeslagen" => "Group {id} stored"));
                SHOW
            }
            ShowCmd::SelectGroup { id } => {
                let g = show
                    .palettes
                    .group(id)
                    .ok_or_else(|| tr!("groep {id} bestaat niet" => "group {id} does not exist"))?;
                let list = g.fixtures.clone();
                programmer.select(show, &list);
                PROG
            }
            ShowCmd::DeleteGroup { id } => {
                show.palettes.groups.retain(|g| g.id != id);
                SHOW
            }
            ShowCmd::StorePreset { id, name, kind, merge, place } => {
                let id = id.unwrap_or_else(|| show.palettes.next_preset_id());
                let levels = programmer.levels_for(show, kind);
                show.palettes.store_preset(id, name, kind, levels, merge)?;
                show.set_place(kind.into(), place, id);
                *message =
                    Some(tr!("{}-preset {id} opgeslagen" => "{} preset {id} stored", kind.label()));
                SHOW
            }
            ShowCmd::PoolMove { pool, from, to } => {
                show.tidy_places();
                show.places.shift(pool, from, to)?;
                SHOW
            }
            ShowCmd::PoolRename { pool, id, name } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(tr("vul een naam in", "enter a name").into());
                }
                let p = &mut show.palettes;
                let found = match pool {
                    Pool::Group => {
                        p.groups.iter_mut().find(|g| g.id == id).map(|g| g.name = name).is_some()
                    }
                    Pool::Macro => show.macros.rename(id, &name),
                    _ => p.presets.iter_mut().find(|p| p.id == id).map(|p| p.name = name).is_some(),
                };
                if !found {
                    return Err(tr("dit bestaat niet meer", "this no longer exists").into());
                }
                SHOW
            }
            ShowCmd::ApplyPreset { id } => {
                if programmer.selection.is_empty() {
                    return Err(tr("selecteer eerst armaturen", "select fixtures first").into());
                }
                programmer.apply_preset(show, id)?;
                PROG
            }
            ShowCmd::DeletePreset { id } => {
                if let Some(n) = show.cues.uses_preset(id) {
                    return Err(
                        tr!("preset {id} wordt nog gebruikt in cue {n}" => "preset {id} is still used in cue {n}"),
                    );
                }
                if let Some(n) = show.submasters.uses_preset(id) {
                    return Err(
                        tr!("preset {id} wordt nog gebruikt in submaster {n}" => "preset {id} is still used in submaster {n}"),
                    );
                }
                if show.palettes.preset_used_in(id, &programmer.values) {
                    return Err(
                        tr!("preset {id} staat nog in de programmer" => "preset {id} is still in the programmer"),
                    );
                }
                show.palettes.presets.retain(|p| p.id != id);
                SHOW
            }
            ShowCmd::Record { number, mode } => {
                let fx = effects.active();
                if programmer.is_empty() && fx.is_empty() {
                    return Err(tr(
                        "de programmer is leeg; zet eerst iets klaar",
                        "the programmer is empty; set something up first",
                    )
                    .into());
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
                let index = match result {
                    Ok(i) => i,
                    Err(e) => {
                        programmer.values = values;
                        return Err(e);
                    }
                };
                // Effecten gaan mee de cue in en lopen zonder hapering door.
                show.cues.add_effects(index, &fx);
                if *blind {
                    // Blind: het toneel blijft zoals het was.
                    effects.stop_all();
                    *message = Some(tr!("Cue {n} blind opgeslagen" => "Cue {n} recorded blind"));
                } else {
                    cue_fx.adopt(effects);
                    // Direct naar de nieuwe cue, zodat het toneel er hetzelfde uitziet.
                    show.active_cue = Some(n);
                    *message = Some(tr!("Cue {n} opgeslagen" => "Cue {n} recorded"));
                }
                SHOW
            }
            ShowCmd::Update { number, mode } => {
                let fx = effects.active();
                if programmer.is_empty() && fx.is_empty() {
                    return Err(tr(
                        "de programmer is leeg; er is niets om bij te werken",
                        "the programmer is empty; there is nothing to update",
                    )
                    .into());
                }
                let n = match number.filter(|s| !s.trim().is_empty()) {
                    Some(s) => self::number(&s)?,
                    None => playback.status(show, now).current.ok_or(tr(
                        "er is geen cue actief om bij te werken",
                        "there is no active cue to update",
                    ))?,
                };
                let values = std::mem::take(&mut programmer.values);
                let defaults = defaults(show);
                let result = show
                    .cues
                    .update(n, values.clone(), mode, &|f, a| default_from(&defaults, f, a));
                let index = match result {
                    Ok(i) => i,
                    Err(e) => {
                        programmer.values = values;
                        return Err(e);
                    }
                };
                show.cues.add_effects(index, &fx);
                if playback.current() == Some(index) {
                    cue_fx.adopt(effects);
                } else {
                    effects.stop_all();
                }
                *message = Some(tr!("Cue {n} bijgewerkt" => "Cue {n} updated"));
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
            ShowCmd::CopyCue { number, new_number } => {
                let n = self::number(&number)?;
                let to = match new_number.filter(|s| !s.trim().is_empty()) {
                    Some(s) => self::number(&s)?,
                    None => show.cues.next_number(),
                };
                let defaults = defaults(show);
                show.cues.copy(n, to, &|f, a| default_from(&defaults, f, a))?;
                *message =
                    Some(tr!("Cue {n} gekopieerd naar cue {to}" => "Cue {n} copied to cue {to}"));
                SHOW
            }
            ShowCmd::EditCue {
                number,
                new_number,
                label,
                fade_in,
                fade_out,
                delay,
                effects_off,
                trigger,
                times,
                parts,
                scene,
                note,
            } => {
                let n = self::number(&number)?;
                let new = new_number.as_deref().map(self::number).transpose()?;
                if let Some(sterklicht_show::Trigger::Wait { seconds }) = trigger {
                    if !(0.0..=3600.0).contains(&seconds) || seconds.is_nan() {
                        return Err(tr(
                            "wachttijd gaat van 0 tot 3600 seconden",
                            "the wait time goes from 0 to 3600 seconds",
                        )
                        .into());
                    }
                }
                if let Some(t) = &times {
                    t.check()?;
                }
                if let Some(p) = &parts {
                    sterklicht_show::cue::check_parts(p)?;
                    if let Some(f) = p
                        .iter()
                        .flat_map(|x| &x.fixtures)
                        .find(|f| !show.patch.fixtures.iter().any(|x| x.number == **f))
                    {
                        return Err(tr!("lamp {f} bestaat niet" => "fixture {f} does not exist"));
                    }
                }
                show.cues.edit(n, new, label, (fade_in, fade_out, delay))?;
                let i = show
                    .cues
                    .index_of(new.unwrap_or(n))
                    .ok_or(tr("cue is weg", "the cue is gone"))?;
                let cue = &mut show.cues.cues[i];
                if let Some(off) = effects_off {
                    cue.effects_off = off;
                }
                if let Some(t) = trigger {
                    cue.trigger = t;
                }
                if let Some(t) = times {
                    cue.times = t;
                }
                if let Some(p) = parts {
                    cue.parts = p;
                }
                if let Some(s) = scene {
                    cue.scene = s.trim().chars().take(80).collect();
                }
                if let Some(t) = note {
                    cue.note = t.trim().chars().take(500).collect();
                }
                if show.active_cue == Some(n) {
                    show.active_cue = new.or(Some(n));
                }
                if let Some(new) = new {
                    show.macros.renumber_cue(n, new);
                }
                SHOW
            }
            ShowCmd::StoreSub { id, name, merge } => {
                let id = id.unwrap_or_else(|| {
                    show.submasters.list.iter().map(|s| s.id).max().unwrap_or(0) + 1
                });
                let values = std::mem::take(&mut programmer.values);
                let fx = effects.active();
                if let Err(e) = show.submasters.store(id, name, values.clone(), fx, merge) {
                    programmer.values = values;
                    return Err(e);
                }
                effects.stop_all();
                *message = Some(tr!("Submaster {id} opgeslagen" => "Submaster {id} stored"));
                SHOW
            }
            ShowCmd::CueRemoveEffect { number, id } => {
                let n = self::number(&number)?;
                let i = show
                    .cues
                    .index_of(n)
                    .ok_or_else(|| tr!("cue {n} bestaat niet" => "cue {n} does not exist"))?;
                show.cues.cues[i].effects.retain(|e| e.id != id);
                SHOW
            }
            ShowCmd::SubRemoveEffect { id, effect } => {
                let s = show.submasters.list.iter_mut().find(|s| s.id == id).ok_or_else(
                    || tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"),
                )?;
                s.effects.retain(|e| e.id != effect);
                if s.values.is_empty() && s.effects.is_empty() {
                    show.submasters.remove(id);
                    sub_levels.remove(&id);
                }
                SHOW
            }
            ShowCmd::SmokeStop { on } => {
                smoke.set_stop(on.unwrap_or(!smoke.stop));
                NONE
            }
            ShowCmd::SmokeBurst { burst } => {
                smoke.burst(burst.unwrap_or(show.smoke.burst), now)?;
                NONE
            }
            ShowCmd::SmokeHold { on, latch } => {
                smoke.hold(on, latch, now)?;
                NONE
            }
            ShowCmd::FxSpeed { speed } => {
                core_speed(fx_speed, speed);
                MASTERS
            }
            ShowCmd::SubSpeed { id, speed } => {
                let mut s = 1.0;
                core_speed(&mut s, speed);
                if s == 1.0 {
                    sub_speed.remove(&id);
                } else {
                    sub_speed.insert(id, s);
                }
                MASTERS
            }
            ShowCmd::SmokeTimer { on, timer } => {
                smoke.timer(on.then(|| timer.unwrap_or(show.smoke.timer)), now)?;
                NONE
            }
            ShowCmd::SmokeSettings { settings } => {
                show.smoke = settings.clamp();
                SHOW
            }
            ShowCmd::CueSmoke { number, smoke: cs } => {
                let n = self::number(&number)?;
                let i = show
                    .cues
                    .index_of(n)
                    .ok_or_else(|| tr!("cue {n} bestaat niet" => "cue {n} does not exist"))?;
                show.cues.cues[i].smoke = cs.map(CueSmoke::clamp).filter(|c| !c.is_empty());
                SHOW
            }
            ShowCmd::DeleteSub { id } => {
                show.scenes.remove(id);
                show.submasters.remove(id);
                sub_levels.remove(&id);
                sub_play.remove(&id);
                SHOW
            }
            ShowCmd::SubGroup { id, group, name } => {
                let g = show.palettes.group(group).ok_or_else(
                    || tr!("groep {group} bestaat niet" => "group {group} does not exist"),
                )?;
                let name = if name.trim().is_empty() { g.name.clone() } else { name };
                let id = id.unwrap_or_else(|| {
                    show.submasters.list.iter().map(|s| s.id).max().unwrap_or(0) + 1
                });
                show.submasters.add_group_master(id, group, name)?;
                sub_levels.remove(&id);
                *message = Some(tr!("Groepsmaster {id} gemaakt" => "Group master {id} created"));
                SHOW
            }
            ShowCmd::TapeStore { tape } => {
                show.tapes.store(tape)?;
                SHOW
            }
            ShowCmd::TapeRemove { from } => {
                show.tapes.remove(from)?;
                SHOW
            }
            ShowCmd::ScenesStore { scenes: new } => {
                let new = new.checked(&show.submasters)?;
                let mode_changed = new.single != show.scenes.single;
                // Een knop die verdwijnt, laat zijn licht niet achter.
                for b in show.scenes.buttons.iter().filter(|b| new.get(b.sub).is_none()) {
                    macros.fades.remove(&Fader::Sub(b.sub));
                    sub_levels.remove(&b.sub);
                    sub_play.remove(&b.sub);
                }
                show.scenes = new;
                if mode_changed {
                    scenes.single = show.scenes.single;
                }
                SHOW
            }
            ShowCmd::SceneTap { sub } => {
                let Some(button) = show.scenes.get(sub) else {
                    return Err(
                        tr!("scèneknop {sub} bestaat niet" => "scene button {sub} does not exist"),
                    );
                };
                let on = macros.heads_up(sub, sub_levels);
                let mut fade_to = |id: u32, to: u16| {
                    let from = sub_levels.get(&id).copied().unwrap_or(0);
                    let fade =
                        Fade { owner: macros::SCENE, from, to, start: now, seconds: button.fade };
                    macros.fades.insert(Fader::Sub(id), fade);
                };
                if on {
                    fade_to(sub, 0);
                    return Ok(MASTERS);
                }
                // De vorige loopt uit in de tijd van de nieuwe: dan sluiten ze op elkaar aan.
                if scenes.single && !button.free {
                    for b in show.scenes.buttons.iter().filter(|b| !b.free && b.sub != sub) {
                        if sub_levels.get(&b.sub).copied().unwrap_or(0) > 0 {
                            fade_to(b.sub, 0);
                        }
                    }
                }
                fade_to(sub, FULL);
                scenes.on_top(sub);
                MASTERS
            }
            ShowCmd::SceneMode { single } => {
                scenes.single = single;
                MASTERS
            }
            ShowCmd::ScenesOff => {
                for b in &show.scenes.buttons {
                    let from = sub_levels.get(&b.sub).copied().unwrap_or(0);
                    macros.fades.remove(&Fader::Sub(b.sub));
                    if from > 0 {
                        let fade =
                            Fade { owner: macros::SCENE, from, to: 0, start: now, seconds: b.fade };
                        macros.fades.insert(Fader::Sub(b.sub), fade);
                    }
                }
                MASTERS
            }
            ShowCmd::SubList { id, name } => {
                let id = id.unwrap_or_else(|| {
                    show.submasters.list.iter().map(|s| s.id).max().unwrap_or(0) + 1
                });
                show.submasters.add_list(id, name)?;
                *message =
                    Some(tr!("Cuelijst-fader {id} gemaakt" => "Cue list fader {id} created"));
                SHOW
            }
            ShowCmd::SubRecord { id, number, label } => {
                let fx = effects.active();
                if programmer.is_empty() && fx.is_empty() {
                    return Err(tr(
                        "de programmer is leeg; zet eerst iets klaar",
                        "the programmer is empty; set something up first",
                    )
                    .into());
                }
                let defaults = defaults(show);
                let current = sub_play.get(&id).and_then(|lp| lp.current());
                let list = show.submasters.list_mut(id)?;
                let n = match number.filter(|s| !s.trim().is_empty()) {
                    Some(s) => self::number(&s)?,
                    None => {
                        list.number_after(current.and_then(|i| list.cues.get(i)).map(|c| c.number))
                    }
                };
                let values = programmer.values.clone();
                let index = list
                    .record(n, values, RecordMode::Track, &|f, a| default_from(&defaults, f, a))?;
                list.add_effects(index, &fx);
                if !label.trim().is_empty() {
                    list.cues[index].label = label.trim().to_string();
                }
                programmer.values.clear();
                effects.stop_all();
                *message = Some(
                    tr!("Cue {n} opgeslagen op fader {id}" => "Cue {n} recorded on fader {id}"),
                );
                SHOW
            }
            ShowCmd::SubCueDelete { id, number } => {
                let n = self::number(&number)?;
                let list = show.submasters.list_mut(id)?;
                let keep = sub_play.get(&id).and_then(|lp| lp.number(list));
                list.delete(n)?;
                if let Some(lp) = sub_play.get_mut(&id) {
                    lp.follow(list, keep.filter(|k| *k != n));
                }
                SHOW
            }
            ShowCmd::SubCueEdit { id, number, label, fade_in, fade_out, delay } => {
                let n = self::number(&number)?;
                let list = show.submasters.list_mut(id)?;
                let keep = sub_play.get(&id).and_then(|lp| lp.number(list));
                list.edit(n, None, label, (fade_in, fade_out, delay))?;
                if let Some(lp) = sub_play.get_mut(&id) {
                    lp.follow(list, keep);
                }
                SHOW
            }
            ShowCmd::SubGo { id } => {
                let list = sub_list(show, id)?;
                let lp = sub_play.entry(id).or_default();
                lp.go(list, &show.palettes, now)?;
                // Staat de fader dicht, dan gaat hij open: anders zie je niets.
                if sub_levels.get(&id).copied().unwrap_or(0) == 0 {
                    sub_levels.insert(id, FULL);
                    scenes.on_top(id);
                }
                Changed { masters: true, ..PLAY }
            }
            ShowCmd::SubBack { id } => {
                let list = sub_list(show, id)?;
                sub_play.entry(id).or_default().back(list, &show.palettes, now)?;
                PLAY
            }
            ShowCmd::SubGoto { id, number } => {
                let n = self::number(&number)?;
                let list = sub_list(show, id)?;
                sub_play.entry(id).or_default().goto(list, &show.palettes, now, n)?;
                if sub_levels.get(&id).copied().unwrap_or(0) == 0 {
                    sub_levels.insert(id, FULL);
                    scenes.on_top(id);
                }
                Changed { masters: true, ..PLAY }
            }
            ShowCmd::SubLevel { id, level } => {
                let Some(sub) = show.submasters.get(id) else {
                    return Err(
                        tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"),
                    );
                };
                // Wie de fader zelf beweegt, neemt hem over van een macro.
                macros.fades.remove(&Fader::Sub(id));
                let was = sub_levels.get(&id).copied().unwrap_or(0);
                sub_levels.insert(id, level);
                if was == 0 && level > 0 && show.scenes.get(id).is_some() {
                    scenes.on_top(id);
                }
                // Cuelijst-fader: omhoog vanaf 0 start de eerste cue, dicht = los.
                if let Some(list) = &sub.cues {
                    let lp = sub_play.entry(id).or_default();
                    if level == 0 {
                        lp.release();
                        return Ok(Changed { masters: true, ..PLAY });
                    }
                    if was == 0 && lp.current().is_none() && !list.cues.is_empty() {
                        lp.goto(list, &show.palettes, now, list.cues[0].number)?;
                        return Ok(Changed { masters: true, ..PLAY });
                    }
                }
                MASTERS
            }
            ShowCmd::Grandmaster { level } => {
                macros.fades.remove(&Fader::Grandmaster);
                *grandmaster = level;
                MASTERS
            }
            ShowCmd::Blackout { on } => {
                *blackout = on.unwrap_or(!*blackout);
                MASTERS
            }
            ShowCmd::Screens { screens } => {
                check_screens(&screens)?;
                show.screens = screens;
                SHOW
            }
            ShowCmd::RestoreBackup { name } => {
                let path = self.backup_file(&name)?;
                let new = Show::load(&path)?;
                self.backup(show, "voor-herstel");
                *show = new;
                programmer.clear();
                *playback = Playback::default();
                macros.stop(None);
                *message = Some(tr!("Back-up {name} teruggezet" => "Backup {name} restored"));
                SHOW
            }
            ShowCmd::Go => {
                playback.go(show, *rev, now)?;
                cue_smoke(show, playback, smoke, now);
                PLAY
            }
            ShowCmd::Back => {
                playback.back(show, *rev, now)?;
                smoke.armed = true;
                PLAY
            }
            ShowCmd::Pause => {
                if !playback.pause(now) {
                    return Err(tr("er loopt geen fade", "no fade is running").into());
                }
                PLAY
            }
            ShowCmd::Goto { number } => {
                playback.goto(show, *rev, now, self::number(&number)?, false)?;
                cue_smoke(show, playback, smoke, now);
                PLAY
            }
            ShowCmd::GoTo { number } => {
                playback.go_to(show, *rev, now, self::number(&number)?)?;
                cue_smoke(show, playback, smoke, now);
                PLAY
            }
            ShowCmd::TcRun { on } => {
                clock.run(on.unwrap_or(!clock.running()), now);
                NONE
            }
            ShowCmd::TcLocate { at } => {
                clock.locate(at, now);
                NONE
            }
            ShowCmd::BeatTap => {
                beat.tap(now);
                NONE
            }
            ShowCmd::Reset => {
                playback.reset(show, *rev, now, 2.0);
                smoke.armed = true;
                PLAY
            }
            ShowCmd::Check { mut fixtures, solo } => {
                fixtures.retain(|n| show.patch.fixtures.iter().any(|f| f.number == *n));
                fixtures.sort_unstable();
                fixtures.dedup();
                *check = Check { fixtures, solo };
                PROG
            }
            ShowCmd::EffectStart { preset } => {
                if programmer.selection.is_empty() {
                    return Err(tr(
                        "Kies eerst lampen voor het effect",
                        "Choose fixtures for the effect first",
                    )
                    .into());
                }
                let fixtures = programmer.selection.clone();
                effects.start(Effect::new(0, fixtures, preset), max_effect_id(show) + 1);
                *message = Some(tr!("Effect {} loopt" => "Effect {} running", preset.label()));
                PROG
            }
            ShowCmd::EffectMedia { media } => {
                if programmer.selection.is_empty() {
                    return Err(tr(
                        "Kies eerst lampen voor het beeld",
                        "Choose fixtures for the image first",
                    )
                    .into());
                }
                let m = show.media.iter().find(|m| m.id == media).ok_or(tr(
                    "dat beeld zit niet meer in de show",
                    "that image is no longer in the show",
                ))?;
                let fixtures = programmer.selection.clone();
                effects.start(Effect::with_media(0, fixtures, m), max_effect_id(show) + 1);
                *message = Some(tr!("Beeld {} loopt" => "Image {} running", m.name));
                PROG
            }
            ShowCmd::MediaAdd { name, frames } => {
                let used: usize = show.media.iter().map(|m| m.frames.size()).sum();
                if used + frames.size() > media::MAX_TOTAL {
                    return Err(tr(
                        "er zitten te veel beelden in de show; haal er eerst een weg",
                        "there are too many images in the show; remove one first",
                    )
                    .into());
                }
                let id = show.media.iter().map(|m| m.id).max().unwrap_or(0) + 1;
                let name = name.trim().chars().take(40).collect::<String>();
                let name = if name.is_empty() { tr!("Beeld {id}" => "Image {id}") } else { name };
                *message = Some(tr!("Beeld {name} toegevoegd" => "Image {name} added"));
                show.media.push(sterklicht_show::Media { id, name, frames });
                SHOW
            }
            ShowCmd::MediaRemove { id } => {
                if effects.active().iter().any(|e| shows_media(e, id)) || media_in_show(show, id) {
                    return Err(tr("dit beeld is nog in gebruik: stop het effect, of haal het uit de cue of van de fader", "this image is still in use: stop the effect, or remove it from the cue or the fader").into());
                }
                show.media.retain(|m| m.id != id);
                SHOW
            }
            ShowCmd::EffectEdit { effect } => {
                effects.edit(effect)?;
                PROG
            }
            ShowCmd::EffectAddStep { id, preset } => {
                let run =
                    effects.runs.iter_mut().find(|r| r.effect.id == id && !r.stopping).ok_or(
                        tr("dat effect loopt niet meer", "that effect is no longer running"),
                    )?;
                let fixtures = run.effect.fixtures.clone();
                let effect::Kind::Steps { steps, .. } = &mut run.effect.kind else {
                    return Err(tr("dit is geen stappen-chase", "this is not a step chase").into());
                };
                if steps.len() >= effect::MAX_STEPS {
                    return Err(tr!("hooguit {} stappen" => "at most {} steps", effect::MAX_STEPS));
                }
                let mut values = Values::new();
                match preset {
                    None => {
                        for f in &fixtures {
                            if let Some(a) = programmer.values.get(f) {
                                values.insert(*f, a.clone());
                            }
                        }
                        if values.is_empty() {
                            return Err(tr(
                                "Zet eerst een stand in de programmer voor deze lampen",
                                "First set something in the programmer for these fixtures",
                            )
                            .into());
                        }
                    }
                    Some(p) => {
                        let pr = show
                            .palettes
                            .preset(p)
                            .ok_or(tr!("preset {p} bestaat niet" => "preset {p} does not exist"))?;
                        for f in &fixtures {
                            if let Some(a) = pr.values.get(f) {
                                values.insert(
                                    *f,
                                    a.keys()
                                        .map(|k| (k.clone(), Value::Preset { preset: p }))
                                        .collect(),
                                );
                            }
                        }
                        if values.is_empty() {
                            return Err(
                                tr!("preset {p} heeft geen van deze lampen" => "preset {p} has none of these fixtures"),
                            );
                        }
                    }
                }
                steps.push(effect::Step { values });
                *message = Some(tr!("Stap {} toegevoegd" => "Step {} added", steps.len()));
                PROG
            }
            ShowCmd::EffectRemoveStep { id, index } => {
                let run =
                    effects.runs.iter_mut().find(|r| r.effect.id == id && !r.stopping).ok_or(
                        tr("dat effect loopt niet meer", "that effect is no longer running"),
                    )?;
                if let effect::Kind::Steps { steps, .. } = &mut run.effect.kind {
                    if index < steps.len() {
                        steps.remove(index);
                    }
                }
                PROG
            }
            ShowCmd::EffectStop { id } => {
                effects.stop(id);
                PROG
            }
            ShowCmd::EffectStopAll => {
                effects.stop_all();
                *message = Some(tr("Alle effecten gestopt", "All effects stopped").into());
                PROG
            }
            ShowCmd::MacroStore { id, name, steps, place } => {
                let id = show.macros.store(id, &name, steps)?;
                show.set_place(Pool::Macro, place, id);
                *message = Some(tr!("Macro {id} opgeslagen" => "Macro {id} saved"));
                SHOW
            }
            ShowCmd::MacroDelete { id } => {
                macros.stop(Some(id));
                show.macros.remove(id);
                SHOW
            }
            ShowCmd::MacroRun { id } => {
                let m = show
                    .macros
                    .get(id)
                    .ok_or_else(|| tr!("macro {id} bestaat niet" => "macro {id} does not exist"))?;
                if macros.running(id) {
                    macros.stop(Some(id));
                } else {
                    macros.start(m, now);
                }
                NONE
            }
            ShowCmd::MacroStop { id } => {
                macros.stop(id);
                NONE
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
            single: core.programmer.single.and_then(|i| core.programmer.selection.get(i).copied()),
            highlight: core.programmer.highlight,
            solo: core.programmer.solo,
            pixels: core.programmer.pixels.clone(),
            blind: core.blind,
            message,
            check: core.check.clone(),
            effects: core
                .effects
                .runs
                .iter()
                .filter(|r| !r.stopping)
                .map(|r| r.effect.clone())
                .collect(),
            undo: core.history.undo_label().map(str::to_string),
            redo: core.history.redo_label().map(str::to_string),
        }
    }

    pub fn masters(&self) -> Masters {
        self.lock().masters()
    }

    pub fn playback(&self) -> PlaybackStatus {
        let mut guard = self.lock();
        let core = &mut *guard;
        let now = Instant::now();
        let mut st = core.playback.status(&core.show, now);
        st.mib = core.playback.mib_fixtures(&core.show, core.rev, now);
        for s in &core.show.submasters.list {
            let Some(list) = &s.cues else { continue };
            if let Some(lp) = core.sub_play.get(&s.id).filter(|lp| lp.current().is_some()) {
                st.lists.insert(s.id, lp.status(list, now));
            }
        }
        st
    }

    /// De macro's die nu lopen.
    pub fn macros(&self) -> Vec<macros::RunInfo> {
        self.lock().macros.status(Instant::now())
    }

    pub fn smoke(&self) -> SmokeStatus {
        let core = self.lock();
        core.smoke.status(&core.show, Instant::now())
    }

    /// Huidige uitvoer per armatuur (voor de tegels op het scherm).
    pub fn output(&self) -> Levels {
        let mut core = self.lock();
        // Iemand wil de stand van na een wijziging: het vorige frame telt niet meer.
        core.last = None;
        core.levels(Instant::now())
    }

    /// Als [`output`](Self::output), maar zo mogelijk zonder opnieuw te rekenen:
    /// wat de uitvoer net heeft uitgerekend is recent genoeg voor de schermen.
    pub fn recent_output(&self) -> Arc<Levels> {
        let mut core = self.lock();
        let now = Instant::now();
        match &core.last {
            Some((t, l)) if now.saturating_duration_since(*t) < RECENT => l.clone(),
            _ => Arc::new(core.levels(now)),
        }
    }

    /// De uitvoer voor de schermen: waarden per lamp, en apart de kleuren van
    /// losse pixels (dat scheelt veel tekst bij lange strips).
    pub fn screen(&self, levels: &Levels) -> (Levels, PixelColors) {
        let core = self.lock();
        let mut pixels = PixelColors::new();
        let mut out = Levels::new();
        for (n, attrs) in levels {
            let colors = has_pixels(attrs)
                .then(|| core.show.patch.get(*n))
                .flatten()
                .and_then(|r| sterklicht_show::render::pixel_colors(r.mode, attrs));
            let attrs = match colors {
                Some(c) => {
                    pixels.insert(*n, c);
                    let whole = attrs.iter().take_while(|(a, _)| a.pixel().is_none());
                    whole.map(|(a, v)| (a.clone(), *v)).collect()
                }
                None => attrs.clone(),
            };
            out.insert(*n, attrs);
        }
        (out, pixels)
    }

    /// Preview: hoe een cue eruitziet, zonder hem af te spelen. Staat Blind
    /// aan, dan ligt de programmer eroverheen (waar je blind aan werkt).
    pub fn preview(&self, number: &str) -> Result<Levels, String> {
        let core = self.lock();
        let n: sterklicht_show::CueNumber = number.trim().parse()?;
        let i = core
            .show
            .cues
            .index_of(n)
            .ok_or_else(|| tr!("cue {n} bestaat niet" => "cue {n} does not exist"))?;
        let mut out = Playback::cue_levels(&core.show, Some(i));
        if core.blind {
            let prog = core.show.palettes.resolve_all(&core.programmer.values);
            out = combine(&out, &prog);
        }
        Ok(out)
    }
}

/// Per lamp de kleur van elke pixel ("#rrggbb").
pub type PixelColors = BTreeMap<u32, Vec<String>>;

/// Laat een fader in `seconds` naar `percent` lopen.
/// De scènes van een show die dichtgaat, horen niet bij de volgende.
fn close_scenes(
    show: &Show,
    levels: &mut BTreeMap<u32, u16>,
    play: &mut BTreeMap<u32, ListPlayback>,
) {
    for b in &show.scenes.buttons {
        levels.remove(&b.sub);
        play.remove(&b.sub);
    }
}

fn start_fade(
    core: &mut Core,
    owner: u32,
    fader: Fader,
    from: u16,
    percent: f64,
    seconds: f64,
    now: Instant,
) {
    let to = macros::level_of(percent);
    core.macros.fades.insert(fader, Fade { owner, from, to, start: now, seconds });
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
    show.stage.renumber(from, to);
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
    if let Some(x) = show.parked.remove(&from) {
        show.parked.insert(to, x);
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

/// Zet de waarden van lamp `n` om naar een nieuwe modus, ook in de programmer.
fn convert_fixture(
    show: &mut Show,
    programmer: &mut Programmer,
    n: u32,
    old: &sterklicht_show::Mode,
    new: &sterklicht_show::Mode,
) -> sterklicht_show::SwapStats {
    let mut st = sterklicht_show::swap::convert_show(show, n, old, new);
    if let Some(m) = programmer.values.get_mut(&n) {
        st.add(sterklicht_show::swap::convert(m, old, new));
    }
    st
}

fn swap_message(count: usize, st: sterklicht_show::SwapStats) -> String {
    let mut s = if count == 1 {
        tr("Armatuur gewisseld", "Fixture swapped").to_string()
    } else {
        tr!("{count} armaturen gewisseld" => "{count} fixtures swapped")
    };
    if st.converted > 0 {
        s += &tr!("; {} waarden omgezet" => "; {} values converted", st.converted);
    }
    if st.unmatched > 0 {
        s += &tr!("; {} vakken zonder gelijke naam (ongewijzigd)" => "; {} slots without a matching name (unchanged)", st.unmatched);
    }
    if st.unused > 0 {
        s += &tr!("; {} waarden doen niets meer op deze lamp" => "; {} values no longer do anything on this fixture", st.unused);
    }
    s
}

/// Voeg een profiel toe (of vervang het). Gepatchte armaturen van dit type
/// moeten daarna nog passen (meer kanalen = mogelijk overlap).
fn add_type_checked(
    show: &mut Show,
    t: sterklicht_show::FixtureType,
    universes: u16,
    message: &mut Option<String>,
) -> Result<(), String> {
    let name = t.name.clone();
    let key = t.key.clone();
    let before = show.patch.clone();
    show.patch.add_type(t)?;
    let users: Vec<_> = show.patch.fixtures.iter().filter(|f| f.type_key == key).cloned().collect();
    for f in users {
        if let Err(e) = show.patch.check(&f, universes, Some(f.number)) {
            show.patch = before;
            return Err(
                tr!("armatuur {} past niet meer: {e}" => "fixture {} no longer fits: {e}", f.number),
            );
        }
    }
    *message = Some(tr!("Profiel \"{name}\" toegevoegd" => "Profile \"{name}\" added"));
    Ok(())
}

/// Tijd als "2026-12-06_14-05-09" (UTC), zonder extra bibliotheek.
pub fn timestamp(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Van dagen sinds 1970 naar jaar-maand-dag (algoritme van Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn check_screens(screens: &[Screen]) -> Result<(), String> {
    if screens.is_empty() || screens.len() > 6 {
        return Err(tr("kies 1 tot 6 schermen", "choose 1 to 6 screens").into());
    }
    for (i, s) in screens.iter().enumerate() {
        if s.id != i as u32 + 1 {
            return Err(tr(
                "schermen moeten genummerd zijn vanaf 1",
                "screens must be numbered from 1",
            )
            .into());
        }
        if s.tabs.is_empty() {
            return Err(tr!("scherm {} heeft geen tabbladen" => "screen {} has no tabs", s.id));
        }
        if let Some(t) = s.tabs.iter().find(|t| !TABS.contains(&t.as_str())) {
            return Err(tr!("onbekend tabblad \"{t}\"" => "unknown tab \"{t}\""));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Masters {
    pub grandmaster: u16,
    pub blackout: bool,
    /// Alleen submasters die boven 0 staan.
    pub subs: BTreeMap<u32, u16>,
    /// Snelheid van alle effecten (1 = normaal).
    pub fx_speed: f64,
    /// Snelheid van de effecten per submaster (alleen als die niet 1 is).
    pub sub_speed: BTreeMap<u32, f64>,
    pub scenes: SceneInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubInfo {
    pub id: u32,
    pub name: String,
    pub fixtures: Vec<u32>,
    pub effects: Vec<EffectTag>,
    /// Alleen bij een cuelijst-fader: zijn cues.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cues: Option<Vec<SubCueInfo>>,
    /// Alleen bij een groepsmaster: de groep.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubCueInfo {
    pub number: CueNumber,
    pub label: String,
    pub fade_in: f64,
    pub fade_out: f64,
    pub delay: f64,
    pub trigger: sterklicht_show::Trigger,
}

/// Stand van een groepsmaster: vol zolang hij niet is verschoven.
fn group_level(levels: &BTreeMap<u32, u16>, id: u32) -> u16 {
    levels.get(&id).copied().unwrap_or(FULL)
}

/// De cuelijst van een cuelijst-fader.
fn sub_list(show: &Show, id: u32) -> Result<&sterklicht_show::CueList, String> {
    show.submasters
        .get(id)
        .ok_or_else(|| tr!("submaster {id} bestaat niet" => "submaster {id} does not exist"))?
        .cues
        .as_ref()
        .ok_or_else(|| tr!("submaster {id} is geen cuelijst-fader" => "submaster {id} is not a cue list fader"))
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
    /// Hoeken en standen uit het profiel, voor de 3D-weergave.
    pub optics: sterklicht_show::Optics,
    pub controls: Vec<ControlInfo>,
    /// Lampen met pixels: plek van elke pixel in meters vanaf het midden
    /// (naar rechts, naar achteren) bij draaiing 0.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pixels: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CueInfo {
    pub number: CueNumber,
    pub label: String,
    pub fade_in: f64,
    pub fade_out: f64,
    pub delay: f64,
    pub changes: usize,
    /// Wat deze cue zelf zet (per lamp per attribuut), voor de kleuren in de
    /// lijstweergave: gewijzigd in deze cue of getrackt uit een eerdere.
    pub values: Values,
    /// Effecten die in deze cue beginnen.
    pub effects: Vec<EffectTag>,
    pub effects_off: bool,
    pub smoke: Option<CueSmoke>,
    pub trigger: sterklicht_show::Trigger,
    pub times: sterklicht_show::GroupTimes,
    pub parts: Vec<sterklicht_show::Part>,
    pub scene: String,
    pub note: String,
}

/// Een effect in een cue of op een submaster, voor de lijst op het scherm.
#[derive(Debug, Clone, Serialize)]
pub struct EffectTag {
    pub id: u32,
    pub name: String,
    /// Loopt op de maat: zoveel tellen per rondje.
    pub beats: Option<f64>,
}

fn effect_tags(list: &[Effect]) -> Vec<EffectTag> {
    list.iter().map(|e| EffectTag { id: e.id, name: e.name.clone(), beats: e.beats }).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetInfo {
    pub id: u32,
    pub name: String,
    pub kind: PresetKind,
    pub fixtures: Vec<u32>,
    /// Kleur om op de knop te tonen (alleen bij kleurpresets), als "#rrggbb".
    pub swatch: Option<String>,
    /// Waarden van hooguit [`SAMPLE`] lampen, voor het tekeningetje op de tegel.
    pub sample: BTreeMap<u32, BTreeMap<Attribute, u16>>,
}

/// Zoveel lampen per preset gaan mee voor het tekeningetje.
const SAMPLE: usize = 8;

/// Een paar lampen, gelijk verdeeld over de preset, zonder losse pixels.
fn sample(values: &Levels) -> BTreeMap<u32, BTreeMap<Attribute, u16>> {
    let step = values.len().div_ceil(SAMPLE).max(1);
    let whole = |m: &BTreeMap<Attribute, u16>| {
        m.iter().filter(|(a, _)| *a.base() == **a).map(|(a, v)| (a.clone(), *v)).collect()
    };
    values.iter().step_by(step).map(|(f, m)| (*f, whole(m))).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct ShowData {
    pub name: String,
    pub types: Vec<TypeInfo>,
    pub fixtures: Vec<FixtureInfo>,
    pub groups: Vec<sterklicht_show::FixtureGroup>,
    pub presets: Vec<PresetInfo>,
    /// Vaste plekken in de rasters op Presets.
    pub places: sterklicht_show::Places,
    pub cues: Vec<CueInfo>,
    pub submasters: Vec<SubInfo>,
    pub tapes: sterklicht_show::Tapes,
    pub scenes: sterklicht_show::Scenes,
    pub screens: Vec<Screen>,
    pub stage: sterklicht_show::Stage,
    pub mib: sterklicht_show::MoveInBlack,
    pub macros: Vec<Macro>,
    pub media: Vec<MediaInfo>,
    /// Nummers van de geparkeerde lampen.
    pub parked: Vec<u32>,
}

/// Een foto of GIF; het plaatje zelf staat op `/beeld/{id}`.
#[derive(Debug, Clone, Serialize)]
pub struct MediaInfo {
    pub id: u32,
    pub name: String,
    pub frames: usize,
    pub seconds: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgrammerData {
    pub selection: Vec<u32>,
    pub values: Values,
    /// Volgende/vorige: de ene lamp waar je nu aan werkt.
    pub single: Option<u32>,
    pub highlight: bool,
    pub solo: bool,
    /// Gekozen pixels (leeg = de hele lamp).
    pub pixels: Vec<u16>,
    /// Blind: de programmer komt niet op het toneel.
    pub blind: bool,
    pub message: Option<String>,
    pub check: Check,
    /// Lopende effecten.
    pub effects: Vec<Effect>,
    /// Wat Ongedaan maken en Opnieuw zouden terugdraaien (voor de knoppen).
    pub undo: Option<String>,
    pub redo: Option<String>,
}

fn swatch(values: &Levels) -> Option<String> {
    let attrs = values.values().next()?;
    let get = |a: Attribute| {
        // Een preset met alleen losse pixels: de kleur van de eerste pixel.
        let v = attrs.get(&a).or_else(|| attrs.iter().find(|(k, _)| *k.base() == a).map(|x| x.1));
        v.map(|v| (*v >> 8) as f64)
    };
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
            pixels: r.mode.pixel_offsets(),
            optics: r.kind.optics.clone(),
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
            sample: sample(&p.values),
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
            values: c.values.clone(),
            effects: effect_tags(&c.effects),
            effects_off: c.effects_off,
            smoke: c.smoke,
            trigger: c.trigger,
            times: c.times,
            parts: c.parts.clone(),
            scene: c.scene.clone(),
            note: c.note.clone(),
        })
        .collect();
    ShowData {
        name: show.name.clone(),
        types,
        fixtures,
        groups: show.palettes.groups.clone(),
        presets,
        places: show.places.clone(),
        cues,
        tapes: show.tapes.clone(),
        scenes: show.scenes.clone(),
        submasters: show
            .submasters
            .list
            .iter()
            .map(|s| SubInfo {
                id: s.id,
                name: s.name.clone(),
                group: s.group,
                fixtures: match &s.cues {
                    Some(l) => l
                        .cues
                        .iter()
                        .flat_map(|c| c.values.keys().copied())
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .collect(),
                    None => match s.group.and_then(|g| show.palettes.group(g)) {
                        Some(g) => g.fixtures.clone(),
                        None => s.values.keys().copied().collect(),
                    },
                },
                effects: effect_tags(&s.effects),
                cues: s.cues.as_ref().map(|l| {
                    l.cues
                        .iter()
                        .map(|c| SubCueInfo {
                            number: c.number,
                            label: c.label.clone(),
                            fade_in: c.fade_in,
                            fade_out: c.fade_out,
                            delay: c.delay,
                            trigger: c.trigger,
                        })
                        .collect()
                }),
            })
            .collect(),
        screens: show.screens.clone(),
        stage: show.stage.clone(),
        mib: show.mib,
        macros: show.macros.list.clone(),
        media: show
            .media
            .iter()
            .map(|m| MediaInfo {
                id: m.id,
                name: m.name.clone(),
                frames: m.frames.delays.len(),
                seconds: m.frames.seconds(),
            })
            .collect(),
        parked: show.parked.keys().copied().collect(),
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
    fn eigen_armatuur_maken_en_wijzigen() {
        let c = control();
        let par = r#"{"op":"save_type","key":null,"fixture_type":{"key":"","manufacturer":"Acme","name":"Par 7",
            "categories":["Color Changer"],"modes":[{"name":"4-kanaals","channels":[
            {"name":"Dimmer","attribute":"dimmer"},{"name":"Rood","attribute":"red","default":65535},
            {"name":"Groen","attribute":"green","default":65535},{"name":"Strobe","attribute":"shutter",
             "ranges":[{"name":"Open","value":0},{"name":"Strobe","value":128}]}]}]}}"#;
        c.apply(cmd(par)).unwrap();
        let key = "eigen/acme-par-7";
        assert!(c.lock().show.patch.kind(key).is_some());
        // Nog een keer: krijgt een eigen sleutel.
        c.apply(cmd(par)).unwrap();
        assert!(c.lock().show.patch.kind("eigen/acme-par-7-2").is_some());
        // Patchen en gebruiken.
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"eigen/acme-par-7","mode":"4-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":2,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":5}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ vol"}"#)).unwrap();
        let mut frames = vec![(1u16, [0u8; CHANNELS])];
        c.renderer().render(Instant::now(), &mut frames);
        assert_eq!(&frames[0].1[..4], &[255, 255, 255, 0]);
        // Een kanaal erbij zou over armatuur 2 heen vallen: geweigerd, type blijft gelijk.
        let bigger = par
            .replace(
                r#"{"name":"Dimmer","attribute":"dimmer"},"#,
                r#"{"name":"Dimmer","attribute":"dimmer"},{"name":"Blauw","attribute":"blue"},"#,
            )
            .replace(r#""key":null"#, r#""key":"eigen/acme-par-7""#);
        let e = c.apply(cmd(&bigger)).unwrap_err();
        assert!(e.contains("armatuur 1 past niet meer"), "{e}");
        assert_eq!(c.lock().show.patch.kind(key).unwrap().modes[0].footprint(), 4);
        // Ingebouwd type wijzigen mag niet; fouten in het type worden uitgelegd.
        let builtin = par.replace(r#""key":null"#, r#""key":"sterklicht/dimmer""#);
        assert!(c.apply(cmd(&builtin)).is_err());
        let twice = par.replace(r#""attribute":"green""#, r#""attribute":"red""#);
        assert!(c.apply(cmd(&twice)).unwrap_err().contains("twee keer"));
        let fine = par.replace(
            r#"{"name":"Dimmer","attribute":"dimmer"}"#,
            r#"{"name":"Pan fijn","attribute":"pan","fine":true}"#,
        );
        assert!(c.apply(cmd(&fine)).unwrap_err().contains("fijn-kanaal"));
    }

    #[test]
    fn ongedaan_maken_en_opnieuw() {
        let c = control();
        let dim = r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#;
        c.apply(cmd(dim)).unwrap();
        c.apply(cmd(r#"{"op":"select","fixtures":[1,2]}"#)).unwrap();
        // Slepen aan een schuif: veel waarden, samen één stap.
        for v in [1000, 20000, 40000] {
            c.apply(cmd(&format!(r#"{{"op":"set","attr":"dimmer","value":{v}}}"#))).unwrap();
        }
        c.apply(cmd(r#"{"op":"record","number":"1","mode":"track"}"#)).unwrap();
        assert_eq!(c.lock().show.cues.cues.len(), 1);
        assert_eq!(c.programmer().undo.as_deref(), Some("cue opnemen"));
        // Afspelen telt niet mee.
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert!(c.lock().show.cues.cues.is_empty());
        assert_eq!(c.programmer().redo.as_deref(), Some("cue opnemen"));
        // De drie waarden in één keer terug.
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert!(c.lock().programmer.values.is_empty());
        assert_eq!(c.lock().programmer.selection, vec![1, 2]);
        // Opnieuw doen.
        c.apply(cmd(r#"{"op":"redo"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"redo"}"#)).unwrap();
        assert_eq!(c.lock().show.cues.cues.len(), 1);
        assert!(c.apply(cmd(r#"{"op":"redo"}"#)).is_err());
        // Een nieuwe wijziging wist Opnieuw.
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"clear"}"#)).unwrap();
        assert!(c.programmer().redo.is_none());
        // Een mislukt commando maakt geen stap.
        let before = c.programmer().undo;
        assert!(c.apply(cmd(r#"{"op":"delete_cue","number":"9"}"#)).is_err());
        assert_eq!(c.programmer().undo, before);
    }

    #[test]
    fn cue_volgt_vanzelf() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        for (n, v) in [("1", "50"), ("2", "vol")] {
            c.apply(cmd(&format!(r#"{{"op":"command","text":"1 @ {v}"}}"#))).unwrap();
            c.apply(cmd(&format!(r#"{{"op":"record","number":"{n}","mode":"track"}}"#))).unwrap();
        }
        c.apply(cmd(r#"{"op":"edit_cue","number":"1","fade_in":0}"#)).unwrap();
        c.apply(cmd(
            r#"{"op":"edit_cue","number":"2","fade_in":0,"trigger":{"kind":"wait","seconds":0.2},
            "times":{"color":{"fade":2,"delay":1}}}"#,
        ))
        .unwrap();
        let cue2 = c.data().cues[1].clone();
        assert_eq!(cue2.trigger, sterklicht_show::Trigger::Wait { seconds: 0.2 });
        assert_eq!(cue2.times.color.unwrap().fade, 2.0);
        assert!(c
            .apply(cmd(r#"{"op":"edit_cue","number":"2","trigger":{"kind":"wait","seconds":-1}}"#))
            .is_err());
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"reset"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"go"}"#)).unwrap();
        let t = Instant::now();
        let mut frames = vec![(1u16, [0u8; CHANNELS])];
        c.renderer().render(t, &mut frames);
        assert_eq!(c.playback().current, Some("1".parse().unwrap()));
        assert_eq!(c.playback().auto, Some(sterklicht_show::Trigger::Wait { seconds: 0.2 }));
        c.renderer().render(t + Duration::from_millis(300), &mut frames);
        assert_eq!(c.playback().current, Some("2".parse().unwrap()));
    }

    #[test]
    fn van_patch_tot_cue() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 2 @ 50"}"#)).unwrap();
        assert!(c.programmer().message.unwrap().contains("50%"));
        // Uitvoer: 1 en 2 op 50%.
        let mut frames = vec![(1u16, [0u8; CHANNELS]), (2u16, [0u8; CHANNELS])];
        c.renderer().render(Instant::now(), &mut frames);
        assert_eq!(&frames[0].1[..3], &[128, 128, 0]);
        // Het uitvoerscherm ziet hetzelfde als wat naar buiten ging.
        let shown = c.dmx_out();
        assert_eq!(shown.len(), 2);
        assert_eq!(&shown[0][..3], &[128, 128, 0]);
        // Opnemen als cue 1: programmer leeg, licht blijft gelijk.
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        assert!(c.lock().programmer.is_empty());
        assert_eq!(c.playback().current, Some("1".parse().unwrap()));
        let mut frames = vec![(1u16, [0u8; CHANNELS])];
        c.renderer().render(Instant::now(), &mut frames);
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
    fn rook_en_haze() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/rook-1","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":2,"type_key":"sterklicht/hazer-2","mode":"2-kanaals","universe":1,"address":2}}"#)).unwrap();
        let fog = |l: &Levels, f: u32| l[&f][&Attribute::Fog];
        let from_pct = sterklicht_show::values::from_percent;
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // Stoot (80%, 4 s) op de rookmachine, ook bij blackout; de hazer niet.
        c.apply(cmd(r#"{"op":"blackout","on":true}"#)).unwrap();
        c.lock().smoke.burst(Burst { level: 80.0, seconds: 4.0 }, t0).unwrap();
        let l = c.lock().levels(at(1000));
        assert_eq!(fog(&l, 1), from_pct(80.0));
        assert_eq!(fog(&l, 2), 0, "stoot is voor de rookmachine");
        assert!(c.smoke().burst_left.is_some());
        assert_eq!(fog(&c.lock().levels(at(4100)), 1), 0, "na 4 s vanzelf uit");
        // Haze-timer: 5 s aan, elke 60 s, op de hazer.
        c.lock().smoke.timer(Some(Timer { level: 40.0, on: 5.0, every: 60.0 }), at(5000)).unwrap();
        assert_eq!(fog(&c.lock().levels(at(6000)), 2), from_pct(40.0));
        assert_eq!(fog(&c.lock().levels(at(11000)), 2), 0);
        assert_eq!(fog(&c.lock().levels(at(66000)), 2), from_pct(40.0), "volgende ronde");
        // Noodstop wint van alles en wist de timer.
        c.apply(cmd(r#"{"op":"smoke_stop","on":true}"#)).unwrap();
        assert_eq!(fog(&c.lock().levels(at(66100)), 2), 0);
        assert!(c.apply(cmd(r#"{"op":"smoke_burst"}"#)).is_err());
        c.apply(cmd(r#"{"op":"smoke_stop","on":false}"#)).unwrap();
        assert_eq!(fog(&c.lock().levels(at(66200)), 2), 0, "timer is weg");
        c.apply(cmd(r#"{"op":"blackout","on":false}"#)).unwrap();

        // Haze-niveau in een cue: pas na GO (niet na het starten), en Stellen
        // raakt het niet. De hazer mag lang aan, de rookmachine niet.
        c.apply(cmd(r#"{"op":"command","text":"1 thru 2"}"#)).unwrap();
        c.apply(ShowCmd::Set { attr: Attribute::Fog, value: from_pct(30.0) }).unwrap();
        c.apply(cmd(r#"{"op":"record","number":"1","mode":"track"}"#)).unwrap();
        c.lock().smoke.armed = false;
        let t1 = Instant::now();
        let l = c.lock().levels(t1);
        assert_eq!((fog(&l, 1), fog(&l, 2)), (0, 0), "na het starten nog geen rook");
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        let later = |s: u64| t1 + Duration::from_secs(s);
        let l = c.lock().levels(later(5));
        assert_eq!((fog(&l, 1), fog(&l, 2)), (from_pct(30.0), from_pct(30.0)));
        c.apply(cmd(r#"{"op":"check","fixtures":[2],"solo":true}"#)).unwrap();
        assert_eq!(fog(&c.lock().levels(later(6)), 2), from_pct(30.0), "Stellen raakt rook niet");
        c.apply(cmd(r#"{"op":"check","fixtures":[]}"#)).unwrap();
        let l = c.lock().levels(later(40));
        assert_eq!(fog(&l, 1), 0, "rookmachine na 30 s vanzelf uit");
        assert_eq!(fog(&l, 2), from_pct(30.0), "hazer blijft aan");
        assert!(c.smoke().note.unwrap().contains("vanzelf uit"));

        // Stoot in een cue: start bij GO.
        // "@" raakt geen rook ("alles vol" zet geen rookmachine aan).
        assert!(
            c.apply(cmd(r#"{"op":"command","text":"1 @ 100"}"#)).is_err()
                || c.programmer().values.is_empty()
        );
        c.apply(ShowCmd::SetOne { fixture: 1, attr: Attribute::Fog, value: 0 }).unwrap();
        c.apply(cmd(r#"{"op":"record","number":"2","mode":"track"}"#)).unwrap();
        c.apply(cmd(
            r#"{"op":"cue_smoke","number":"2","smoke":{"burst":{"level":100,"seconds":3}}}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"goto","number":"1"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"go"}"#)).unwrap();
        assert_eq!(c.smoke().burst_left.map(|s| s > 2.0), Some(true));
    }

    #[test]
    fn effect_in_cue_en_op_submaster() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"chase"}"#)).unwrap();
        let dim = |l: &Levels, f: u32| l[&f][&Attribute::Dimmer];
        let t0 = Instant::now();
        {
            let mut core = c.lock();
            core.levels(t0);
            let l = core.levels(t0 + Duration::from_millis(1100));
            assert_eq!(dim(&l, 1), FULL);
        }
        // Opnemen zonder waarden in de programmer: het effect gaat de cue in
        // en loopt zonder hapering door.
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        assert!(c.programmer().effects.is_empty());
        let data = show_data(&c.lock().show);
        assert_eq!(data.cues[0].effects.len(), 1);
        {
            let mut core = c.lock();
            let l = core.levels(t0 + Duration::from_millis(1350));
            assert_eq!(dim(&l, 2), FULL, "loopt door: lamp 2");
            assert_eq!(dim(&l, 1), 0);
        }
        // Cue 2 zonder effect: het effect trackt door.
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4 @ 0"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":null,"mode":"track"}"#)).unwrap();
        {
            let mut core = c.lock();
            let l = core.levels(t0 + Duration::from_millis(1600));
            assert_eq!(dim(&l, 3), FULL, "trackt door in cue 2");
        }
        // Cue 2 op "effecten uit": weg na de fade van het effect.
        c.apply(cmd(r#"{"op":"edit_cue","number":"2","effects_off":true}"#)).unwrap();
        {
            let mut core = c.lock();
            core.levels(t0 + Duration::from_millis(1700));
            let l = core.levels(t0 + Duration::from_millis(2800));
            assert!((1..=4).all(|f| dim(&l, f) == 0));
            assert!(core.cue_fx.runs.is_empty());
        }
        // Op een submaster: de fader is de sterkte.
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"strobe"}"#)).unwrap();
        let fx_id = c.programmer().effects[0].id;
        assert!(fx_id > data.cues[0].effects[0].id, "nieuw id, botst niet met de cue");
        c.apply(cmd(r#"{"op":"store_sub","id":1,"name":"Knipper","merge":false}"#)).unwrap();
        assert_eq!(show_data(&c.lock().show).submasters[0].effects.len(), 1);
        c.apply(cmd(r#"{"op":"sub_level","id":1,"level":32768}"#)).unwrap();
        let mut core = c.lock();
        let mut top = 0;
        for ms in (0..1000).step_by(50) {
            let l = core.levels(t0 + Duration::from_millis(3000 + ms));
            top = top.max(dim(&l, 1));
        }
        assert!((32000..=33000).contains(&top), "half: {top}");
    }

    #[test]
    fn effect_loopt_zwelt_aan_en_stopt() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#)).unwrap();
        assert!(
            c.apply(cmd(r#"{"op":"effect_start","preset":"chase"}"#)).is_err(),
            "eerst lampen kiezen"
        );
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"chase"}"#)).unwrap();
        let fx = c.programmer().effects;
        assert_eq!(fx.len(), 1);
        assert_eq!(fx[0].fixtures, [1, 2, 3, 4]);
        let t0 = Instant::now();
        let dim = |l: &Levels, f: u32| {
            l.get(&f).and_then(|a| a.get(&Attribute::Dimmer)).copied().unwrap_or(0)
        };
        {
            let mut core = c.lock();
            core.levels(t0);
            // Na 1,1 s (fade 1 s, 60 BPM): volledig aan, lamp 1 is weer aan de beurt.
            let l = core.levels(t0 + Duration::from_millis(1100));
            assert_eq!(dim(&l, 1), FULL);
            assert_eq!(dim(&l, 2), 0);
            let l = core.levels(t0 + Duration::from_millis(1350));
            assert_eq!(dim(&l, 2), FULL, "een kwart rondje later: lamp 2");
        }
        // Sneller zetten: geen sprong terug naar het begin.
        let mut e = fx[0].clone();
        e.bpm = 120.0;
        c.apply(ShowCmd::EffectEdit { effect: e }).unwrap();
        assert_eq!(c.programmer().effects[0].bpm, 120.0);
        // Stoppen zakt weg in de fadetijd en verdwijnt dan.
        c.apply(cmd(r#"{"op":"effect_stop_all"}"#)).unwrap();
        assert!(c.programmer().effects.is_empty());
        let mut core = c.lock();
        core.levels(t0 + Duration::from_millis(1400));
        let l = core.levels(t0 + Duration::from_millis(2500));
        assert!((1..=4).all(|f| dim(&l, f) == 0));
        assert!(core.effects.runs.is_empty());
    }

    #[test]
    fn effect_op_de_maat() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"chase"}"#)).unwrap();
        let mut e = c.programmer().effects[0].clone();
        (e.beats, e.fade) = (Some(4.0), 0.0);
        c.apply(ShowCmd::EffectEdit { effect: e.clone() }).unwrap();
        let ms = Duration::from_millis;
        let mut core = c.lock();
        let t0 = Instant::now() + ms(1000);
        // Vier tikken op 100 BPM: elke tel een lamp verder, te beginnen bij de 1.
        (0..4).for_each(|i| core.beat.tap(t0 + ms(600 * i)));
        let lit = |core: &mut Core, at: u64| -> Vec<u32> {
            let l = core.levels(t0 + ms(at));
            (1..=4).filter(|f| l.get(f).is_some_and(|a| a[&Attribute::Dimmer] > 0)).collect()
        };
        core.levels(t0 + ms(1900));
        for beat in 4..12u64 {
            assert_eq!(lit(&mut core, 600 * beat + 20), [beat as u32 % 4 + 1], "tel {beat}");
            assert_eq!(lit(&mut core, 600 * beat + 580), [beat as u32 % 4 + 1], "tel {beat}");
        }
        // Dubbel zo snel met de snelheidsfader blijft op de maat.
        core.fx_speed = 1.9;
        assert_eq!(lit(&mut core, 600 * 12 + 20), [1]);
        assert_eq!(lit(&mut core, 600 * 12 + 320), [2]);
        core.fx_speed = 1.0;
        // Een nieuwe 1.
        core.beat.tap(t0 + ms(600 * 14));
        assert_eq!(lit(&mut core, 600 * 14 + 20), [1]);
        // Een stappen-chase begint bij stap 1, waar in de maat hij ook start.
        drop(core);
        e.kind = effect::Kind::Steps {
            steps: Vec::new(),
            mode: effect::StepMode::Forward,
            once: true,
            crossfade: 0.0,
        };
        e.beats = Some(1.0);
        let mut fx = Effects::default();
        fx.start(e, 1);
        let core = c.lock();
        let phase = |fx: &mut Effects, at: u64| {
            fx.advance(t0 + ms(600 * 14 + at), &core.beat, &|_| 1.0);
            fx.runs[0].phase
        };
        assert!((phase(&mut fx, 600 * 7 + 60) - 0.1).abs() < 1e-6);
        assert!((phase(&mut fx, 600 * 9) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn stappen_chase_opbouwen() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 3"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"steps"}"#)).unwrap();
        let id = c.programmer().effects[0].id;
        let add =
            |extra: &str| c.apply(cmd(&format!(r#"{{"op":"effect_add_step","id":{id}{extra}}}"#)));
        assert!(add("").is_err(), "programmer is nog leeg");
        c.apply(cmd(r#"{"op":"command","text":"1 @ 100"}"#)).unwrap();
        add("").unwrap();
        c.apply(cmd(r#"{"op":"clear"}"#)).unwrap_or_default();
        // Clear stopt ook de effecten: opnieuw beginnen en via presets.
        c.apply(cmd(r#"{"op":"command","text":"1 thru 3"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_start","preset":"steps"}"#)).unwrap();
        let id = c.programmer().effects[0].id;
        c.apply(cmd(r#"{"op":"command","text":"2 @ 100"}"#)).unwrap();
        c.apply(cmd(
            r#"{"op":"store_preset","id":3,"name":"Twee","kind":"intensity","merge":false}"#,
        ))
        .unwrap();
        c.apply(cmd(&format!(r#"{{"op":"effect_add_step","id":{id},"preset":3}}"#))).unwrap();
        c.apply(cmd(&format!(r#"{{"op":"effect_add_step","id":{id}}}"#))).unwrap();
        let fx = &c.programmer().effects[0];
        let effect::Kind::Steps { steps, .. } = &fx.kind else { panic!() };
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].values[&2][&Attribute::Dimmer], Value::Preset { preset: 3 });
        c.apply(cmd(&format!(r#"{{"op":"effect_remove_step","id":{id},"index":0}}"#))).unwrap();
        let fx = &c.programmer().effects[0];
        let effect::Kind::Steps { steps, .. } = &fx.kind else { panic!() };
        assert_eq!(steps.len(), 1);
    }

    #[test]
    fn lampen_stellen_los_van_de_show() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 3 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"check","fixtures":[2,99],"solo":true}"#)).unwrap();
        let out = c.output();
        assert_eq!(out[&2][&Attribute::Dimmer], FULL, "lamp 2 vol");
        assert_eq!(out[&1][&Attribute::Dimmer], 0, "de rest uit");
        assert_eq!(out[&3][&Attribute::Dimmer], 0);
        assert_eq!(c.lock().check.fixtures, vec![2], "onbekende lamp valt weg");
        // Zonder solo blijft de rest zoals de show hem heeft.
        c.apply(cmd(r#"{"op":"check","fixtures":[2]}"#)).unwrap();
        assert_eq!(c.output()[&1][&Attribute::Dimmer], sterklicht_show::values::from_percent(50.0));
        // Stoppen: alles weer als voorheen, de programmer is niet veranderd.
        c.apply(cmd(r#"{"op":"check"}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], sterklicht_show::values::from_percent(50.0));
        assert!(c.programmer().check.fixtures.is_empty());
    }

    #[test]
    fn highlight_volgende_en_fan() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 thru 3 @ 20"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"set","attr":"red","value":0}"#)).unwrap();
        c.apply(cmd(r#"{"op":"step","dir":1}"#)).unwrap();
        c.apply(cmd(r#"{"op":"step","dir":1}"#)).unwrap();
        assert_eq!(c.programmer().single, Some(2));
        c.apply(cmd(r#"{"op":"highlight"}"#)).unwrap();
        let out = c.output();
        assert_eq!(out[&2][&Attribute::Dimmer], FULL, "lamp 2 vol");
        assert_eq!(out[&2][&Attribute::Green], FULL, "open wit");
        assert_eq!(out[&2][&Attribute::Red], 0, "maar de programmer gaat voor");
        assert_eq!(out[&1][&Attribute::Dimmer], sterklicht_show::values::from_percent(20.0));
        // Highlight komt niet in de programmer en dus niet in een cue.
        assert_eq!(
            c.programmer().values[&2][&Attribute::Dimmer],
            Value::Raw(sterklicht_show::values::from_percent(20.0))
        );
        c.apply(cmd(r#"{"op":"highlight","on":false}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], sterklicht_show::values::from_percent(20.0));
        // Terug naar allemaal en een fan.
        c.apply(cmd(r#"{"op":"step","dir":0}"#)).unwrap();
        c.apply(cmd(r#"{"op":"fan","attr":"dimmer","from":0,"to":1000}"#)).unwrap();
        let p = c.programmer();
        assert_eq!(p.values[&1][&Attribute::Dimmer], Value::Raw(0));
        assert_eq!(p.values[&2][&Attribute::Dimmer], Value::Raw(500));
        assert_eq!(p.values[&3][&Attribute::Dimmer], Value::Raw(1000));
        assert!(c.apply(cmd(r#"{"op":"fan","attr":"pan","from":0,"to":1}"#)).is_err());
    }

    #[test]
    fn ledstrip_met_losse_pixels() {
        let c = ShowControl::new(Show::default(), None, 1);
        let run = |j: &str| c.apply(serde_json::from_str(j).unwrap());
        run(r#"{"op":"add_strip","pixels":4,"order":"GRB","length_cm":100}"#).unwrap();
        assert!(run(r#"{"op":"add_strip","pixels":200,"order":"RGB","length_cm":100}"#).is_err());
        run(r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"strip/4-grb-100",
            "mode":"12-kanaals","universe":1,"address":1}}"#)
        .unwrap();
        let f = &c.data().fixtures[0];
        assert_eq!((f.pixels.len(), f.controls.len()), (4, 4), "bediening van de hele lamp");
        run(r#"{"op":"select","fixtures":[1]}"#).unwrap();
        run(r#"{"op":"set","attr":"dimmer","value":65535}"#).unwrap();
        run(r#"{"op":"select_pixels","pixels":[2]}"#).unwrap();
        run(r#"{"op":"set","attr":"red","value":0}"#).unwrap();
        run(r#"{"op":"record","number":"1","mode":"track"}"#).unwrap();
        run(r#"{"op":"goto","number":"1","snap":true}"#).unwrap();
        // De schermen krijgen de pixels als kleuren, niet als losse waarden.
        let (levels, pixels) = c.screen(&c.output());
        assert_eq!(pixels[&1], ["#ffffff", "#00ffff", "#ffffff", "#ffffff"]);
        assert!(!pixels.contains_key(&2));
        assert!(levels[&1].keys().all(|a| a.pixel().is_none()));
        // En de show komt heel terug uit het bestand.
        let show = c.lock().show.clone();
        assert_eq!(Show::from_json(&show.to_json()).unwrap(), show);
        assert!(show.to_json().contains("px2:red"));
    }

    #[test]
    fn blind_en_preview() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":"1","mode":"track"}"#)).unwrap();
        // Blind: de programmer gaat niet naar buiten, maar opnemen werkt gewoon.
        c.apply(cmd(r#"{"op":"blind"}"#)).unwrap();
        assert!(c.programmer().blind);
        c.apply(cmd(r#"{"op":"command","text":"2 @ vol"}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], 0, "blind: niet op het toneel");
        // Preview van cue 1 toont de cue met de blinde programmer erover.
        let p = c.preview("1").unwrap();
        assert_eq!(p[&1][&Attribute::Dimmer], sterklicht_show::values::from_percent(50.0));
        assert_eq!(p[&2][&Attribute::Dimmer], FULL);
        c.apply(cmd(r#"{"op":"record","number":"2","mode":"track"}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], 0, "cue 2 is opgenomen, niet gespeeld");
        assert_eq!(c.preview("2").unwrap()[&2][&Attribute::Dimmer], FULL);
        assert!(c.preview("9").is_err());
        // Scènekop en notitie.
        c.apply(cmd(
            r#"{"op":"edit_cue","number":"2","scene":" Akte 2 ","note":"wacht op de deur"}"#,
        ))
        .unwrap();
        {
            let core = c.lock();
            assert_eq!(core.show.cues.cues[1].scene, "Akte 2");
            assert_eq!(core.show.cues.cues[1].note, "wacht op de deur");
            assert!(!core.show.to_json().contains("\"note\": \"\""), "lege notitie niet bewaren");
        }
        c.apply(cmd(r#"{"op":"blind","on":false}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"2 @ vol"}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], FULL, "zonder blind weer op het toneel");
    }

    #[test]
    fn parkeren_en_solo() {
        let c = control();
        let run = |j: &str| c.apply(cmd(j));
        run(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#).unwrap();
        let dim = |n: u32| c.output()[&n][&Attribute::Dimmer];
        let half = sterklicht_show::values::from_percent(50.0);
        run(r#"{"op":"command","text":"1 thru 3 @ 50"}"#).unwrap();
        // Solo volgt de lampen waar je aan werkt.
        run(r#"{"op":"select","fixtures":[1,2]}"#).unwrap();
        run(r#"{"op":"solo"}"#).unwrap();
        assert!(c.programmer().solo);
        assert_eq!((dim(1), dim(2), dim(3)), (half, half, 0));
        run(r#"{"op":"step","dir":1}"#).unwrap();
        assert_eq!((dim(1), dim(2), dim(3)), (half, 0, 0), "alleen lamp 1");
        run(r#"{"op":"blind","on":true}"#).unwrap();
        run(r#"{"op":"blind","on":false}"#).unwrap();
        run(r#"{"op":"solo","on":false}"#).unwrap();
        assert_eq!((dim(1), dim(2), dim(3)), (half, half, half));

        // Parkeren: niets krijgt lamp 1 nog van zijn plek.
        assert!(run(r#"{"op":"park","fixtures":[],"on":true}"#).is_err());
        run(r#"{"op":"park","fixtures":[1,99],"on":true}"#).unwrap();
        assert_eq!(c.data().parked, [1]);
        run(r#"{"op":"clear"}"#).unwrap();
        assert_eq!((dim(1), dim(2)), (half, 0), "clear raakt hem niet");
        run(r#"{"op":"command","text":"1 thru 3 @ vol"}"#).unwrap();
        run(r#"{"op":"grandmaster","level":10}"#).unwrap();
        run(r#"{"op":"blackout","on":true}"#).unwrap();
        run(r#"{"op":"check","fixtures":[2],"solo":true}"#).unwrap();
        assert_eq!((dim(1), dim(3)), (half, 0));
        run(r#"{"op":"check"}"#).unwrap();
        run(r#"{"op":"blackout","on":false}"#).unwrap();
        run(r#"{"op":"grandmaster","level":65535}"#).unwrap();
        // Ook een losse kanaalfader niet.
        {
            let mut core = c.lock();
            let levels = core.levels(Instant::now());
            let mut frames = [(1u16, [255u8; CHANNELS])];
            render(&core.show, &levels, &mut frames);
            assert_eq!(frames[0].1[0], 128);
            // Hij staat in het show-bestand, en zonder parkeren staat er niets.
            let back = Show::from_json(&core.show.to_json()).unwrap();
            assert_eq!(back.parked, core.show.parked);
            assert!(!Show::default().to_json().contains("parked"));
        }
        // Een ander nummer, ongedaan maken en losmaken.
        run(r#"{"op":"patch_update","number":1,"fixture":{"number":9,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#).unwrap();
        assert_eq!(c.data().parked, [9]);
        run(r#"{"op":"undo"}"#).unwrap();
        assert_eq!(c.data().parked, [1]);
        run(r#"{"op":"park","fixtures":[1],"on":false}"#).unwrap();
        assert_eq!(dim(1), FULL, "volgt de programmer weer");
        // Uit de patch is ook niet meer geparkeerd.
        run(r#"{"op":"park","fixtures":[2],"on":true}"#).unwrap();
        run(r#"{"op":"patch_remove","numbers":[2]}"#).unwrap();
        assert!(c.data().parked.is_empty());
    }

    #[test]
    fn groepsmaster() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"select","fixtures":[1,2]}"#)).unwrap();
        c.apply(cmd(r#"{"op":"store_group","id":1,"name":"Front"}"#)).unwrap();
        assert!(
            c.apply(cmd(r#"{"op":"sub_group","id":5,"group":9}"#)).is_err(),
            "groep bestaat niet"
        );
        c.apply(cmd(r#"{"op":"sub_group","id":5,"group":1}"#)).unwrap();
        assert_eq!(c.lock().show.submasters.get(5).unwrap().name, "Front");
        assert_eq!(c.masters().subs[&5], FULL, "staat vol na maken");
        c.apply(cmd(r#"{"op":"command","text":"1 thru 3 @ vol"}"#)).unwrap();
        assert_eq!(c.output()[&1][&Attribute::Dimmer], FULL);
        c.apply(cmd(r#"{"op":"sub_level","id":5,"level":32768}"#)).unwrap();
        let out = c.output();
        assert_eq!(out[&1][&Attribute::Dimmer], 32768);
        assert_eq!(out[&2][&Attribute::Dimmer], 32768);
        assert_eq!(out[&3][&Attribute::Dimmer], FULL, "niet in de groep");
        c.apply(cmd(r#"{"op":"sub_level","id":5,"level":0}"#)).unwrap();
        assert_eq!(c.output()[&1][&Attribute::Dimmer], 0);
        assert_eq!(c.masters().subs[&5], 0);
        // Waarden opslaan op een groepsmaster mag niet.
        assert!(c.apply(cmd(r#"{"op":"store_sub","id":5,"name":"","merge":false}"#)).is_err());
    }

    #[test]
    fn armatuur_wisselen() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/rgbw","mode":"4-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"select","fixtures":[1,2]}"#)).unwrap();
        c.apply(cmd(r#"{"op":"set","attr":"red","value":30000}"#)).unwrap();
        c.apply(cmd(r#"{"op":"set","attr":"white","value":1000}"#)).unwrap();
        c.apply(cmd(r#"{"op":"record","number":"1","mode":"track"}"#)).unwrap();
        // Dimmer + RGB heeft 4 kanalen: zelfde adressen passen.
        let swap = r#"{"op":"patch_swap","fixtures":[1,2],"type_key":"sterklicht/drgb","mode":"4-kanaals"}"#;
        c.apply(cmd(swap)).unwrap();
        {
            let g = c.lock();
            let v = &g.show.cues.cues[0].values[&2];
            assert_eq!(v[&Attribute::Red], Value::Raw(31000), "wit opgeteld bij rood");
            assert!(!v.contains_key(&Attribute::White));
            assert_eq!(g.show.patch.fixtures[1].type_key, "sterklicht/drgb");
        }
        // Naar 5 kanalen per lamp: overlapt, tenzij opnieuw geadresseerd.
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":3,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":20}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"patch_swap","fixtures":[1,2],"type_key":"sterklicht/rgbw","mode":"4-kanaals","readdress":true}"#)).unwrap();
        assert!(c.apply(cmd(r#"{"op":"patch_swap","fixtures":[1,2],"type_key":"sterklicht/dimmer","mode":"9-kanaals"}"#)).is_err());
        let g = c.lock();
        assert_eq!(g.show.patch.fixtures[1].address, 5);
    }

    #[test]
    fn cuelijst_op_fader() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":3,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"sub_list","id":3,"name":"Ballet"}"#)).unwrap();
        assert!(c.apply(cmd(r#"{"op":"sub_list","id":3}"#)).is_err(), "bestaat al");
        assert!(c.apply(cmd(r#"{"op":"sub_go","id":3}"#)).is_err(), "nog leeg");
        c.apply(cmd(r#"{"op":"command","text":"1 @ vol"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"sub_record","id":3,"label":"Een"}"#)).unwrap();
        assert!(c.programmer().values.is_empty(), "programmer leeg na opnemen");
        c.apply(cmd(r#"{"op":"command","text":"2 @ 50"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"sub_record","id":3}"#)).unwrap();
        for n in ["1", "2"] {
            c.apply(cmd(&format!(
                r#"{{"op":"sub_cue_edit","id":3,"number":"{n}","fade_in":0,"fade_out":0}}"#
            )))
            .unwrap();
        }
        // Waarden opslaan op een cuelijst-fader mag niet.
        c.apply(cmd(r#"{"op":"command","text":"3 @ vol"}"#)).unwrap();
        assert!(c.apply(cmd(r#"{"op":"store_sub","id":3,"name":"","merge":false}"#)).is_err());
        c.apply(cmd(r#"{"op":"clear"}"#)).unwrap();
        // De hoofdlijst blijft leeg; fader dicht = niets.
        assert_eq!(c.output()[&1][&Attribute::Dimmer], 0);
        // Fader omhoog start cue 1, op halve sterkte.
        c.apply(cmd(r#"{"op":"sub_level","id":3,"level":32768}"#)).unwrap();
        assert_eq!(c.playback().lists[&3].current.map(|n| n.to_string()), Some("1".into()));
        assert_eq!(c.output()[&1][&Attribute::Dimmer], 32768);
        // GO: cue 2 trackt cue 1 mee.
        c.apply(cmd(r#"{"op":"sub_go","id":3}"#)).unwrap();
        let out = c.output();
        assert_eq!(out[&1][&Attribute::Dimmer], 32768);
        assert!(out[&2][&Attribute::Dimmer] > 16000);
        assert!(c.apply(cmd(r#"{"op":"sub_go","id":3}"#)).is_err(), "laatste cue");
        c.apply(cmd(r#"{"op":"sub_back","id":3}"#)).unwrap();
        assert_eq!(c.output()[&2][&Attribute::Dimmer], 0);
        // Fader dicht: lijst los, en weer omhoog begint bij cue 1.
        c.apply(cmd(r#"{"op":"sub_level","id":3,"level":0}"#)).unwrap();
        assert!(!c.playback().lists.contains_key(&3));
        c.apply(cmd(r#"{"op":"sub_goto","id":3,"number":"2"}"#)).unwrap();
        assert_eq!(c.masters().subs[&3], FULL, "GO zet een dichte fader open");
        // Verwijderen van de huidige cue: lijst staat daarna los.
        c.apply(cmd(r#"{"op":"sub_cue_delete","id":3,"number":"2"}"#)).unwrap();
        assert!(!c.playback().lists.contains_key(&3));
        // Opslaan en weer openen houdt de lijst.
        let text = c.lock().show.to_json();
        let back = Show::from_json(&text).unwrap();
        let list = back.submasters.get(3).unwrap().cues.as_ref().unwrap();
        assert_eq!(list.cues.len(), 1);
        assert_eq!(list.cues[0].label, "Een");
    }

    #[test]
    fn lampen_op_het_toneel() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(
            r#"{"op":"place","fixture":1,"place":{"x":2.5,"y":1,"height":6,"rotation":0}}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"place","fixture":2,"place":{"x":50,"y":1,"rotation":-90}}"#))
            .unwrap();
        assert!(
            c.apply(cmd(r#"{"op":"place","fixture":9,"place":{"x":1,"y":1}}"#)).is_err(),
            "niet gepatcht"
        );
        {
            let s = c.lock();
            assert_eq!(s.show.stage.places[&1].height, 6.0);
            assert_eq!(s.show.stage.places[&2].x, 13.0, "binnen toneel en coulisse gehouden");
            assert_eq!(s.show.stage.places[&2].rotation, 270.0);
        }
        // Hernummeren neemt de plek mee, verwijderen haalt hem weg.
        c.apply(cmd(r#"{"op":"patch_update","number":1,"fixture":{"number":7,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        assert!(c.lock().show.stage.places.contains_key(&7));
        c.apply(cmd(r#"{"op":"patch_remove","numbers":[7]}"#)).unwrap();
        c.apply(cmd(r#"{"op":"unplace","fixtures":[2]}"#)).unwrap();
        assert!(c.lock().show.stage.places.is_empty());
        c.apply(cmd(r#"{"op":"stage_size","width":12,"depth":6}"#)).unwrap();
        // Meerdere tegelijk: alles of niets.
        c.apply(cmd(r#"{"op":"patch_add","count":2,"fixture":{"number":31,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":40}}"#)).unwrap();
        let bad = r#"{"op":"place_many","places":[{"fixture":31,"place":{"x":1,"y":1}},{"fixture":99,"place":{"x":2,"y":1}}]}"#;
        assert!(c.apply(cmd(bad)).is_err());
        assert!(c.lock().show.stage.places.is_empty(), "niets geplaatst na een fout");
        c.apply(cmd(r#"{"op":"place_many","places":[{"fixture":31,"place":{"x":1,"y":1}},{"fixture":32,"place":{"x":2,"y":1}}]}"#)).unwrap();
        assert_eq!(c.lock().show.stage.places.len(), 2);
        // Ophangpunt: lamp 31 hangt eraan en schuift mee.
        c.apply(cmd(r#"{"op":"rig_add","position":{"name":"Zaalbrug","kind":"bar","x1":0,"y1":-4,"x2":12,"y2":-4,"height":7}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"place","fixture":31,"place":{"x":3,"y":-4,"height":7,"rotation":180,"on":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"rig_update","position":{"id":1,"name":"Zaalbrug","kind":"bar","x1":0,"y1":-5,"x2":12,"y2":-5,"height":8}}"#)).unwrap();
        let p = c.lock().show.stage.places[&31];
        assert_eq!((p.y, p.height, p.on), (-5.0, 8.0, Some(1)));
        c.apply(cmd(r#"{"op":"rig_remove","id":1}"#)).unwrap();
        assert_eq!(c.lock().show.stage.places[&31].on, None);
        // Decor: toevoegen en weer ongedaan maken.
        c.apply(cmd(r#"{"op":"decor_add","decor":{"name":"Blok","kind":"block","x":2,"y":2,"width":2,"depth":1,"height":0.4}}"#)).unwrap();
        assert_eq!(c.lock().show.stage.decor[0].id, 1);
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert!(c.lock().show.stage.decor.is_empty());
        assert!(c.apply(cmd(r#"{"op":"stage_size","width":0,"depth":6}"#)).is_err());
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
    fn submasters_grandmaster_en_blackout() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"1 @ vol"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"store_sub","id":null,"name":"Zaal","merge":false}"#)).unwrap();
        assert!(c.lock().programmer.is_empty());
        assert_eq!(c.data().submasters[0].name, "Zaal");
        let out = |c: &ShowControl| {
            let mut frames = vec![(1u16, [0u8; CHANNELS])];
            frames[0].1[1] = 200; // los kanaal 2
            c.renderer().render(Instant::now(), &mut frames);
            (frames[0].1[0], frames[0].1[1])
        };
        assert_eq!(out(&c), (0, 200));
        c.apply(cmd(r#"{"op":"sub_level","id":1,"level":32768}"#)).unwrap();
        assert_eq!(out(&c), (128, 200));
        c.apply(cmd(r#"{"op":"grandmaster","level":32768}"#)).unwrap();
        assert_eq!(out(&c), (64, 100));
        c.apply(cmd(r#"{"op":"blackout","on":null}"#)).unwrap();
        assert_eq!(out(&c), (0, 0));
        assert!(c.masters().blackout);
        c.apply(cmd(r#"{"op":"blackout","on":null}"#)).unwrap();
        assert_eq!(out(&c), (64, 100));
        assert!(c.apply(cmd(r#"{"op":"sub_level","id":9,"level":1}"#)).is_err());
    }

    #[test]
    fn schermen_en_back_ups() {
        let dir = std::env::temp_dir().join(format!("sterklicht-app-bak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let c = ShowControl::new(Show::default(), Some(dir.join("show.json")), 1);
        assert!(c.apply(cmd(r#"{"op":"screens","screens":[]}"#)).is_err());
        assert!(c
            .apply(cmd(r#"{"op":"screens","screens":[{"id":1,"name":"A","tabs":["play","nee"]}]}"#))
            .unwrap_err()
            .contains("onbekend"));
        c.apply(cmd(r#"{"op":"screens","screens":[{"id":1,"name":"A","tabs":["play"]},{"id":2,"name":"B","tabs":["prog"]}]}"#)).unwrap();
        assert_eq!(c.data().screens.len(), 2);
        // Back-up bij een nieuwe show, en terugzetten.
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":5,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        c.apply(cmd(r#"{"op":"new_show"}"#)).unwrap();
        assert!(c.data().fixtures.is_empty());
        let list = c.backups();
        assert_eq!(list.len(), 1);
        assert!(list[0].name.ends_with("-voor-nieuwe-show.json"));
        let name = list[0].name.clone();
        c.apply(ShowCmd::RestoreBackup { name }).unwrap();
        assert_eq!(c.data().fixtures[0].fixture.number, 5);
        assert!(c.apply(ShowCmd::RestoreBackup { name: "../show.json".into() }).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tijdstempel() {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_796_565_909);
        assert_eq!(timestamp(t), "2026-12-06_14-05-09");
        assert_eq!(timestamp(std::time::UNIX_EPOCH), "1970-01-01_00-00-00");
    }

    #[test]
    fn plekken_in_de_rasters() {
        let c = macro_show();
        let at = |n| c.lock().show.places.at(Pool::Group, n);
        c.apply(cmd(r#"{"op":"select","fixtures":[1,2]}"#)).unwrap();
        c.apply(cmd(r#"{"op":"store_group","name":"Zaal","place":13}"#)).unwrap();
        assert_eq!((at(1), at(2), at(13)), (Some(1), None, Some(2)));
        c.apply(cmd(r#"{"op":"pool_move","pool":"group","from":13,"to":4}"#)).unwrap();
        assert_eq!((at(13), at(4)), (None, Some(2)));
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert_eq!((at(13), at(4)), (Some(2), None));
        c.apply(cmd(r#"{"op":"pool_rename","pool":"group","id":2,"name":" Balkon "}"#)).unwrap();
        assert_eq!(c.lock().show.palettes.group(2).unwrap().name, "Balkon");
        assert!(c.apply(cmd(r#"{"op":"pool_rename","pool":"beam","id":2,"name":"x"}"#)).is_err());
        c.apply(cmd(r#"{"op":"delete_group","id":1}"#)).unwrap();
        assert_eq!((at(1), at(13)), (None, Some(2)));
        let text = c.lock().show.to_json();
        assert_eq!(Show::from_json(&text).unwrap().places, c.lock().show.places);
    }

    #[test]
    fn kleurvlakje_voor_presets() {
        let mut l = Levels::new();
        l.entry(1).or_default().insert(Attribute::Red, u16::MAX);
        l.entry(1).or_default().insert(Attribute::Blue, 0);
        assert_eq!(swatch(&l).unwrap(), "#ff0000");
    }

    fn at(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    /// Show met drie cues, een groep en twee submasters.
    fn macro_show() -> ShowControl {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":4,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#)).unwrap();
        for n in 1..=3 {
            c.apply(cmd(&format!(r#"{{"op":"command","text":"{n} @ vol"}}"#))).unwrap();
            c.apply(cmd(&format!(r#"{{"op":"record","number":"{n}","mode":"track"}}"#))).unwrap();
        }
        c.apply(cmd(r#"{"op":"command","text":"1 thru 4 @ vol"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"store_group","id":1,"name":"Front"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"store_sub","id":1,"name":"Front","merge":false}"#)).unwrap();
        c.apply(cmd(r#"{"op":"clear"}"#)).unwrap();
        c
    }

    #[test]
    fn macro_met_wachttijd_en_fade() {
        let c = macro_show();
        c.apply(cmd(r#"{"op":"macro_store","name":"Pauze","steps":[
            {"do":"goto","cue":"1"},{"do":"sub","id":1,"level":100,"fade":4},
            {"wait":2,"do":"goto","cue":"3"},{"wait":1,"do":"blackout","on":true}]}"#))
            .unwrap();
        let t = Instant::now();
        let run = r#"{"op":"macro_run","id":1}"#;
        // De eerste twee stappen gaan meteen.
        assert!(c.apply_at(cmd(run), t).unwrap().playback);
        assert_eq!(c.playback().current.unwrap().to_string(), "1");
        assert_eq!(c.lock().sub_level(1), 0);
        let info = &c.lock().macros.status(t)[0];
        assert_eq!((info.id, info.step, info.steps, info.wait), (1, 2, 4, Some(2)));
        // Halverwege de fade; cue 3 komt na 2 seconden.
        assert!(!c.macro_tick(at(t, 1.9)).0.playback);
        assert!(c.macro_tick(at(t, 2.0)).0.playback);
        assert_eq!(c.playback().current.unwrap().to_string(), "3");
        assert_eq!(c.lock().sub_level(1), 32768);
        assert!(!c.lock().blackout);
        let (_, errors, status) = c.macro_tick(at(t, 3.0));
        assert!(errors.is_empty() && c.lock().blackout);
        // Alleen de fader loopt nog.
        assert_eq!((status.len(), status[0].wait), (1, None));
        assert!(c.macro_tick(at(t, 4.0)).2.is_empty());
        assert_eq!(c.lock().sub_level(1), FULL);
    }

    #[test]
    fn scenes_een_tegelijk_en_samen() {
        let c = control();
        c.apply(cmd(r#"{"op":"patch_add","count":1,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}"#)).unwrap();
        for (id, attr) in [(1, "red"), (2, "blue"), (3, "green")] {
            c.apply(cmd(r#"{"op":"clear"}"#)).unwrap();
            c.apply(cmd(r#"{"op":"command","text":"1 @ vol"}"#)).unwrap();
            for a in ["red", "green", "blue"] {
                let v = if a == attr { FULL } else { 0 };
                c.apply(cmd(&format!(r#"{{"op":"set","attr":"{a}","value":{v}}}"#))).unwrap();
            }
            c.apply(cmd(&format!(
                r#"{{"op":"store_sub","id":{id},"name":"S{id}","merge":false}}"#
            )))
            .unwrap();
        }
        c.apply(cmd(r#"{"op":"clear"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"scenes_store","scenes":{"buttons":[
            {"sub":1},{"sub":2,"color":"blue"},{"sub":3,"free":true,"fade":0}],"single":true}}"#))
            .unwrap();
        let t = Instant::now() + Duration::from_secs(10);
        let tap = |id: u32, s: f64| {
            c.apply_at(cmd(&format!(r#"{{"op":"scene_tap","sub":{id}}}"#)), at(t, s)).unwrap();
        };
        let on = || c.lock().masters().scenes.on;
        let look = |s: f64| {
            c.macro_tick(at(t, s));
            let l = c.lock().levels(at(t, s));
            let l = &l[&1];
            (l[&Attribute::Dimmer], l[&Attribute::Red], l[&Attribute::Green], l[&Attribute::Blue])
        };
        tap(1, 0.0);
        assert_eq!(on(), [1], "de knop licht meteen op");
        let (d, red, ..) = look(1.0);
        assert_eq!((d.abs_diff(FULL / 2) < 2, red), (true, FULL), "halverwege, meteen rood");
        assert_eq!(look(2.0), (FULL, FULL, 0, 0));
        assert!(!c.fading() && c.macro_tick(at(t, 2.0)).2.is_empty(), "geen macro op de schermen");
        // Een tegelijk: 2 neemt het over, zonder dip.
        tap(2, 3.0);
        assert_eq!(on(), [2]);
        let (d, red, _, blue) = look(4.0);
        assert!(d >= FULL - 2 && red.abs_diff(blue) < 3, "{d} {red} {blue}");
        assert_eq!(look(5.0), (FULL, 0, 0, FULL));
        assert_eq!(c.lock().sub_level(1), 0);
        // Een losse knop laat de rest staan, en gaat niet uit bij een wissel.
        tap(3, 6.0);
        assert_eq!(look(6.1), (FULL, 0, FULL, 0));
        tap(1, 7.0);
        assert_eq!(on(), [1, 3]);
        assert_eq!(look(9.0), (FULL, FULL, 0, 0), "de laatste bepaalt de kleur");
        // Samen: alles blijft; de laatste uitzetten geeft de vorige terug.
        c.apply(cmd(r#"{"op":"scene_mode","single":false}"#)).unwrap();
        tap(2, 10.0);
        look(12.0);
        assert_eq!(on(), [1, 2, 3]);
        tap(2, 13.0);
        assert_eq!(look(15.0), (FULL, FULL, 0, 0));
        // Halverwege omdraaien.
        tap(2, 16.0);
        look(17.0);
        tap(2, 17.0);
        assert_eq!(on(), [1, 3]);
        // Alle macro's stoppen laat een scène doorlopen.
        c.apply(cmd(r#"{"op":"macro_stop"}"#)).unwrap();
        c.apply_at(cmd(r#"{"op":"scenes_off"}"#), at(t, 20.0)).unwrap();
        assert!(on().is_empty());
        assert_eq!(look(22.0).0, 0);
        // Bewaard in de show; een verwijderde fader neemt zijn knop mee.
        let again = Show::from_json(&c.lock().show.to_json()).unwrap();
        assert_eq!(again.scenes.buttons.len(), 3);
        c.apply(cmd(r#"{"op":"delete_sub","id":2}"#)).unwrap();
        assert_eq!(c.data().scenes.buttons.len(), 2);
        assert!(c.apply(cmd(r#"{"op":"scene_tap","sub":2}"#)).is_err());
    }

    #[test]
    fn macro_nog_een_keer_drukken_stopt() {
        let c = macro_show();
        c.apply(cmd(
            r#"{"op":"macro_store","steps":[{"do":"sub","id":1,"level":100,"fade":4},{"wait":2,"do":"blackout","on":true}]}"#,
        ))
        .unwrap();
        let t = Instant::now();
        let run = r#"{"op":"macro_run","id":1}"#;
        c.apply_at(cmd(run), t).unwrap();
        c.macro_tick(at(t, 1.0));
        c.apply_at(cmd(run), at(t, 1.0)).unwrap();
        assert!(!c.lock().macros.running(1));
        c.macro_tick(at(t, 5.0));
        assert!(!c.lock().blackout, "de rest vervalt");
        assert_eq!(c.lock().sub_level(1), 16384, "de fader blijft staan");
        // Zelf aan de fader komen wint van de macro; de rest loopt door.
        c.apply_at(cmd(run), at(t, 10.0)).unwrap();
        c.macro_tick(at(t, 11.0));
        c.apply_at(cmd(r#"{"op":"sub_level","id":1,"level":100}"#), at(t, 11.0)).unwrap();
        c.macro_tick(at(t, 12.0));
        assert_eq!(c.lock().sub_level(1), 100);
        assert!(c.lock().blackout);
        // Alles stoppen, en een nieuwe show stopt ook alles.
        c.apply_at(cmd(run), at(t, 20.0)).unwrap();
        c.apply(cmd(r#"{"op":"macro_stop"}"#)).unwrap();
        assert!(!c.lock().macros.busy());
        c.apply_at(cmd(run), at(t, 30.0)).unwrap();
        c.apply(cmd(r#"{"op":"new_show"}"#)).unwrap();
        assert!(!c.lock().macros.busy());
    }

    #[test]
    fn macro_stap_die_niet_lukt() {
        let c = macro_show();
        c.apply(cmd(
            r#"{"op":"macro_store","name":"Fout","steps":[
            {"do":"goto","cue":"9"},{"do":"sub","id":7,"level":50,"fade":1},{"do":"blackout","on":true}]}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"macro_run","id":1}"#)).unwrap();
        let (_, errors, status) = c.macro_tick(Instant::now());
        assert_eq!(errors.len(), 2);
        assert!(errors[0].starts_with("Macro \"Fout\", stap 1: "), "{}", errors[0]);
        assert_eq!(errors[1], "Macro \"Fout\", stap 2: submaster 7 bestaat niet");
        assert!(status.is_empty() && c.lock().blackout, "de andere stappen gaan door");
        assert!(c.apply(cmd(r#"{"op":"macro_run","id":2}"#)).is_err());
        // Submaster weg terwijl zijn fader loopt.
        c.apply(cmd(
            r#"{"op":"macro_store","id":1,"steps":[{"do":"sub","id":1,"level":50,"fade":9}]}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"macro_run","id":1}"#)).unwrap();
        c.apply(cmd(r#"{"op":"delete_sub","id":1}"#)).unwrap();
        assert!(c.macro_tick(Instant::now()).2.is_empty());
    }

    #[test]
    fn macro_is_een_keer_ongedaan_te_maken() {
        let c = macro_show();
        c.apply(cmd(
            r#"{"op":"macro_store","name":"Front","steps":[{"do":"group","id":1},{"do":"command","text":"@ 50"}]}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"macro_run","id":1}"#)).unwrap();
        assert_eq!(c.programmer().selection, vec![1, 2, 3, 4]);
        assert_eq!(c.programmer().undo.as_deref(), Some("macro Front"));
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert!(c.programmer().values.is_empty() && c.programmer().selection.is_empty());
        // Bewaren zelf kan ook ongedaan, en een cue hernummeren gaat mee.
        c.apply(cmd(r#"{"op":"macro_store","id":1,"steps":[{"do":"goto","cue":"3"}]}"#)).unwrap();
        c.apply(cmd(r#"{"op":"edit_cue","number":"3","new_number":"4"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"macro_run","id":1}"#)).unwrap();
        assert_eq!(c.playback().current.unwrap().to_string(), "4");
        // En hij staat in het showbestand.
        let text = c.lock().show.to_json();
        assert_eq!(Show::from_json(&text).unwrap().macros, c.lock().show.macros);
    }

    #[test]
    fn tape_hoort_bij_de_show() {
        let c = macro_show();
        c.apply(cmd(
            r#"{"op":"tape_store","tape":{"from":1,"to":2,"color":"red","ink":"white","texts":["","Afblijven"],"strokes":[{"points":[1,2,3,4]}]}}"#,
        ))
        .unwrap();
        c.apply(cmd(r#"{"op":"tape_remove","from":1}"#)).unwrap();
        assert!(c.lock().show.tapes.is_empty());
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        let text = c.lock().show.to_json();
        let again = Show::from_json(&text).unwrap();
        assert_eq!(again.tapes.get(1).unwrap().texts[1], "Afblijven");
    }

    #[test]
    fn macro_opent_cuelijst_fader() {
        let c = macro_show();
        c.apply(cmd(r#"{"op":"sub_list","id":2,"name":"Band"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"command","text":"4 @ vol"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"sub_record","id":2}"#)).unwrap();
        c.apply(cmd(
            r#"{"op":"macro_store","steps":[{"do":"sub","id":2,"level":0},{"do":"sub_go","id":2},{"wait":1,"do":"sub","id":2,"level":0,"fade":2}]}"#,
        ))
        .unwrap();
        let t = Instant::now();
        c.apply_at(cmd(r#"{"op":"macro_run","id":1}"#), t).unwrap();
        assert_eq!(c.lock().sub_level(2), FULL, "GO na dicht: weer open");
        assert!(c.lock().sub_play[&2].current().is_some());
        c.macro_tick(at(t, 1.0));
        c.macro_tick(at(t, 3.0));
        assert_eq!(c.lock().sub_level(2), 0);
        assert!(c.lock().sub_play[&2].current().is_none(), "dicht laat de lijst los");
    }

    #[test]
    fn beeld_toevoegen_gebruiken_en_weghalen() {
        let c = ShowControl::new(Show::default(), None, 1);
        for t in [
            r#"{"op":"patch_add","count":4,"fixture":{"number":1,"label":"Par","type_key":"sterklicht/rgbw","mode":"4-kanaals","universe":1,"address":1}}"#,
            r#"{"op":"select","fixtures":[1,2,3,4]}"#,
        ] {
            c.apply(cmd(t)).unwrap();
        }
        // Een BMP van 2 × 1: rood en blauw.
        let mut bmp = vec![0x42, 0x4D, 62, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0];
        bmp.extend([2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0, 0, 0, 0, 0, 8, 0, 0, 0]);
        bmp.extend([0; 16]);
        bmp.extend([0, 0, 255, 255, 0, 0, 0, 0]);
        let frames = Arc::new(media::decode(&bmp).unwrap());
        c.apply(ShowCmd::MediaAdd { name: " Vlag ".into(), frames }).unwrap();
        assert_eq!(show_data(&c.lock().show).media[0].name, "Vlag");
        // De schermen kunnen zelf geen beeldpunten sturen.
        assert!(serde_json::from_str::<ShowCmd>(r#"{"op":"media_add","name":"x"}"#).is_err());

        c.apply(cmd(r#"{"op":"effect_media","media":1}"#)).unwrap();
        assert!(c.apply(cmd(r#"{"op":"effect_media","media":9}"#)).is_err());
        c.apply(cmd(r#"{"op":"record","number":"1","mode":"track"}"#)).unwrap();
        let e = c.apply(cmd(r#"{"op":"media_remove","id":1}"#)).unwrap_err();
        assert!(e.contains("in gebruik"), "{e}");
        let show = c.lock().show.clone();
        assert_eq!(Show::from_json(&show.to_json()).unwrap(), show);
        c.apply(cmd(r#"{"op":"delete_cue","number":"1"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"effect_stop_all"}"#)).unwrap();
        c.apply(cmd(r#"{"op":"media_remove","id":1}"#)).unwrap();
        assert!(c.lock().show.media.is_empty());
        c.apply(cmd(r#"{"op":"undo"}"#)).unwrap();
        assert_eq!(c.lock().show.media.len(), 1);
    }

    /// De schermen krijgen het frame dat net naar buiten ging, maar na een
    /// wijziging nooit een ouder frame.
    #[test]
    fn schermen_gebruiken_het_laatste_frame() {
        use sterklicht_core::Renderer;
        let c = control();
        c.renderer().render(Instant::now(), &mut [(1, [0; CHANNELS])]);
        let first = c.recent_output();
        assert!(Arc::ptr_eq(&first, &c.recent_output()), "niet opnieuw gerekend");
        c.lock().blackout = true;
        let now = c.output();
        assert_eq!(*c.recent_output(), now);
    }
}
