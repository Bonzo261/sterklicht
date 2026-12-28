//! OSC-apps op een tablet (TouchOSC, Open Stage Control) en andere
//! OSC-apparaten: koppelen met een code, en terugmelden hoe alles staat.
//!
//! OSC kent geen wachtwoord of verbinding. Een apparaat herkennen we daarom aan
//! zijn IP-adres. Het eerste bericht van een onbekend adres voert niets uit,
//! maar geeft op de lichttafel de vraag of het mag. De code staat ook in de
//! app, als er een tekstvak is met het adres [`PAIR_ADDR`].
//!
//! Een gekoppeld apparaat krijgt de stand van faders en knoppen terug op
//! hetzelfde adres als waarmee je ze bedient, en namen onder `/sterklicht/tekst/`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sterklicht_control::osc::{OscArg, OscMsg};
use sterklicht_lang::tr;
use sterklicht_show::Cue;

use crate::actions::Action;
use crate::pairing::{self, Pairing, Request};
use crate::show::Core;
use crate::surface::action_lit;

/// Hier staat in de app de code, en daarna of het gelukt is.
pub const PAIR_ADDR: &str = "/sterklicht/tekst/koppelen";
/// Zo lang na een bericht laten we die fader of knop in de app met rust: wie
/// schuift, mag niet worden tegengewerkt. Daarna krijgt de app de echte stand,
/// zodat ook een knop die terugveert weer goed oplicht.
const HANDS_OFF: Duration = Duration::from_millis(250);
/// UDP kan iets kwijtraken, en een app kan opnieuw zijn geopend.
const REFRESH: Duration = Duration::from_secs(10);
/// Zoveel berichten per keer, zodat een tablet het op wifi kan bijhouden.
const BURST: usize = 40;

/// Een gekoppeld OSC-apparaat (bewaard in de instellingen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OscDevice {
    pub ip: IpAddr,
    /// Wanneer gekoppeld, bijv. "2026-12-07_18-05-09".
    pub added: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    Open,
    /// Wacht op goedkeuring, met deze code.
    Waiting(String),
    Denied,
    /// Er wachten er al te veel.
    Full,
}

/// Welke apparaten mogen meedoen.
#[derive(Default)]
pub struct Peers {
    devices: Vec<OscDevice>,
    pairing: Pairing,
    /// Geweigerd, tot OSC of Sterklicht opnieuw start.
    denied: HashSet<IpAddr>,
}

impl Peers {
    pub fn new(devices: Vec<OscDevice>) -> Self {
        Self { devices, ..Default::default() }
    }

    pub fn devices(&self) -> &[OscDevice] {
        &self.devices
    }

    pub fn requests(&self) -> Vec<Request> {
        self.pairing.waiting()
    }

    /// Hoe het met dit adres staat, zonder iets te vragen.
    fn known(&self, ip: IpAddr) -> Option<Gate> {
        if pairing::is_local(ip) || self.devices.iter().any(|d| d.ip == ip) {
            Some(Gate::Open)
        } else if self.denied.contains(&ip) {
            Some(Gate::Denied)
        } else {
            let ip = ip.to_string();
            self.requests().into_iter().find(|r| r.ip == ip).map(|r| Gate::Waiting(r.code))
        }
    }

    /// Mag dit adres iets doen? Een onbekend adres komt in de wachtrij.
    pub fn knock(&self, ip: IpAddr) -> Gate {
        self.known(ip).unwrap_or_else(|| match self.pairing.request("OSC-app", ip) {
            Ok(r) => Gate::Waiting(r.code),
            Err(_) => Gate::Full,
        })
    }

    /// Toestaan of weigeren.
    pub fn answer(&mut self, id: &str, ok: bool) -> Result<(), String> {
        let ip = self.requests().into_iter().find(|r| r.id == id).and_then(|r| r.ip.parse().ok());
        let Some(ip) = ip else {
            return Err(tr(
                "dit verzoek is verlopen; raak de app nog een keer aan",
                "this request has expired; touch the app once more",
            )
            .into());
        };
        if ok {
            let added = self.pairing.approve(id)?.added;
            self.devices.push(OscDevice { ip, added });
        } else {
            self.pairing.deny(id);
            self.denied.insert(ip);
        }
        Ok(())
    }

    pub fn revoke(&mut self, ip: IpAddr) {
        self.devices.retain(|d| d.ip != ip);
    }

    pub fn forget_denied(&mut self) {
        self.denied.clear();
    }

    /// Wie er nu iets terug hoort te krijgen: gekoppeld, of `heard` sinds de start.
    pub fn listeners(&self, heard: impl Iterator<Item = IpAddr>) -> Vec<(IpAddr, Gate)> {
        let mut ips: Vec<IpAddr> = self.devices.iter().map(|d| d.ip).chain(heard).collect();
        ips.sort_unstable();
        ips.dedup();
        ips.into_iter().filter_map(|ip| Some((ip, self.known(ip)?))).collect()
    }
}

/// Alles wat een app kan laten zien, op adres.
pub type State = BTreeMap<String, OscArg>;

/// Alleen de stand van het koppelen.
pub fn pair_state(gate: &Gate) -> State {
    let text = match gate {
        Gate::Open => tr("Gekoppeld", "Paired").into(),
        Gate::Waiting(code) => format!("Code {code}"),
        Gate::Denied | Gate::Full => tr("Geweigerd", "Denied").into(),
    };
    State::from([(PAIR_ADDR.into(), OscArg::Text(text))])
}

fn cue_text(c: Option<&Cue>) -> OscArg {
    OscArg::Text(c.map_or(String::new(), |c| format!("{} {}", c.number, c.label).trim().into()))
}

/// De stand van faders, knoppen en namen.
pub fn show_state(core: &Core, now: Instant) -> State {
    let mut out = pair_state(&Gate::Open);
    let smoke = core.smoke.status(&core.show, now);
    let mut put = |path: String, v: OscArg| {
        out.insert(format!("/sterklicht/{path}"), v);
    };
    let level = |v: u16| OscArg::Number(v as f64 / 65535.0);
    let speed = |v: f64| OscArg::Number(crate::actions::level_of(v) as f64 / 255.0);
    let lit = |a: Action| OscArg::Number(action_lit(core, &smoke, a) as u8 as f64);
    let text = |s: &str| OscArg::Text(s.into());

    put("grandmaster".into(), level(core.grandmaster));
    put("fxspeed".into(), speed(core.fx_speed));
    for (name, a) in [
        ("blackout", Action::Blackout),
        ("pause", Action::Pause),
        ("smokestop", Action::SmokeStop),
        ("hazetimer", Action::HazeTimer),
        ("tcstart", Action::TcStart),
        ("macrostop", Action::MacroStop),
    ] {
        put(name.into(), lit(a));
    }
    for s in &core.show.submasters.list {
        let id = s.id;
        put(format!("sub/{id}"), level(core.sub_level(id)));
        put(format!("subtoggle/{id}"), lit(Action::SubToggle(id)));
        put(format!("subspeed/{id}"), speed(core.sub_speed.get(&id).copied().unwrap_or(1.0)));
        put(format!("tekst/sub/{id}"), text(&s.name));
        if let Some(list) = &s.cues {
            put(format!("subgo/{id}"), lit(Action::SubGo(id)));
            let cue = core.sub_play.get(&id).and_then(|p| p.current());
            put(format!("tekst/subgo/{id}"), cue_text(cue.and_then(|i| list.cues.get(i))));
        }
    }
    for g in &core.show.palettes.groups {
        put(format!("group/{}", g.id), lit(Action::Group(g.id)));
        put(format!("tekst/group/{}", g.id), text(&g.name));
    }
    for p in &core.show.palettes.presets {
        put(format!("tekst/preset/{}", p.id), text(&p.name));
    }
    for m in &core.show.macros.list {
        put(format!("macro/{}", m.id), lit(Action::Macro(m.id)));
        put(format!("tekst/macro/{}", m.id), text(&m.name));
    }
    let cues = &core.show.cues.cues;
    let current = core.playback.current();
    for (i, c) in cues.iter().enumerate() {
        put(format!("cue/{}", c.number), OscArg::Number((current == Some(i)) as u8 as f64));
    }
    put("tekst/cue".into(), cue_text(current.and_then(|i| cues.get(i))));
    put("tekst/volgende".into(), cue_text(cues.get(current.map_or(0, |i| i + 1))));
    out
}

/// Wat één app al weet.
struct Client {
    sent: HashMap<String, OscArg>,
    /// Waar iemand in de app net aan zat.
    touched: HashMap<String, Instant>,
    fresh: Instant,
}

/// Houdt per app bij wat er nog verteld moet worden.
#[derive(Default)]
pub struct Feedback {
    clients: HashMap<IpAddr, Client>,
}

impl Feedback {
    fn client(&mut self, ip: IpAddr, now: Instant) -> &mut Client {
        self.clients.entry(ip).or_insert_with(|| Client {
            sent: HashMap::new(),
            touched: HashMap::new(),
            fresh: now,
        })
    }

    pub fn heard(&self) -> impl Iterator<Item = IpAddr> + '_ {
        self.clients.keys().copied()
    }

    /// Houdt alleen de adressen over die nog meedoen.
    pub fn keep(&mut self, list: &[(IpAddr, Gate)]) {
        self.clients.retain(|ip, _| list.iter().any(|(i, _)| i == ip));
    }

    /// Er kwam een bericht van deze app binnen.
    pub fn touch(&mut self, ip: IpAddr, addr: &str, now: Instant) {
        let addr = addr.to_lowercase().trim_end_matches('/').to_string();
        self.client(ip, now).touched.insert(addr, now);
    }

    /// De berichten die deze app nu moet krijgen.
    pub fn step(&mut self, ip: IpAddr, state: &State, now: Instant) -> Vec<OscMsg> {
        let c = self.client(ip, now);
        if now.saturating_duration_since(c.fresh) >= REFRESH {
            c.fresh = now;
            // Wat niet meer bestaat, blijft staan tot de app dat gehoord heeft.
            c.sent.retain(|k, _| !state.contains_key(k));
        }
        let sent = &mut c.sent;
        c.touched.retain(|addr, at| {
            let busy = now.saturating_duration_since(*at) < HANDS_OFF;
            if !busy {
                sent.remove(addr);
            }
            busy
        });
        let mut out = Vec::new();
        let gone: Vec<String> =
            sent.keys().filter(|k| !state.contains_key(*k)).take(BURST).cloned().collect();
        for addr in gone {
            let empty = match sent.remove(&addr) {
                Some(OscArg::Text(_)) => OscArg::Text(String::new()),
                _ => OscArg::Number(0.0),
            };
            out.push(OscMsg { addr, args: vec![empty] });
        }
        for (addr, v) in state {
            if out.len() >= BURST {
                break;
            }
            if !c.touched.contains_key(addr) && sent.get(addr) != Some(v) {
                sent.insert(addr.clone(), v.clone());
                out.push(OscMsg { addr: addr.clone(), args: vec![v.clone()] });
            }
        }
        out
    }
}

/// Waarom een bericht niets deed.
pub fn refusal(gate: &Gate) -> Option<String> {
    Some(
        match gate {
            Gate::Open => return None,
            Gate::Waiting(_) => tr("nog niet gekoppeld", "not paired yet"),
            Gate::Denied => tr("geweigerd", "denied"),
            Gate::Full => tr("er wachten al te veel apps", "too many apps are waiting already"),
        }
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{ShowCmd, ShowControl};

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn num(v: f64) -> OscArg {
        OscArg::Number(v)
    }

    #[test]
    fn koppelen_met_code() {
        let mut p = Peers::default();
        let tablet = ip("10.0.0.5");
        assert_eq!(p.knock(ip("127.0.0.1")), Gate::Open, "deze computer zelf");
        assert!(p.listeners([].into_iter()).is_empty());
        let Gate::Waiting(code) = p.knock(tablet) else { panic!() };
        assert_eq!(p.knock(tablet), Gate::Waiting(code.clone()), "de code blijft gelijk");
        let r = p.requests();
        assert_eq!((r.len(), &r[0].code), (1, &code));
        p.answer(&r[0].id, true).unwrap();
        assert_eq!(p.knock(tablet), Gate::Open);
        assert!(p.answer(&r[0].id, true).is_err());
        assert_eq!(p.listeners([].into_iter()), [(tablet, Gate::Open)]);
        // Na opnieuw starten nog steeds, na intrekken niet meer.
        let mut p = Peers::new(p.devices().to_vec());
        assert_eq!(p.knock(tablet), Gate::Open);
        p.revoke(tablet);
        assert!(matches!(p.knock(tablet), Gate::Waiting(_)));
        // Geweigerd: niet bij elk bericht opnieuw vragen.
        let id = p.requests()[0].id.clone();
        p.answer(&id, false).unwrap();
        assert_eq!(p.knock(tablet), Gate::Denied);
        assert!(p.requests().is_empty());
        p.forget_denied();
        assert!(matches!(p.knock(tablet), Gate::Waiting(_)));
    }

    #[test]
    fn app_volgt_zonder_tegen_te_werken() {
        let (a, b) = (ip("10.0.0.5"), ip("10.0.0.6"));
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let state = |v: f64| State::from([("/sterklicht/sub/1".to_string(), num(v))]);
        let mut f = Feedback::default();
        assert_eq!(f.step(a, &state(0.0), t).len(), 1);
        assert!(f.step(a, &state(0.0), ms(40)).is_empty(), "niets nieuws");
        f.step(b, &state(0.0), t);
        // A schuift: B gaat meteen mee, A krijgt pas daarna de echte stand.
        f.touch(a, "/Sterklicht/sub/1/", ms(100));
        assert!(f.step(a, &state(0.5), ms(140)).is_empty());
        assert_eq!(f.step(b, &state(0.5), ms(140))[0].args, [num(0.5)]);
        assert_eq!(f.step(a, &state(0.5), ms(360))[0].args, [num(0.5)]);
        // Ook als er niets veranderde: een knop die terugveert moet weer aan.
        f.touch(a, "/sterklicht/sub/1", ms(400));
        assert_eq!(f.step(a, &state(0.5), ms(700)).len(), 1);
        assert!(f.step(a, &state(0.5), ms(740)).is_empty());
        // Weg uit de show: op nul. En af en toe alles opnieuw.
        assert_eq!(f.step(b, &State::new(), ms(800))[0].args, [num(0.0)]);
        assert_eq!(f.step(a, &state(0.5), ms(10_001)).len(), 1);
        // Een grote show gaat in stukken, maar komt wel helemaal over.
        let big: State = (0..100).map(|i| (format!("/x/{i}"), num(1.0))).collect();
        let c = ip("10.0.0.7");
        let n: Vec<usize> = (0..4).map(|i| f.step(c, &big, ms(i * 40)).len()).collect();
        assert_eq!(n, [40, 40, 20, 0]);
    }

    #[test]
    fn stand_van_de_testshow() {
        let show = ShowControl::new(
            {
                let lib = crate::library::LibraryCtl::load(None);
                crate::testshow::build(&|k| lib.fixture(k)).unwrap()
            },
            None,
            4,
        );
        show.apply(ShowCmd::Go).unwrap();
        show.apply(ShowCmd::SubLevel { id: 1, level: 65535 }).unwrap();
        show.apply(ShowCmd::Blackout { on: Some(true) }).unwrap();
        let core = show.lock();
        let s = show_state(&core, Instant::now());
        let get = |a: &str| s.get(&format!("/sterklicht/{a}")).cloned();
        assert_eq!(get("sub/1"), Some(num(1.0)));
        assert_eq!(get("subtoggle/1"), Some(num(1.0)));
        assert_eq!(get("blackout"), Some(num(1.0)));
        assert_eq!(get("cue/1"), Some(num(1.0)));
        assert_eq!(get("cue/2"), Some(num(0.0)));
        let sub = &core.show.submasters.get(1).unwrap().name;
        assert_eq!(get("tekst/sub/1"), Some(OscArg::Text(sub.clone())));
        let Some(OscArg::Text(cue)) = get("tekst/cue") else { panic!() };
        assert!(cue.starts_with("1 "), "{cue}");
    }
}
