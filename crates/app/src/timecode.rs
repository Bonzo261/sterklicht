//! Cues starten op tijdcode, op een tijdstip of met een seintje van buitenaf.
//!
//! De tijdcode komt van de eigen klok, van MIDI (MTC), van Art-Net of als
//! geluidssignaal (LTC). Een eigen
//! thread kijkt honderd keer per seconde of er een cue aan de beurt is; welke
//! dat is, bepaalt [`sterklicht_show::timecode`]. Triggers van buitenaf komen
//! binnen als OSC (UDP) of als MIDI Show Control.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_control::ltc::LtcMsg;
use sterklicht_control::msc::{self, MscCmd};
use sterklicht_control::mtc::{MtcMsg, MtcReader, QUARTERS};
use sterklicht_control::osc::{self, OscArg, OscMsg};
use sterklicht_control::sound_input::AudioInput;
use sterklicht_output::timecode::TimecodeListener;
use sterklicht_show::{Chase, ClockChase, CueNumber, Rate, TimeCode, Trigger};
use tokio::sync::broadcast;

use crate::actions::{self, Action};
use crate::oscapp::{self, Feedback, Gate, OscDevice, Peers};
use crate::pairing::Request;
use crate::show::{ShowCmd, ShowControl};
use crate::web::{show_msgs, to_json, ServerMsg};

/// Hoe vaak we kijken of er een cue moet starten.
const TICK: Duration = Duration::from_millis(10);
/// Hoe vaak OSC-apps horen wat er veranderd is.
const OSC_TICK: Duration = Duration::from_millis(40);
/// Zo lang loopt de tijd door als er even niets binnenkomt.
const HOLD: Duration = Duration::from_millis(300);
/// Zo lang blijft de MIDI-tijdcode van één apparaat gelden boven die van een ander.
const PORT_HOLD: Duration = Duration::from_secs(1);

/// Waar de tijdcode vandaan komt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// De eigen klok, met start en stop in Sterklicht.
    #[default]
    Intern,
    /// MIDI Time Code van een MIDI-apparaat.
    Mtc,
    Artnet,
    /// Tijdcode als geluidssignaal.
    Ltc,
}

/// Bewaarde instellingen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimeSettings {
    /// Starten tijdcode en klok cues?
    pub follow: bool,
    pub source: Source,
    /// Beelden per seconde van de eigen klok.
    pub rate: Rate,
    /// Geluidsingang voor LTC; leeg is de standaardingang.
    pub ltc_input: String,
    pub osc: bool,
    pub osc_port: u16,
    /// Hier luisteren de OSC-apps, voor de terugmelding.
    pub osc_reply_port: u16,
    pub msc: bool,
    /// Apparaatnummer voor MIDI Show Control (0–111).
    pub msc_device: u8,
}

impl Default for TimeSettings {
    fn default() -> Self {
        Self {
            follow: true,
            source: Source::Intern,
            rate: Rate::Fps25,
            ltc_input: String::new(),
            osc: false,
            osc_port: 8000,
            osc_reply_port: 9000,
            msc: false,
            msc_device: 0,
        }
    }
}

impl TimeSettings {
    pub fn check(self) -> Result<Self, String> {
        if self.osc_port.min(self.osc_reply_port) < 1024 {
            return Err(tr(
                "de OSC-poort gaat van 1024 tot 65535",
                "the OSC port goes from 1024 to 65535",
            )
            .into());
        }
        // Anders praat Sterklicht met zichzelf.
        if self.osc_port == self.osc_reply_port {
            return Err(tr(
                "kies voor ontvangen en terugmelden twee verschillende poorten",
                "choose two different ports for receiving and feedback",
            )
            .into());
        }
        if self.osc_port == 6454 || self.osc_reply_port == 6454 {
            return Err(tr(
                "poort 6454 is van Art-Net; kies een andere OSC-poort",
                "port 6454 belongs to Art-Net; choose another OSC port",
            )
            .into());
        }
        if self.msc_device > 111 {
            return Err(tr(
                "het apparaatnummer gaat van 0 tot 111",
                "the device number goes from 0 to 111",
            )
            .into());
        }
        Ok(self)
    }
}

/// De eigen tijdcodeklok.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Clock {
    rate: Rate,
    from: TimeCode,
    #[serde(with = "sterklicht_show::ago::option")]
    since: Option<Instant>,
    /// Telt hoe vaak de klok met de hand ergens op is gezet.
    located: u64,
}

impl Clock {
    /// Een kopie om te versturen, geteld vanaf nu.
    pub fn snapshot(&self, now: Instant) -> Clock {
        Clock { from: self.position(now), since: self.since.map(|_| now), ..self.clone() }
    }

    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn position(&self, now: Instant) -> TimeCode {
        match self.since {
            Some(s) => self.from.plus(now.saturating_duration_since(s).as_secs_f64(), self.rate),
            None => self.from,
        }
    }

    pub fn run(&mut self, on: bool, now: Instant) {
        if on != self.running() {
            self.from = self.position(now);
            self.since = on.then_some(now);
        }
    }

    pub fn locate(&mut self, at: TimeCode, now: Instant) {
        self.from = at;
        self.since = self.since.map(|_| now);
        self.located += 1;
    }

    pub fn stop_at_start(&mut self) {
        self.since = None;
        self.from = TimeCode::default();
        self.located += 1;
    }

    fn set_rate(&mut self, rate: Rate, now: Instant) {
        if rate != self.rate {
            self.from = self.position(now);
            self.since = self.since.map(|_| now);
            self.rate = rate;
        }
    }
}

/// Tijdcode die van buiten komt.
#[derive(Debug, Clone, Copy)]
struct External {
    code: TimeCode,
    rate: Rate,
    /// Wanneer het precies zo laat was.
    at: Instant,
    /// Wanneer de tijd voor het laatst liep.
    moved: Option<Instant>,
}

impl External {
    fn running(&self, now: Instant) -> bool {
        self.moved.is_some_and(|m| now.saturating_duration_since(m) < HOLD)
    }

    fn position(&self, now: Instant) -> TimeCode {
        // Tussen twee berichten (en heel even daarna) loopt de tijd door.
        match self.moved {
            Some(m) => {
                let until = now.min(m + HOLD);
                self.code.plus(until.saturating_duration_since(self.at).as_secs_f64(), self.rate)
            }
            None => self.code,
        }
    }
}

/// Zoveel seconden kijkt een reservecomputer terug naar cues op een tijdstip
/// als hij het licht overneemt.
const TAKEOVER_GAP: u32 = 3;

#[derive(Default)]
struct Inner {
    settings: TimeSettings,
    external: Option<External>,
    mtc: MtcReader,
    /// Van welk apparaat de MIDI-tijdcode komt, en wanneer voor het laatst.
    mtc_port: Option<(String, Instant)>,
    chase: Chase,
    clock_chase: ClockChase,
    /// Welke stand van de eigen klok [`Chase`] al kent.
    located: u64,
    /// Tijden opnemen, met de cue waar de lijst bij de vorige blik stond.
    record: Option<Option<usize>>,
    last: Option<String>,
    osc_error: Option<String>,
    osc_peers: Peers,
    artnet_error: Option<String>,
    ltc: LtcState,
    /// Liep deze computer bij de vorige blik nog mee als reserve?
    was_passive: bool,
}

/// Hoe het met de geluidsingang gaat.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct LtcState {
    pub inputs: Vec<AudioInput>,
    /// Komt er geluid binnen?
    pub sound: bool,
    pub error: Option<String>,
    /// De ingangen moeten opnieuw worden opgezocht.
    #[serde(skip)]
    scan: bool,
}

/// Wat de schermen over de tijd weten.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimeInfo {
    pub settings: TimeSettings,
    /// De tijdcode nu.
    pub code: TimeCode,
    pub running: bool,
    /// Is er van de gekozen bron ooit iets binnengekomen?
    pub seen: bool,
    pub recording: bool,
    /// Laatste seintje van buitenaf, met wat ermee gebeurde.
    pub last: Option<String>,
    pub osc_error: Option<String>,
    /// OSC-apps die willen koppelen.
    pub osc_requests: Vec<Request>,
    pub osc_devices: Vec<OscDevice>,
    pub artnet_error: Option<String>,
    pub ltc: LtcState,
}

/// Tijdcode en triggers van buitenaf.
#[derive(Clone)]
pub struct TimeCtl {
    inner: Arc<Mutex<Inner>>,
    show: ShowControl,
}

impl TimeCtl {
    pub fn new(show: ShowControl, settings: TimeSettings) -> Self {
        let ctl = Self { inner: Default::default(), show };
        ctl.set(settings);
        ctl
    }

    // Volgorde van de sloten: eerst `inner`, dan pas de show.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn settings(&self) -> TimeSettings {
        self.lock().settings.clone()
    }

    pub fn set(&self, settings: TimeSettings) {
        let mut i = self.lock();
        if settings.source != i.settings.source {
            i.external = None;
            i.artnet_error = None;
            i.ltc = LtcState { scan: true, ..Default::default() };
            i.chase.forget();
            i.record = None;
        }
        if !settings.osc {
            i.osc_error = None;
            i.osc_peers.forget_denied();
        }
        self.show.lock().clock.set_rate(settings.rate, Instant::now());
        i.settings = settings;
    }

    pub fn set_osc_devices(&self, devices: Vec<OscDevice>) {
        self.lock().osc_peers = Peers::new(devices);
    }

    /// Een OSC-app toestaan of weigeren. Geeft de lijst, om te bewaren.
    pub fn osc_answer(&self, id: &str, ok: bool) -> Result<Vec<OscDevice>, String> {
        let peers = &mut self.lock().osc_peers;
        peers.answer(id, ok)?;
        Ok(peers.devices().to_vec())
    }

    pub fn osc_revoke(&self, ip: IpAddr) -> Vec<OscDevice> {
        let peers = &mut self.lock().osc_peers;
        peers.revoke(ip);
        peers.devices().to_vec()
    }

    /// Zet het volgen aan of uit. Geeft de instellingen, om te bewaren.
    pub fn follow(&self, on: bool) -> TimeSettings {
        let mut i = self.lock();
        i.settings.follow = on;
        i.settings.clone()
    }

    /// De geluidsingang waar we LTC op verwachten.
    pub fn ltc_input(&self) -> Option<String> {
        let i = self.lock();
        (i.settings.source == Source::Ltc).then(|| i.settings.ltc_input.clone())
    }

    /// Moeten de ingangen opnieuw worden opgezocht? Geeft dat één keer door.
    pub fn take_scan(&self) -> bool {
        std::mem::take(&mut self.lock().ltc.scan)
    }

    pub fn set_inputs(&self, inputs: Vec<AudioInput>) {
        self.lock().ltc.inputs = inputs;
    }

    /// Hoe het met de LTC-ingang gaat.
    pub fn ltc_state(&self, sound: bool, error: Option<String>) {
        let mut i = self.lock();
        i.ltc.sound = sound;
        i.ltc.error = error;
    }

    /// Zoekt de geluidsingangen opnieuw op.
    pub fn scan_inputs(&self) {
        self.lock().ltc.scan = true;
    }

    pub fn record(&self, on: bool) {
        let mut i = self.lock();
        i.record = on.then(|| self.show.lock().playback.current());
    }

    pub fn info(&self) -> TimeInfo {
        let i = self.lock();
        let (code, running) = self.now(&i, Instant::now());
        TimeInfo {
            code,
            running,
            seen: i.settings.source == Source::Intern || i.external.is_some(),
            recording: i.record.is_some(),
            last: i.last.clone(),
            osc_error: i.osc_error.clone(),
            osc_requests: i.osc_peers.requests(),
            osc_devices: i.osc_peers.devices().to_vec(),
            artnet_error: i.artnet_error.clone(),
            ltc: i.ltc.clone(),
            settings: i.settings.clone(),
        }
    }

    fn now(&self, i: &Inner, now: Instant) -> (TimeCode, bool) {
        if i.settings.source == Source::Intern {
            let core = self.show.lock();
            return (core.clock.position(now), core.clock.running());
        }
        i.external.map_or((TimeCode::default(), false), |e| (e.position(now), e.running(now)))
    }

    /// Is er een cue aan de beurt? Geeft de berichten voor de schermen.
    /// `day` is het aantal seconden sinds middernacht.
    fn tick(&self, now: Instant, day: u32) -> Vec<ServerMsg> {
        let mut guard = self.lock();
        let i = &mut *guard;
        let (code, running) = self.now(i, now);
        let mut cmds = Vec::new();
        // Loopt deze computer mee als reserve, dan start de andere de cues.
        // Neemt hij het over, dan moet hij de cue vinden die bij de tijd hoort
        // en een tijdstip inhalen dat precies in de overgang viel.
        if self.show.passive() {
            i.chase.forget();
            i.clock_chase.resume_from(day.saturating_sub(TAKEOVER_GAP));
            i.record = None;
            i.was_passive = true;
            return Vec::new();
        }
        let taken_over = std::mem::take(&mut i.was_passive);
        {
            let core = self.show.lock();
            let (cues, current) = (&core.show.cues, core.playback.current());
            if i.settings.source == Source::Intern && core.clock.located != i.located {
                i.located = core.clock.located;
                i.chase.restart();
            }
            if !i.settings.follow {
                i.clock_chase.forget();
            } else if let Some(n) = i.clock_chase.step(cues, day).filter(|n| {
                // De andere computer had deze cue al gestart.
                !(taken_over
                    && current.and_then(|c| cues.cues.get(c)).is_some_and(|c| c.number == *n))
            }) {
                cmds.push(ShowCmd::GoTo { number: n.to_string() });
            }
            if let Some(before) = i.record {
                // Tijdens het opnemen start de tijdcode niets: jij drukt op GO.
                i.chase.forget();
                if current != before {
                    i.record = Some(current);
                    if let Some(c) = current.filter(|c| running && Some(*c) > before) {
                        let cue = &cues.cues[c];
                        // Cues die vanzelf volgen, blijven dat doen.
                        if matches!(cue.trigger, Trigger::Go | Trigger::Timecode { .. }) {
                            cmds.push(set_trigger(cue.number, Trigger::Timecode { at: code }));
                        }
                    }
                }
            } else if !i.settings.follow {
                i.chase.forget();
            } else if running {
                if let Some(n) = i.chase.step(cues, current, code) {
                    cmds.push(ShowCmd::GoTo { number: n.to_string() });
                }
            }
        }
        drop(guard);
        let mut out = Vec::new();
        for cmd in cmds {
            match self.show.apply(cmd) {
                Ok(changed) => out.extend(show_msgs(&self.show, changed)),
                Err(e) => log::warn!("Cue op tijd niet gestart: {e}"),
            }
        }
        out
    }

    /// Een MIDI-bericht: tijdcode of MIDI Show Control. De rest wordt genegeerd.
    pub fn midi(&self, port: &str, bytes: &[u8]) -> Vec<ServerMsg> {
        if !matches!(bytes.first(), Some(0xF0 | 0xF1)) {
            return Vec::new();
        }
        if let Some(m) = msc::parse(bytes) {
            return self.msc(m);
        }
        let now = Instant::now();
        let mut i = self.lock();
        if i.settings.source != Source::Mtc {
            return Vec::new();
        }
        // Sturen twee apparaten tijdcode, dan geldt het eerste zolang het loopt.
        match &mut i.mtc_port {
            Some((p, at)) if p == port => *at = now,
            Some((_, at)) if now.saturating_duration_since(*at) < PORT_HOLD => return Vec::new(),
            other => {
                *other = Some((port.to_string(), now));
                i.mtc = MtcReader::default();
            }
        }
        let (t, running) = match i.mtc.read(bytes) {
            Some(MtcMsg::Running(t)) => (t, true),
            Some(MtcMsg::Locate(t)) => (t, false),
            Some(MtcMsg::Tick) | None => return Vec::new(),
        };
        let rate = Rate::from_code(t.rate);
        if let Some(code) = TimeCode::new(t.h, t.m, t.s, t.f) {
            let age = if running { QUARTERS / 4.0 / rate.fps() } else { 0.0 };
            let at = now.checked_sub(Duration::from_secs_f64(age)).unwrap_or(now);
            i.external = Some(External { code, rate, at, moved: running.then_some(now) });
        }
        Vec::new()
    }

    fn artnet(&self, t: sterklicht_output::timecode::ArtTime, now: Instant) {
        let Some(code) = TimeCode::new(t.h, t.m, t.s, t.f) else { return };
        let mut i = self.lock();
        // Sommige bronnen blijven bij stilstand dezelfde tijd sturen.
        let moved = match i.external {
            Some(e) if e.code == code => return,
            Some(_) => Some(now),
            None => None,
        };
        i.external = Some(External { code, rate: Rate::from_code(t.rate), at: now, moved });
    }

    /// Een LTC-beeld dat op `end` afgelopen was.
    pub fn ltc(&self, m: LtcMsg, end: Instant, now: Instant) {
        let (LtcMsg::Running(t) | LtcMsg::Still(t)) = m;
        let running = matches!(m, LtcMsg::Running(_));
        let Some(code) = TimeCode::new(t.h, t.m, t.s, t.f) else { return };
        let rate = Rate::from_code(t.rate);
        // De tijd hoort bij het begin van het beeld.
        let age = if running { 1.0 / rate.fps() } else { 0.0 };
        let at = end.checked_sub(Duration::from_secs_f64(age)).unwrap_or(end);
        let mut i = self.lock();
        if i.settings.source == Source::Ltc {
            i.external = Some(External { code, rate, at, moved: running.then_some(now) });
        }
    }

    fn msc(&self, m: msc::Msc) -> Vec<ServerMsg> {
        let s = self.settings();
        if !s.msc || (m.device != s.msc_device && m.device != msc::ALL) {
            return Vec::new();
        }
        let paused = self.show.lock().playback.paused();
        let (name, cmd) = match &m.cmd {
            MscCmd::Go { list: Some(l), .. } if l != "0" && l != "1" => {
                return self.report(
                    tr!("MSC GO voor cuelijst {l}" => "MSC GO for cue list {l}"),
                    Err(one_list()),
                );
            }
            MscCmd::Go { cue: Some(n), .. } => {
                (format!("GO cue {n}"), Some(ShowCmd::GoTo { number: n.clone() }))
            }
            MscCmd::Go { cue: None, .. } => ("GO".into(), Some(ShowCmd::Go)),
            MscCmd::Stop => ("STOP".into(), (!paused).then_some(ShowCmd::Pause)),
            MscCmd::Resume => ("RESUME".into(), paused.then_some(ShowCmd::Pause)),
            MscCmd::AllOff => ("ALL OFF".into(), Some(ShowCmd::Blackout { on: Some(true) })),
            MscCmd::Restore => ("RESTORE".into(), Some(ShowCmd::Blackout { on: Some(false) })),
            MscCmd::Reset => ("RESET".into(), Some(ShowCmd::Reset)),
            MscCmd::Other(n) => {
                return self.report(
                    tr!("MSC-opdracht {n}" => "MSC command {n}"),
                    Err(tr("niet ondersteund", "not supported").into()),
                );
            }
        };
        let result = match cmd {
            Some(c) => self.show.apply(c).map(|c| show_msgs(&self.show, c)),
            None => Ok(Vec::new()),
        };
        self.report(format!("MSC {name}"), result)
    }

    fn osc(&self, m: &OscMsg, from: &str) -> Vec<ServerMsg> {
        let result = match osc_order(m) {
            Ok(None) => return Vec::new(),
            Ok(Some(Order::Action(a, level))) => actions::try_run(&self.show, a, level),
            Ok(Some(Order::Cmd(c))) => self.show.apply(*c).map(|c| show_msgs(&self.show, c)),
            Err(e) => Err(e),
        };
        self.report(tr!("OSC {} van {from}" => "OSC {} from {from}", m.addr), result)
    }

    /// Een OSC-bericht van een apparaat: uitvoeren als het gekoppeld is.
    fn osc_from(&self, m: &OscMsg, ip: IpAddr, feedback: &mut Feedback) -> Vec<ServerMsg> {
        if !m.addr.to_lowercase().starts_with("/sterklicht/") {
            return Vec::new();
        }
        let gate = self.lock().osc_peers.knock(ip);
        feedback.touch(ip, &m.addr, Instant::now());
        match oscapp::refusal(&gate) {
            None => self.osc(m, &ip.to_string()),
            Some(why) => {
                self.report(tr!("OSC {} van {ip}" => "OSC {} from {ip}", m.addr), Err(why))
            }
        }
    }

    /// Wat de OSC-apps nu moeten horen.
    fn osc_feedback(&self, feedback: &mut Feedback, now: Instant) -> Vec<(IpAddr, OscMsg)> {
        // Loopt deze computer mee als reserve, dan vertelt de andere het.
        if self.show.passive() {
            return Vec::new();
        }
        let list = self.lock().osc_peers.listeners(feedback.heard());
        feedback.keep(&list);
        if list.is_empty() {
            return Vec::new();
        }
        let state = oscapp::show_state(&self.show.lock(), now);
        let mut out = Vec::new();
        for (ip, gate) in list {
            let msgs = match gate {
                Gate::Open => feedback.step(ip, &state, now),
                _ => feedback.step(ip, &oscapp::pair_state(&gate), now),
            };
            out.extend(msgs.into_iter().map(|m| (ip, m)));
        }
        out
    }

    /// Onthoudt het laatste seintje voor Beheer, met de reden als het niet lukte.
    fn report(&self, what: String, result: Result<Vec<ServerMsg>, String>) -> Vec<ServerMsg> {
        let (text, mut out) = match result {
            Ok(out) => (what, out),
            Err(e) => (format!("{what}: {e}"), Vec::new()),
        };
        let mut i = self.lock();
        if i.last.as_deref() != Some(text.as_str()) {
            i.last = Some(text);
            drop(i);
            out.push(ServerMsg::Time(self.info()));
        }
        out
    }
}

fn one_list() -> String {
    tr(
        "alleen de hoofdlijst (1) kan van buitenaf",
        "only the main list (1) can be controlled externally",
    )
    .into()
}

fn set_trigger(number: CueNumber, trigger: Trigger) -> ShowCmd {
    ShowCmd::EditCue {
        number: number.to_string(),
        new_number: None,
        label: None,
        fade_in: None,
        fade_out: None,
        delay: None,
        effects_off: None,
        trigger: Some(trigger),
        times: None,
        parts: None,
        scene: None,
        note: None,
    }
}

/// Wat een OSC-bericht moet doen.
#[derive(Debug, PartialEq)]
enum Order {
    Action(Action, Option<u8>),
    Cmd(Box<ShowCmd>),
}

/// Vertaalt een OSC-bericht. `Ok(None)`: niet voor ons, of een knop die wordt
/// losgelaten.
///
/// `/sterklicht/<functie>[/<nummer>]`, met dezelfde functienamen als de
/// koppelingen in de instellingen ([`Action`]). Een fader krijgt 0,0 tot 1,0;
/// een knop werkt zonder waarde of bij een waarde boven 0.
fn osc_order(m: &OscMsg) -> Result<Option<Order>, String> {
    let addr = m.addr.to_lowercase();
    let Some(path) = addr.strip_prefix("/sterklicht/") else { return Ok(None) };
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    // Tekstvakken krijgen iets van ons; wat ze zelf sturen telt niet.
    if parts[0] == "tekst" {
        return Ok(None);
    }
    let value = m.args.first();
    let number = match value {
        Some(OscArg::Number(n)) => Some(*n),
        Some(OscArg::Bool(b)) => Some(*b as u8 as f64),
        _ => None,
    };
    let pressed = number.is_none_or(|n| n > 0.0);
    let cue = |n: &str| n.parse::<CueNumber>().map(Action::Cue);
    let unknown = || tr!("{} bestaat niet" => "{} does not exist", m.addr);
    let action = match parts[..] {
        ["cue"] => match value {
            Some(OscArg::Number(n)) => cue(&n.to_string())?,
            Some(OscArg::Text(t)) => cue(t)?,
            _ => {
                return Err(tr(
                    "welke cue? Bijvoorbeeld /sterklicht/cue/5",
                    "which cue? For example /sterklicht/cue/5",
                )
                .into())
            }
        },
        ["cue", n] => cue(n)?,
        ["blackout"] if number.is_some() => {
            return Ok(Some(Order::Cmd(Box::new(ShowCmd::Blackout { on: Some(pressed) }))));
        }
        ["tijdcode", what] => {
            let cmd = match what {
                "start" => ShowCmd::TcRun { on: Some(true) },
                "stop" => ShowCmd::TcRun { on: Some(false) },
                "begin" => ShowCmd::TcLocate { at: TimeCode::default() },
                _ => return Err(unknown()),
            };
            return Ok(pressed.then_some(Order::Cmd(Box::new(cmd))));
        }
        [name] => {
            serde_json::from_value(serde_json::json!({ "fn": name })).map_err(|_| unknown())?
        }
        [name, id] => {
            let id: u32 = id.parse().map_err(|_| unknown())?;
            serde_json::from_value(serde_json::json!({ "fn": name, "id": id }))
                .map_err(|_| unknown())?
        }
        _ => return Err(unknown()),
    };
    if action.is_level() {
        let level = number.map(|n| (n.clamp(0.0, 1.0) * 255.0).round() as u8);
        return Ok(Some(Order::Action(action, level)));
    }
    Ok(pressed.then_some(Order::Action(action, None)))
}

fn send_all(screens: &broadcast::Sender<String>, msgs: Vec<ServerMsg>) {
    for m in msgs {
        let _ = screens.send(to_json(&m));
    }
}

fn local_day_secs() -> u32 {
    use chrono::Timelike;
    chrono::Local::now().num_seconds_from_midnight()
}

/// Start de threads voor de tijd, Art-Net-tijdcode en OSC.
pub fn spawn(ctl: TimeCtl, screens: broadcast::Sender<String>) {
    let start = |name: &str, f: Box<dyn FnOnce() + Send>| {
        thread::Builder::new()
            .name(name.into())
            .spawn(f)
            .expect("kan de tijdcode-threads niet starten");
    };
    let (c, tx) = (ctl.clone(), screens.clone());
    start("tijd", Box::new(move || run_clock(c, tx)));
    let c = ctl.clone();
    start("artnet-tijd", Box::new(move || run_artnet(c)));
    start("osc", Box::new(move || run_osc(ctl, screens)));
}

fn run_clock(ctl: TimeCtl, screens: broadcast::Sender<String>) {
    let mut sent: Option<(TimeInfo, Instant)> = None;
    loop {
        let now = Instant::now();
        send_all(&screens, ctl.tick(now, local_day_secs()));
        // De schermen krijgen de tijd hooguit tien keer per seconde.
        if sent.as_ref().is_none_or(|(_, at)| now - *at >= Duration::from_millis(100)) {
            let info = ctl.info();
            if sent.as_ref().is_none_or(|(i, _)| *i != info) {
                send_all(&screens, vec![ServerMsg::Time(info.clone())]);
            }
            sent = Some((info, now));
        }
        thread::sleep(TICK);
    }
}

fn run_artnet(ctl: TimeCtl) {
    let mut listener: Option<TimecodeListener> = None;
    loop {
        if ctl.lock().settings.source != Source::Artnet {
            listener = None;
            thread::sleep(Duration::from_millis(300));
            continue;
        }
        let error = match listener.get_or_insert_default().poll() {
            Ok(Some(t)) => {
                ctl.artnet(t, Instant::now());
                None
            }
            Ok(None) => None,
            Err(e) => Some(
                tr!("Kan niet luisteren op poort 6454: {e}" => "Cannot listen on port 6454: {e}"),
            ),
        };
        let failed = error.is_some();
        ctl.lock().artnet_error = error;
        if failed {
            thread::sleep(Duration::from_secs(2));
        }
    }
}

fn run_osc(ctl: TimeCtl, screens: broadcast::Sender<String>) {
    let mut socket: Option<(u16, UdpSocket)> = None;
    let mut feedback = Feedback::default();
    let mut told = Instant::now();
    let mut buf = [0u8; 8192];
    loop {
        let s = ctl.settings();
        if !s.osc {
            socket = None;
            feedback = Feedback::default();
            thread::sleep(Duration::from_millis(300));
            continue;
        }
        if socket.as_ref().is_none_or(|(port, _)| *port != s.osc_port) {
            socket = None;
            let open = || {
                let u = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, s.osc_port))?;
                u.set_read_timeout(Some(OSC_TICK))?;
                std::io::Result::Ok(u)
            };
            match open() {
                Ok(u) => {
                    log::info!("OSC luistert op poort {}", s.osc_port);
                    ctl.lock().osc_error = None;
                    socket = Some((s.osc_port, u));
                }
                Err(e) => {
                    let text = tr!("Kan niet luisteren op poort {}: {e}" => "Cannot listen on port {}: {e}", s.osc_port);
                    ctl.lock().osc_error = Some(text);
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }
        let Some((_, u)) = &socket else { continue };
        let got = u.recv_from(&mut buf);
        if told.elapsed() >= OSC_TICK {
            told = Instant::now();
            for (ip, m) in ctl.osc_feedback(&mut feedback, told) {
                let _ = u.send_to(&osc::write(&m), (ip, s.osc_reply_port));
            }
        }
        let Ok((n, from)) = got else { continue };
        for m in osc::parse(&buf[..n]) {
            send_all(&screens, ctl.osc_from(&m, from.ip(), &mut feedback));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sterklicht_show::{Cue, Show};

    const NOON: u32 = 43_200;

    /// Cue 1 op 0:05, cue 2 met GO, cue 3 op 0:10 en cue 4 om 12:00:05.
    fn ctl() -> TimeCtl {
        let mut show = Show::default();
        for (n, t) in [
            r#"{"kind":"timecode","at":"0:05"}"#,
            r#"{"kind":"go"}"#,
            r#"{"kind":"timecode","at":"0:10"}"#,
            r#"{"kind":"clock","at":"12:00:05"}"#,
        ]
        .iter()
        .enumerate()
        {
            let mut c = Cue::new(CueNumber::whole(n as u32 + 1));
            c.trigger = serde_json::from_str(t).unwrap();
            show.cues.cues.push(c);
        }
        TimeCtl::new(ShowControl::new(show, None, 1), TimeSettings::default())
    }

    fn cue(c: &TimeCtl) -> String {
        c.show.playback().current.map(|n| n.to_string()).unwrap_or_default()
    }

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    #[test]
    fn eigen_klok_start_cues() {
        let c = ctl();
        let t = Instant::now();
        c.show.lock().clock.run(true, t);
        c.tick(t, NOON);
        c.tick(t + secs(4.9), NOON);
        assert_eq!(cue(&c), "");
        assert!(!c.tick(t + secs(5.01), NOON).is_empty());
        assert_eq!(cue(&c), "1");
        c.tick(t + secs(10.01), NOON);
        assert_eq!(cue(&c), "3");
        // Terug naar het begin: de cue op 0:05 komt gewoon weer langs.
        c.show.lock().clock.locate(TimeCode::default(), t + secs(11.0));
        c.tick(t + secs(11.0), NOON);
        assert_eq!(cue(&c), "3");
        c.tick(t + secs(16.1), NOON);
        assert_eq!(cue(&c), "1");
        // Volgen uit: niets start meer. Weer aan: de cue die er nu hoort.
        c.follow(false);
        c.tick(t + secs(21.5), NOON);
        assert_eq!(cue(&c), "1");
        c.follow(true);
        c.tick(t + secs(21.6), NOON);
        assert_eq!(cue(&c), "3");
        // Stoppen houdt de tijd vast.
        c.show.lock().clock.run(false, t + secs(22.0));
        assert_eq!(c.show.lock().clock.position(t + secs(50.0)).to_string(), "00:00:11:00");
    }

    #[test]
    fn cue_op_een_tijdstip() {
        let c = ctl();
        let t = Instant::now();
        c.tick(t, NOON + 4);
        assert_eq!(cue(&c), "");
        c.tick(t, NOON + 5);
        assert_eq!(cue(&c), "4");
    }

    #[test]
    fn tijden_opnemen() {
        let c = ctl();
        let t = Instant::now();
        c.show.lock().clock.run(true, t);
        c.record(true);
        c.tick(t + secs(6.0), NOON);
        assert_eq!(cue(&c), "", "tijdens opnemen start de tijdcode niets");
        c.show.apply(ShowCmd::Go).unwrap();
        c.tick(t + secs(7.0), NOON);
        c.show.apply(ShowCmd::Go).unwrap();
        c.tick(t + secs(8.4), NOON);
        c.show.apply(ShowCmd::Back).unwrap();
        c.tick(t + secs(9.0), NOON);
        c.record(false);
        let triggers: Vec<String> = {
            let core = c.show.lock();
            core.show.cues.cues.iter().map(|c| serde_json::to_string(&c.trigger).unwrap()).collect()
        };
        assert_eq!(triggers[0], r#"{"kind":"timecode","at":"00:00:07:00"}"#, "Back telt niet");
        assert_eq!(triggers[1], r#"{"kind":"timecode","at":"00:00:08:10"}"#);
        assert_eq!(triggers[2], r#"{"kind":"timecode","at":"00:00:10:00"}"#);
    }

    fn with(c: &TimeCtl, f: impl FnOnce(&mut TimeSettings)) {
        let mut s = c.settings();
        f(&mut s);
        c.set(s);
    }

    /// De acht kwartbeelden van 25 beelden per seconde.
    fn mtc(c: &TimeCtl, port: &str, m: u8, s: u8, f: u8) {
        for (i, v) in [f & 15, f >> 4, s & 15, s >> 4, m & 15, m >> 4, 0, 2].iter().enumerate() {
            c.midi(port, &[0xF1, (i as u8) << 4 | v]);
        }
    }

    #[test]
    fn midi_tijdcode() {
        let c = ctl();
        mtc(&c, "a", 0, 7, 0);
        assert!(!c.info().running, "bron staat nog op de eigen klok");
        with(&c, |s| s.source = Source::Mtc);
        assert!(!c.info().seen);
        // Stilstaande band: wel de tijd tonen, geen cue starten.
        c.midi("a", &[0xF0, 0x7F, 0x7F, 1, 1, 0x20, 0, 7, 0, 0xF7]);
        c.tick(Instant::now(), NOON);
        assert_eq!((c.info().code.to_string().as_str(), cue(&c).as_str()), ("00:00:07:00", ""));
        mtc(&c, "a", 0, 7, 0);
        c.tick(Instant::now(), NOON);
        assert_eq!(cue(&c), "1");
        mtc(&c, "b", 0, 30, 0);
        c.tick(Instant::now(), NOON);
        assert_eq!(cue(&c), "1", "tweede apparaat telt niet zolang het eerste loopt");
        // Valt de bron weg, dan blijft de tijd vlak daarna staan.
        let later = Instant::now() + secs(20.0);
        c.tick(later, NOON);
        assert_eq!(cue(&c), "1");
        let i = c.lock();
        let (code, running) = c.now(&i, later);
        assert!(!running && code.to_string().starts_with("00:00:07:"), "{code}");
    }

    #[test]
    fn artnet_tijdcode() {
        let c = ctl();
        with(&c, |s| s.source = Source::Artnet);
        let t = Instant::now();
        let at = |s: u8, f: u8| sterklicht_output::timecode::ArtTime { h: 0, m: 0, s, f, rate: 1 };
        c.artnet(at(9, 23), t);
        c.tick(t, NOON);
        assert_eq!(cue(&c), "", "één pakket kan ook stilstand zijn");
        c.artnet(at(9, 24), t + secs(0.04));
        c.tick(t + secs(0.04), NOON);
        assert_eq!(cue(&c), "1");
        c.artnet(at(10, 0), t + secs(0.08));
        c.tick(t + secs(0.08), NOON);
        assert_eq!(cue(&c), "3");
        // Zelfde tijd blijven sturen is stilstaan.
        c.artnet(at(10, 0), t + secs(5.0));
        assert!(!c.now(&c.lock(), t + secs(5.0)).1);
    }

    #[test]
    fn ltc_tijdcode() {
        let c = ctl();
        let t = Instant::now();
        let at = |s: u8, f: u8| sterklicht_control::mtc::MtcTime { h: 0, m: 0, s, f, rate: 1 };
        c.ltc(LtcMsg::Running(at(5, 0)), t, t);
        assert!(c.lock().external.is_none(), "bron staat nog op de eigen klok");
        with(&c, |s| s.source = Source::Ltc);
        c.ltc(LtcMsg::Still(at(6, 0)), t, t);
        c.tick(t, NOON);
        assert_eq!((c.info().seen, cue(&c).as_str()), (true, ""));
        // Beeld 9:24 is net afgelopen: het is nu dus precies 10 seconden.
        c.ltc(LtcMsg::Running(at(9, 24)), t, t);
        c.tick(t + secs(0.001), NOON);
        assert_eq!(cue(&c), "3");
    }

    #[test]
    fn midi_show_control() {
        let c = ctl();
        let go3 = b"\xF0\x7F\x05\x02\x01\x013\xF7";
        c.midi("a", go3);
        assert_eq!(cue(&c), "", "staat standaard uit");
        with(&c, |s| (s.msc, s.msc_device) = (true, 4));
        c.midi("a", go3);
        assert_eq!(cue(&c), "", "ander apparaatnummer");
        with(&c, |s| s.msc_device = 5);
        c.midi("a", go3);
        assert_eq!(cue(&c), "3");
        let send = |body: &[u8]| c.midi("a", &[b"\xF0\x7F\x7F\x02\x01", body, b"\xF7"].concat());
        send(&[2]);
        send(&[2]);
        assert!(c.show.lock().playback.paused(), "twee keer STOP blijft stil");
        send(&[3]);
        assert!(!c.show.lock().playback.paused());
        send(&[8]);
        assert!(c.show.lock().blackout);
        send(&[9]);
        assert!(!c.show.lock().blackout);
        send(b"\x011\x002");
        assert_eq!(cue(&c), "3");
        assert_eq!(c.info().last.unwrap(), format!("MSC GO voor cuelijst 2: {}", one_list()));
        send(b"\x0199");
        assert_eq!(c.info().last.unwrap(), "MSC GO cue 99: cue 99 bestaat niet");
    }

    #[test]
    fn osc_berichten() {
        use OscArg::*;
        let order = |addr: &str, args: &[OscArg]| {
            osc_order(&OscMsg { addr: addr.into(), args: args.to_vec() })
        };
        let act = |a, l| Ok(Some(Order::Action(a, l)));
        assert_eq!(order("/sterklicht/go", &[]), act(Action::Go, None));
        assert_eq!(order("/sterklicht/GO", &[Number(1.0)]), act(Action::Go, None));
        assert_eq!(order("/sterklicht/go", &[Number(0.0)]), Ok(None), "loslaten");
        let cue = |n: &str| act(Action::Cue(n.parse().unwrap()), None);
        assert_eq!(order("/sterklicht/cue/2.5", &[]), cue("2.5"));
        assert_eq!(order("/sterklicht/cue", &[Number(12.0)]), cue("12"));
        assert_eq!(order("/sterklicht/cue", &[Text("3".into())]), cue("3"));
        assert_eq!(order("/sterklicht/sub/3", &[Number(0.5)]), act(Action::Sub(3), Some(128)));
        assert_eq!(
            order("/sterklicht/grandmaster", &[Number(7.0)]),
            act(Action::Grandmaster, Some(255))
        );
        assert_eq!(order("/sterklicht/group/2", &[]), act(Action::Group(2), None));
        assert_eq!(order("/sterklicht/macro/3", &[]), act(Action::Macro(3), None));
        assert_eq!(
            order("/sterklicht/blackout", &[Bool(false)]),
            Ok(Some(Order::Cmd(Box::new(ShowCmd::Blackout { on: Some(false) }))))
        );
        assert_eq!(
            order("/sterklicht/tijdcode/start", &[]),
            Ok(Some(Order::Cmd(Box::new(ShowCmd::TcRun { on: Some(true) }))))
        );
        assert_eq!(order("/eos/go", &[]), Ok(None), "niet voor ons");
        assert_eq!(order("/sterklicht/tekst/cue", &[Text("x".into())]), Ok(None));
        for bad in [
            "/sterklicht/",
            "/sterklicht/x",
            "/sterklicht/sub/x",
            "/sterklicht/cue",
            "/sterklicht/go/1/2",
        ] {
            assert!(order(bad, &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn osc_app_eerst_koppelen() {
        let c = ctl();
        let mut f = Feedback::default();
        let ip: IpAddr = "10.0.0.5".parse().unwrap();
        let go = OscMsg { addr: "/sterklicht/go".into(), args: vec![] };
        c.osc_from(&OscMsg { addr: "/eos/go".into(), args: vec![] }, ip, &mut f);
        assert!(c.info().osc_requests.is_empty(), "niet voor ons, dus geen vraag");
        c.osc_from(&go, ip, &mut f);
        assert_eq!(cue(&c), "", "nog niet gekoppeld");
        let r = c.info().osc_requests[0].clone();
        let told = c.osc_feedback(&mut f, Instant::now());
        assert_eq!(told.len(), 1, "alleen de code, niets over de show");
        assert_eq!(told[0].1.args, [OscArg::Text(format!("Code {}", r.code))]);
        assert_eq!(c.osc_answer(&r.id, true).unwrap().len(), 1);
        c.osc_from(&go, ip, &mut f);
        assert_eq!(cue(&c), "1");
        let told = c.osc_feedback(&mut f, Instant::now());
        assert!(told.iter().any(|(_, m)| m.addr == "/sterklicht/cue/1"));
        assert!(c.osc_revoke(ip).is_empty());
        c.osc_from(&go, ip, &mut f);
        assert_eq!(cue(&c), "1", "ingetrokken");
    }

    #[test]
    fn instellingen_controleren() {
        let s = TimeSettings::default();
        assert!(s.clone().check().is_ok());
        assert!(TimeSettings { osc_port: 80, ..s.clone() }.check().is_err());
        assert!(TimeSettings { osc_port: 6454, ..s.clone() }.check().is_err());
        assert!(TimeSettings { osc_port: 9000, ..s.clone() }.check().is_err(), "twee keer 9000");
        assert!(TimeSettings { msc_device: 112, ..s }.check().is_err());
        let old: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(old.time.follow && !old.time.osc);
    }
}
