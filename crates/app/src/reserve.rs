//! Reservecomputer: een tweede computer loopt mee met de show en neemt het
//! licht over als de eerste uitvalt.
//!
//! De twee computers hebben één TCP-verbinding. Wie het licht heeft, stuurt
//! tien keer per seconde de volledige stand ([`Live`]) en na elke wijziging de
//! show; de ander neemt die over en houdt zijn netwerkuitgangen stil ([`Gate`]).
//! Het werkt in beide richtingen: komt de hoofdcomputer terug na een storing,
//! dan loopt hij mee met de reserve tot iemand het licht terughaalt.
//!
//! Regels:
//! - Stilte langer dan [`TIMEOUT`]: de meelopende computer neemt het over (de
//!   reserve alleen als "vanzelf overnemen" aan staat).
//! - Wordt de hoofdcomputer gewoon afgesloten, dan neemt de reserve niets over.
//! - Hadden ze allebei het licht (kabel los, beide nog aan), dan kiest
//!   [`main_leads`] bij het weerzien wie het houdt.
//!
//! Alles gebeurt in één eigen thread; de uitvoerlus wacht er nooit op.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sterklicht_core::{Gate, Sending};
use sterklicht_lang::tr;
use sterklicht_show::Show;

use crate::show::{Changed, Live};
use crate::web::{self, show_msgs, to_json, AppState, ServerMsg};

/// Zo lang mag het stil zijn voordat de ander als uitgevallen telt.
const TIMEOUT: Duration = Duration::from_millis(1500);
/// Zo lang kijkt een computer na het starten of de ander het licht heeft.
const START_WAIT: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(25);
const SYNC_EVERY: Duration = Duration::from_millis(100);
/// Bij slepen aan een schuif niet elke tussenstand van de hele show sturen.
const SHOW_EVERY: Duration = Duration::from_millis(250);
const BEAT_EVERY: Duration = Duration::from_millis(250);
const RETRY_EVERY: Duration = Duration::from_millis(500);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(300);
/// Zo vaak zoekt de reserve de hoofdcomputer op een ander adres.
const SEARCH_EVERY: Duration = Duration::from_secs(10);
const TAKE_TIMEOUT: Duration = Duration::from_secs(1);
/// Verschil dat telt bij de vraag wie er het laatst is bediend.
const CLEARLY: f64 = 1.0;

/// Een video gaat in stukken naar de reserve; blijft er een uit, dan na deze
/// tijd opnieuw vragen.
const VIDEO_PIECE: usize = 128 * 1024;
const VIDEO_RETRY: Duration = Duration::from_secs(5);

const PROTOCOL: u32 = 1;
const QUESTION: &[u8] = b"sterklicht-reserve?";
/// Grootste bericht van een onbekende, en van de gekoppelde computer.
const MAX_GUEST: usize = 16 * 1024;
const MAX_MESSAGE: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Geen reservecomputer in gebruik.
    #[default]
    Off,
    /// De hoofdcomputer.
    Main,
    /// De reserve.
    Backup,
}

/// Bewaarde instellingen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReserveSettings {
    pub role: Role,
    /// Sleutel waarmee de twee elkaar herkennen; leeg = nog niet gekoppeld.
    pub key: String,
    /// Naam van de andere computer.
    pub peer: String,
    /// Reserve: het adres van de hoofdcomputer (`ip` of `ip:poort`).
    pub address: String,
    /// Reserve: vanzelf overnemen als de hoofdcomputer uitvalt.
    pub auto: bool,
    /// Reserve: had het licht toen hij voor het laatst draaide. Zo gaat het
    /// licht weer aan als de reserve zelf vastloopt en herstart.
    pub has_light: bool,
}

impl Default for ReserveSettings {
    fn default() -> Self {
        Self {
            role: Role::Off,
            key: String::new(),
            peer: String::new(),
            address: String::new(),
            auto: true,
            has_light: false,
        }
    }
}

impl ReserveSettings {
    /// Prioriteit op sACN. De reserve net iets hoger: valt de hoofdcomputer uit,
    /// dan luisteren nodes direct naar de reserve, zonder eerst te wachten tot
    /// de oude bron verlopen is.
    pub fn sacn_priority(&self) -> u8 {
        match self.role {
            Role::Backup => sterklicht_output::sacn::DEFAULT_PRIORITY + 1,
            _ => sterklicht_output::sacn::DEFAULT_PRIORITY,
        }
    }

    fn start_duty(&self) -> Duty {
        match self.role {
            Role::Off => Duty::Light,
            Role::Main if self.key.is_empty() => Duty::Light,
            Role::Main => Duty::Waiting,
            Role::Backup if self.has_light => Duty::Waiting,
            Role::Backup => Duty::Following,
        }
    }
}

/// Wat deze computer nu doet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Duty {
    /// Heeft het licht.
    #[default]
    Light,
    /// Loopt mee; de ander heeft het licht.
    Following,
    /// Net gestart: kijkt eerst of de ander het licht heeft.
    Waiting,
}

/// Stand voor de schermen.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ReserveInfo {
    pub role: Role,
    pub duty: Duty,
    /// Naam van deze computer.
    pub name: String,
    /// Naam en adres van de ander.
    pub peer: String,
    pub address: String,
    pub paired: bool,
    /// Is er nu verbinding met de ander?
    pub linked: bool,
    /// Loopt show en stand gelijk (reserve klaar om over te nemen)?
    pub synced: bool,
    pub auto: bool,
    /// De ander is met opzet afgesloten.
    pub closed: bool,
    /// Heeft het licht overgenomen omdat de ander uitviel.
    pub took_over: bool,
    /// Reserve: deze code moet op de hoofdcomputer staan.
    pub code: Option<String>,
    /// Hoofdcomputer: een reserve wil koppelen.
    pub request: Option<Request>,
    pub note: Option<String>,
    pub warnings: Vec<String>,
    pub searching: bool,
    pub found: Vec<Found>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub name: String,
    pub ip: String,
    pub code: String,
}

/// Een hoofdcomputer in het netwerk.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub name: String,
    pub address: String,
}

/// Wat een scherm kan vragen.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Order {
    /// Rol kiezen; bij de reserve met het adres van de hoofdcomputer.
    Role {
        role: Role,
        #[serde(default)]
        address: String,
    },
    /// Hoofdcomputers zoeken in het netwerk.
    Find,
    /// De reserve die wil koppelen toestaan of weigeren.
    Answer {
        ok: bool,
    },
    Auto {
        on: bool,
    },
    /// Het licht hierheen halen.
    Take,
    /// Het licht aan de ander geven.
    Give,
}

enum Event {
    Order(Order),
    Message(u64, Box<Msg>, Option<Box<Show>>),
    Closed(u64, Option<String>),
    Found(Vec<Found>),
    /// Sterklicht stopt. `planned`: iemand sluit het programma af.
    Quit {
        planned: bool,
        done: Sender<()>,
    },
}

/// Bediening van de reservecomputer vanuit de rest van het programma.
#[derive(Clone)]
pub struct ReserveCtl {
    info: Arc<Mutex<ReserveInfo>>,
    events: Arc<Mutex<Sender<Event>>>,
    gate: Gate,
    /// Iemand sluit het programma met opzet af (ook als dat via SIGTERM loopt).
    planned: Arc<AtomicBool>,
    /// Het systeem stopt het programma.
    terminated: Arc<AtomicBool>,
}

/// Het andere eind van [`ReserveCtl`], voor [`spawn`].
pub struct Events(Receiver<Event>);

impl ReserveCtl {
    pub fn new(settings: &ReserveSettings) -> (Self, Events) {
        let (tx, rx) = mpsc::channel();
        let gate = Gate::default();
        if settings.start_duty() != Duty::Light {
            gate.set(Sending::Nothing);
        }
        let ctl = Self {
            info: Arc::default(),
            events: Arc::new(Mutex::new(tx)),
            gate,
            planned: Arc::default(),
            terminated: Arc::default(),
        };
        (ctl, Events(rx))
    }

    pub fn gate(&self) -> Gate {
        self.gate.clone()
    }

    pub fn info(&self) -> ReserveInfo {
        self.info.lock().map(|i| i.clone()).unwrap_or_default()
    }

    fn send(&self, e: Event) {
        if let Ok(tx) = self.events.lock() {
            let _ = tx.send(e);
        }
    }

    pub fn order(&self, o: Order) {
        self.send(Event::Order(o));
    }

    /// Iemand kiest Afsluiten, Uitzetten of een update.
    pub fn plan_quit(&self) {
        self.planned.store(true, Ordering::SeqCst);
    }

    /// Het systeem vraagt het programma te stoppen (SIGTERM, alleen Linux).
    #[cfg(unix)]
    pub fn terminate(&self) {
        self.terminated.store(true, Ordering::SeqCst);
    }

    /// Laat de ander weten dat deze computer stopt. Wacht kort op het versturen.
    pub fn quit(&self) {
        let planned =
            self.planned.load(Ordering::SeqCst) || !self.terminated.load(Ordering::SeqCst);
        let (done, wait) = mpsc::channel();
        self.send(Event::Quit { planned, done });
        let _ = wait.recv_timeout(Duration::from_millis(1200));
    }
}

/// Wat de ene computer over de andere moet weten.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Facts {
    name: String,
    version: String,
    universes: u16,
    artnet: bool,
    sacn: bool,
    usb: usize,
}

/// De aanspraak op het licht van de reserve bij het verbinden.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Claim {
    has_light: bool,
    /// Hoeveel seconden geleden er iets is bediend sinds de reserve het licht heeft.
    operated: Option<f64>,
    /// Welke start van de hoofdcomputer de reserve het laatst zag.
    main_run: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Msg {
    /// Reserve naar hoofd, als eerste.
    Hello {
        protocol: u32,
        key: String,
        run: u64,
        facts: Facts,
        claim: Claim,
    },
    /// Hoofd: nog niet gekoppeld, deze code staat op het scherm.
    Code {
        code: String,
    },
    /// Hoofd: niet (meer) gekoppeld.
    Denied {
        reason: String,
    },
    /// Hoofd: gekoppeld. `main_leads`: de hoofdcomputer heeft het licht.
    Welcome {
        key: String,
        run: u64,
        facts: Facts,
        main_leads: bool,
    },
    /// Van wie het licht heeft naar wie meeloopt.
    Sync(Box<Sync>),
    /// Van wie meeloopt: ik ben er nog.
    Beat,
    Facts(Facts),
    /// Van wie meeloopt: stuur dit stuk van een video die ik nog niet heb.
    Want {
        hash: String,
        from: usize,
    },
    /// Een stuk van een videobestand (base64). In stukken, zodat de stand van
    /// het licht er gewoon tussendoor kan.
    Video {
        hash: String,
        from: usize,
        size: usize,
        data: String,
    },
    /// Geef mij het licht.
    Take,
    /// Ik word met opzet afgesloten.
    Bye,
}

#[derive(Debug, Serialize, Deserialize)]
struct Sync {
    /// Alleen als de show veranderd is.
    show: Option<String>,
    live: Live,
    /// Losse kanalen (tabblad Kanalen) die niet op 0 staan.
    dmx: Vec<(u16, u16, u8)>,
    /// Teller van de uitvoerlus: staat die stil, dan komt er geen licht meer uit.
    frame: u64,
    /// Vanaf nu heb jij het licht.
    yours: bool,
}

/// Beide computers hadden het licht, of de reserve heeft het en de
/// hoofdcomputer is net terug. Wie houdt het? Het licht mag niet springen, dus:
/// wie het laatst is bediend. Is er nergens iets bediend, dan de hoofdcomputer,
/// behalve als die intussen opnieuw is gestart (dan klopt zijn stand niet meer).
fn main_leads(main_operated: Option<f64>, main_run: u64, claim: &Claim) -> bool {
    match (main_operated, claim.operated) {
        (Some(m), Some(r)) => m <= r + CLEARLY,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => claim.main_run == Some(main_run),
    }
}

/// Verschillen waardoor de reserve niet hetzelfde licht zou geven.
fn differences(main: &Facts, backup: &Facts) -> Vec<String> {
    let mut out = Vec::new();
    if main.version != backup.version {
        out.push(tr!(
            "De computers hebben niet dezelfde versie van Sterklicht ({} en {}). Zet op allebei dezelfde." => "The computers do not run the same version of Sterklicht ({} and {}). Put the same one on both.",
            main.version, backup.version
        ));
    }
    if backup.universes < main.universes {
        out.push(tr!(
            "De hoofdcomputer heeft {} universes en de reserve {}. Zet het op de reserve ook op {} (Beheer › Netwerk)." => "The main computer has {} universes and the backup {}. Set the backup to {} too (Settings › Network).",
            main.universes, backup.universes, main.universes
        ));
    }
    for (name, m, b) in [("Art-Net", main.artnet, backup.artnet), ("sACN", main.sacn, backup.sacn)]
    {
        if m && !b {
            out.push(tr!(
                "De hoofdcomputer stuurt {name}, de reserve niet. Zet het op de reserve ook aan (Beheer › Netwerk)." => "The main computer sends {name}, the backup does not. Turn it on on the backup too (Settings › Network)."
            ));
        }
    }
    if main.usb > 0 && backup.usb == 0 {
        out.push(
            tr("Aan de hoofdcomputer hangt USB-DMX. Stel op de reserve ook een adapter in (Beheer › Netwerk), en steek na het overnemen de kabel of adapter over.", "USB DMX is attached to the main computer. Set up an adapter on the backup too (Settings › Network), and move the cable or adapter across after the takeover.")
                .into(),
        );
    }
    out
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("willekeurige getallen van het systeem");
    b
}

fn parse_address(text: &str, port: u16) -> Result<SocketAddr, String> {
    let t = text.trim();
    t.parse::<SocketAddr>()
        .or_else(|_| t.parse::<Ipv4Addr>().map(|ip| SocketAddr::from((ip, port))))
        .map_err(|_| tr!("\"{t}\" is geen IP-adres (bijv. 192.168.1.20)" => "\"{t}\" is not an IP address (e.g. 192.168.1.20)"))
}

/// Antwoord van een hoofdcomputer op de zoekvraag.
#[derive(Serialize, Deserialize)]
struct Answer {
    sterklicht_reserve: u32,
    name: String,
    port: u16,
    run: u64,
}

/// Vraagt in het netwerk welke computers hoofdcomputer zijn.
fn find(targets: &[Ipv4Addr], port: u16, me: u64) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let Ok(s) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return out };
    let _ = s.set_broadcast(true);
    let _ = s.set_read_timeout(Some(Duration::from_millis(100)));
    let start = Instant::now();
    let mut asked = 0;
    let mut buf = [0u8; 1024];
    while start.elapsed() < Duration::from_millis(1500) {
        // Drie keer vragen: een pakketje kan wegraken.
        if start.elapsed() >= Duration::from_millis(400) * asked && asked < 3 {
            asked += 1;
            for t in targets {
                let _ = s.send_to(QUESTION, (*t, port));
            }
        }
        let Ok((n, from)) = s.recv_from(&mut buf) else { continue };
        let Ok(a) = serde_json::from_slice::<Answer>(&buf[..n]) else { continue };
        let address = if a.port == port {
            from.ip().to_string()
        } else {
            format!("{}:{}", from.ip(), a.port)
        };
        if a.run != me && !out.iter().any(|f| f.address == address) {
            out.push(Found { name: a.name.chars().take(60).collect(), address });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.address.cmp(&b.address)));
    out
}

fn broadcasts() -> Vec<Ipv4Addr> {
    let mut t: Vec<Ipv4Addr> =
        crate::network::list_interfaces().into_iter().filter_map(|i| i.broadcast).collect();
    t.push(Ipv4Addr::BROADCAST);
    t.sort();
    t.dedup();
    t
}

/// Een open verbinding met een andere computer.
struct Conn {
    id: u64,
    stream: TcpStream,
    ip: IpAddr,
    opened: Instant,
    /// Wanneer er voor het laatst iets binnenkwam (ook halve berichten).
    heard: Arc<Mutex<Instant>>,
    /// Gekoppeld: dan mogen berichten groot zijn.
    trusted: Arc<AtomicBool>,
    facts: Facts,
    /// Versie van de show die de ander heeft.
    sent_rev: Option<u64>,
    sent_show: Option<Instant>,
    sent_sync: Option<Instant>,
    sent_beat: Instant,
    /// Uitvoerlus van de ander: teller, en sinds wanneer die daar staat.
    frame: Option<(u64, Instant)>,
    /// Die teller staat stil: de ander leeft nog, maar stuurt geen licht meer.
    stuck: bool,
    taking: Option<Instant>,
}

impl Conn {
    fn new(id: u64, stream: TcpStream, trusted: bool, tx: Sender<Event>) -> std::io::Result<Self> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let ip = stream.peer_addr()?.ip();
        let now = Instant::now();
        let heard = Arc::new(Mutex::new(now));
        let trusted = Arc::new(AtomicBool::new(trusted));
        let reader = stream.try_clone()?;
        {
            let (heard, trusted) = (heard.clone(), trusted.clone());
            std::thread::Builder::new()
                .name("reserve-lezen".into())
                .spawn(move || read_loop(id, reader, &heard, &trusted, &tx))?;
        }
        Ok(Self {
            id,
            stream,
            ip,
            opened: now,
            heard,
            trusted,
            facts: Facts::default(),
            sent_rev: None,
            sent_show: None,
            sent_sync: None,
            sent_beat: now,
            frame: None,
            stuck: false,
            taking: None,
        })
    }

    fn send(&mut self, m: &Msg) -> bool {
        let Ok(mut text) = serde_json::to_string(m) else { return false };
        text.push('\n');
        let ok = self.stream.write_all(text.as_bytes()).is_ok();
        if !ok {
            // De lezer merkt dit en meldt de verbinding af.
            let _ = self.stream.shutdown(Shutdown::Both);
        }
        ok
    }

    fn heard(&self) -> Instant {
        self.heard.lock().map(|h| *h).unwrap_or(self.opened)
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

fn read_loop(
    id: u64,
    mut s: TcpStream,
    heard: &Mutex<Instant>,
    trusted: &AtomicBool,
    tx: &Sender<Event>,
) {
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    let mark = || {
        if let Ok(mut h) = heard.lock() {
            *h = Instant::now();
        }
    };
    let error = loop {
        let n = match s.read(&mut chunk) {
            Ok(0) => break None,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break None,
        };
        mark();
        let mut rest = &chunk[..n];
        while let Some(i) = rest.iter().position(|b| *b == b'\n') {
            buf.extend_from_slice(&rest[..i]);
            rest = &rest[i + 1..];
            let parsed = serde_json::from_slice::<Msg>(&buf).map_err(|e| e.to_string());
            buf.clear();
            let sent = parsed.and_then(|mut m| {
                // Een grote show lezen kost tijd: hier, niet in de regelthread.
                let show = match &mut m {
                    Msg::Sync(s) => s.show.take().map(|t| Show::from_json(&t)).transpose()?,
                    _ => None,
                };
                mark();
                Ok(tx.send(Event::Message(id, Box::new(m), show.map(Box::new))).is_ok())
            });
            match sent {
                Ok(true) => {}
                Ok(false) => return,
                Err(e) => {
                    log::warn!("Reservecomputer: onleesbaar bericht: {e}");
                    let text = tr("De computers begrijpen elkaar niet. Zet op allebei dezelfde versie van Sterklicht.", "The computers do not understand each other. Put the same version of Sterklicht on both.");
                    let _ = s.shutdown(Shutdown::Both);
                    let _ = tx.send(Event::Closed(id, Some(text.into())));
                    return;
                }
            }
        }
        buf.extend_from_slice(rest);
        let max = if trusted.load(Ordering::SeqCst) { MAX_MESSAGE } else { MAX_GUEST };
        if buf.len() > max {
            let _ = s.shutdown(Shutdown::Both);
            break Some(
                tr("Er kwam een te groot bericht binnen.", "A message that is too large came in.")
                    .to_string(),
            );
        }
    };
    let _ = tx.send(Event::Closed(id, error));
}

/// Een video die van de andere computer komt.
struct Fetch {
    hash: String,
    got: Vec<u8>,
    asked: Instant,
}

/// Het stuk van een videobestand vanaf `from`.
fn video_piece(bytes: &[u8], from: usize) -> Option<&[u8]> {
    bytes.get(from..).filter(|b| !b.is_empty()).map(|b| &b[..b.len().min(VIDEO_PIECE)])
}

struct Worker {
    state: AppState,
    events: Receiver<Event>,
    tx: Sender<Event>,
    port: u16,
    /// Kenmerk van deze start van het programma.
    run: u64,
    set: ReserveSettings,
    info: ReserveInfo,
    fetch: Option<Fetch>,
    duty: Duty,
    /// Wanneer deze computer het licht kreeg of kwijtraakte.
    since: Instant,
    synced: bool,
    listener: Option<TcpListener>,
    answer: Option<UdpSocket>,
    /// De gekoppelde computer.
    conn: Option<Conn>,
    /// Verbindingen die zich nog niet hebben voorgesteld of nog wachten.
    guests: Vec<Conn>,
    /// Wie van de gasten er wil koppelen.
    asking: Option<u64>,
    next_id: u64,
    next_try: Instant,
    next_search: Instant,
    /// De verbinding viel weg; sindsdien is er niets meer gehoord.
    lost: Option<Instant>,
    /// Sinds wanneer de verbinding weg is (voor [`main_leads`]).
    split: Instant,
    main_run: Option<u64>,
    /// Is de eigen show al veiliggesteld voordat die van de ander kwam?
    saved_own: bool,
    last_facts: Facts,
    last_prog: String,
    last_masters: String,
}

/// Start de regelthread.
pub fn spawn(state: AppState, events: Events, port: u16) {
    let ctl = state.reserve();
    let Ok(tx) = ctl.events.lock().map(|t| t.clone()) else { return };
    let set = state.reserve_settings();
    let now = Instant::now();
    let mut w = Worker {
        duty: set.start_duty(),
        state,
        events: events.0,
        tx,
        port,
        run: u64::from_le_bytes(random()),
        info: ReserveInfo { name: computer_name(), ..Default::default() },
        set,
        since: now,
        synced: false,
        fetch: None,
        listener: None,
        answer: None,
        conn: None,
        guests: Vec::new(),
        asking: None,
        next_id: 1,
        next_try: now,
        next_search: now + SEARCH_EVERY,
        lost: None,
        split: now,
        main_run: None,
        saved_own: false,
        last_facts: Facts::default(),
        last_prog: String::new(),
        last_masters: String::new(),
    };
    // Meteen, niet pas als de thread loopt: er mag niets worden bediend of gestuurd.
    w.apply_duty();
    w.open_ports();
    w.publish();
    std::thread::Builder::new()
        .name("reserve".into())
        .spawn(move || w.run())
        .expect("kan de thread voor de reservecomputer niet starten");
}

fn computer_name() -> String {
    match sterklicht_output::rdm::host_name() {
        n if n.is_empty() => tr("Lichttafel", "Lighting desk").into(),
        n => n.chars().take(60).collect(),
    }
}

impl Worker {
    fn run(mut self) {
        let mut last = std::time::SystemTime::now();
        loop {
            // Heeft deze computer stilgestaan (vastgelopen, slaapstand), dan is
            // zijn stand verouderd. Dat telt als een nieuwe start: had de reserve
            // het licht genomen, dan houdt die het (zie `main_leads`). Gewone
            // kloktijd, want de andere klok staat in slaapstand stil.
            let now = std::time::SystemTime::now();
            if now.duration_since(last).is_ok_and(|d| d > TIMEOUT) {
                self.run = u64::from_le_bytes(random());
            }
            last = now;
            match self.events.recv_timeout(TICK) {
                Ok(Event::Quit { planned, done }) => {
                    self.quit(planned);
                    let _ = done.send(());
                    return;
                }
                Ok(e) => self.event(e),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tick();
            self.publish();
        }
    }

    fn quit(&mut self, planned: bool) {
        if planned {
            if let Some(c) = &mut self.conn {
                c.send(&Msg::Bye);
            }
            // Volgende keer starten is geen herstel van een storing.
            if self.set.has_light {
                self.set.has_light = false;
                self.save();
            }
        }
        self.conn = None;
        self.guests.clear();
    }

    // --- Rol en taak ---------------------------------------------------------

    fn save(&mut self) {
        let set = self.set.clone();
        if let Err(e) = web::save_settings(&self.state, |s| s.reserve = set) {
            self.info.note = Some(e);
        }
    }

    /// Zet de uitgangen en de bediening volgens `duty`.
    fn apply_duty(&self) {
        let sending = match self.duty {
            Duty::Light => Sending::All,
            // Een eigen USB-adapter stuurt gewoon mee: dezelfde stand, en niemand
            // anders kan bij die lampen.
            Duty::Following if self.synced && !self.info.closed => Sending::OwnOnly,
            _ => Sending::Nothing,
        };
        if self.duty == Duty::Light {
            // Eerst de show vrijgeven, dan pas sturen; bij het afgeven andersom.
            self.state.show_control().set_passive(false);
            self.state.reserve().gate.set(sending);
        } else {
            self.state.reserve().gate.set(sending);
            self.state.show_control().set_passive(true);
        }
    }

    fn set_duty(&mut self, duty: Duty) {
        if duty != self.duty {
            self.duty = duty;
            self.since = Instant::now();
        }
        self.apply_duty();
        let has = self.set.role == Role::Backup && duty == Duty::Light && !self.set.key.is_empty();
        if self.set.has_light != has {
            self.set.has_light = has;
            self.save();
        }
    }

    /// Deze computer krijgt het licht.
    fn take_light(&mut self, why: &str) {
        log::info!("Reservecomputer: deze computer heeft nu het licht ({why})");
        self.lost = None;
        self.set_duty(Duty::Light);
        self.state.show_control().save_now();
        self.state.close_welcome();
        if let Some(c) = &mut self.conn {
            c.taking = None;
            c.frame = None;
            c.stuck = false;
            c.sent_sync = None;
            // De ander heeft precies deze show al.
            c.sent_rev = self.synced.then(|| self.state.show_control().lock().rev);
        }
    }

    /// De ander krijgt het licht, met de laatste stand erbij.
    fn give_light(&mut self) {
        if self.conn.is_none() {
            return;
        }
        log::info!("Reservecomputer: de andere computer krijgt het licht");
        self.synced = true;
        self.info.took_over = false;
        self.info.closed = false;
        self.set_duty(Duty::Following);
        self.send_sync(true);
        if let Some(c) = &mut self.conn {
            c.frame = None;
            c.stuck = false;
            c.sent_beat = Instant::now();
        }
    }

    fn open_ports(&mut self) {
        self.listener = None;
        self.answer = None;
        if self.set.role != Role::Main {
            return;
        }
        let all = (Ipv4Addr::UNSPECIFIED, self.port);
        match TcpListener::bind(all).and_then(|l| l.set_nonblocking(true).map(|_| l)) {
            Ok(l) => self.listener = Some(l),
            Err(e) => {
                self.info.note = Some(tr!(
                    "De reservecomputer kan niet verbinden: poort {} is bezet ({e})." => "The backup computer cannot connect: port {} is in use ({e}).",
                    self.port
                ))
            }
        }
        self.answer = UdpSocket::bind(all).and_then(|s| s.set_nonblocking(true).map(|_| s)).ok();
    }

    fn set_role(&mut self, role: Role, address: String) {
        self.info.note = None;
        if role == Role::Backup {
            if let Err(e) = parse_address(&address, self.port) {
                self.info.note = Some(e);
                return;
            }
        }
        let same = role == self.set.role;
        if same && (role != Role::Backup || address.trim() == self.set.address) {
            self.next_try = Instant::now();
            return;
        }
        // De ander laten weten dat de koppeling voorbij is.
        if let Some(mut c) = self.conn.take() {
            if self.set.role == Role::Main {
                c.send(&Msg::Denied {
                    reason: tr(
                        "De koppeling is op de hoofdcomputer gestopt.",
                        "Pairing was stopped on the main computer.",
                    )
                    .into(),
                });
            } else {
                c.send(&Msg::Bye);
            }
        }
        self.guests.clear();
        self.asking = None;
        self.lost = None;
        self.synced = false;
        self.main_run = None;
        self.info.code = None;
        self.info.closed = false;
        self.info.took_over = false;
        self.info.warnings.clear();
        let auto = self.set.auto;
        let address = if role == Role::Backup { address.trim().to_string() } else { String::new() };
        self.set = ReserveSettings { role, address, auto, ..Default::default() };
        self.save();
        // Tot er gekoppeld is, blijft het licht zoals het is; zonder
        // reservecomputer heeft deze computer het altijd zelf.
        if role != Role::Backup {
            self.set_duty(Duty::Light);
        }
        self.open_ports();
        self.next_try = Instant::now();
        // Andere prioriteit op sACN.
        self.state.rebuild_outputs();
    }

    // --- Gebeurtenissen -------------------------------------------------------

    fn event(&mut self, e: Event) {
        match e {
            Event::Order(o) => self.order(o),
            Event::Found(list) => self.found(list),
            Event::Closed(id, error) => self.closed(id, error),
            Event::Message(id, m, show) => {
                if self.conn.as_ref().is_some_and(|c| c.id == id) {
                    self.message(*m, show);
                } else if self.guests.iter().any(|c| c.id == id) {
                    self.guest_message(id, *m);
                }
            }
            Event::Quit { .. } => {}
        }
    }

    fn order(&mut self, o: Order) {
        match o {
            Order::Role { role, address } => self.set_role(role, address),
            Order::Find => self.search(),
            Order::Auto { on } => {
                self.set.auto = on;
                self.save();
            }
            Order::Answer { ok } => self.answer_request(ok),
            Order::Take => self.take(),
            Order::Give => {
                if self.duty == Duty::Light && self.info.synced {
                    self.give_light();
                }
            }
        }
    }

    /// Het licht hierheen halen: netjes vragen als de ander er is, anders gewoon nemen.
    fn take(&mut self) {
        if self.duty == Duty::Light {
            return;
        }
        self.info.took_over = false;
        if let Some(c) = &mut self.conn {
            if c.send(&Msg::Take) {
                c.taking = Some(Instant::now());
                return;
            }
        }
        self.take_light("met de hand");
        self.state.show_control().mark_operated();
    }

    fn search(&mut self) {
        if self.info.searching {
            return;
        }
        self.info.searching = true;
        let (tx, port, run) = (self.tx.clone(), self.port, self.run);
        std::thread::spawn(move || {
            let _ = tx.send(Event::Found(find(&broadcasts(), port, run)));
        });
    }

    fn found(&mut self, list: Vec<Found>) {
        self.info.searching = false;
        // De hoofdcomputer kan een ander adres hebben gekregen.
        if self.set.role == Role::Backup && self.conn.is_none() && !self.set.key.is_empty() {
            let mut same = list.iter().filter(|f| f.name == self.set.peer);
            if let (Some(f), None) = (same.next(), same.next()) {
                if f.address != self.set.address {
                    self.set.address = f.address.clone();
                    self.next_try = Instant::now();
                    self.save();
                }
            }
        }
        self.info.found = list;
    }

    fn closed(&mut self, id: u64, error: Option<String>) {
        if self.conn.as_ref().is_some_and(|c| c.id == id) {
            if error.is_some() {
                self.info.note = error;
            }
            self.drop_conn();
        } else {
            self.guests.retain(|c| c.id != id);
            if self.asking == Some(id) {
                self.asking = None;
                self.info.request = None;
            }
        }
    }

    /// De verbinding is weg. Overnemen gebeurt pas als het lang genoeg stil is.
    fn drop_conn(&mut self) {
        let Some(c) = self.conn.take() else { return };
        self.split = Instant::now();
        self.next_try = self.split;
        self.next_search = self.split + SEARCH_EVERY;
        if self.duty == Duty::Following && self.synced {
            self.lost = Some(c.heard());
        }
        if !self.set.key.is_empty() {
            log::warn!("Reservecomputer: verbinding met {} is weg", self.set.peer);
        }
        self.info.code = None;
    }

    // --- Hoofdcomputer: verbindingen aannemen ----------------------------------

    fn accept(&mut self) {
        let Some(l) = &self.listener else { return };
        while let Ok((stream, _)) = l.accept() {
            if self.guests.len() >= 4 {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            if let Ok(c) = Conn::new(id, stream, false, self.tx.clone()) {
                self.guests.push(c);
            }
        }
        if let Some(s) = &self.answer {
            let mut buf = [0u8; 64];
            while let Ok((n, from)) = s.recv_from(&mut buf) {
                if &buf[..n] != QUESTION {
                    continue;
                }
                let a = Answer {
                    sterklicht_reserve: PROTOCOL,
                    name: self.info.name.clone(),
                    port: self.port,
                    run: self.run,
                };
                if let Ok(t) = serde_json::to_vec(&a) {
                    let _ = s.send_to(&t, from);
                }
            }
        }
        // Wie zich niet voorstelt, gaat weg.
        let asking = self.asking;
        self.guests.retain(|c| Some(c.id) == asking || c.opened.elapsed() < Duration::from_secs(5));
    }

    fn guest_message(&mut self, id: u64, m: Msg) {
        let Msg::Hello { protocol, key, run, facts, claim } = m else { return };
        let Some(i) = self.guests.iter().position(|c| c.id == id) else { return };
        let mut c = self.guests.swap_remove(i);
        if self.asking == Some(id) {
            return;
        }
        let deny = |c: &mut Conn, reason: &str| {
            c.send(&Msg::Denied { reason: reason.into() });
        };
        if run == self.run {
            return deny(
                &mut c,
                tr(
                    "Dit is het adres van deze computer zelf.",
                    "This is the address of this computer itself.",
                ),
            );
        }
        if protocol != PROTOCOL {
            return deny(
                &mut c,
                tr(
                    "Zet op beide computers dezelfde versie van Sterklicht.",
                    "Put the same version of Sterklicht on both computers.",
                ),
            );
        }
        c.facts = facts;
        if !key.is_empty() {
            if self.set.key != key {
                return deny(
                    &mut c,
                    tr(
                        "De koppeling is op de hoofdcomputer gestopt.",
                        "Pairing was stopped on the main computer.",
                    ),
                );
            }
            // De reserve is terug (of opnieuw gestart).
            let leads = match (self.duty, claim.has_light) {
                (_, false) => true,
                (Duty::Light, true) => {
                    let mine = self.state.show_control().operated_since(self.split);
                    main_leads(mine, self.run, &claim)
                }
                (_, true) => false,
            };
            return self.welcome(c, leads);
        }
        if self.asking.is_some() {
            return deny(
                &mut c,
                tr(
                    "Er wil al een andere computer koppelen. Probeer het zo nog eens.",
                    "Another computer already wants to pair. Try again in a moment.",
                ),
            );
        }
        let code = format!("{:04}", u32::from_le_bytes(random()) % 10_000);
        c.send(&Msg::Code { code: code.clone() });
        self.info.request =
            Some(Request { name: c.facts.name.clone(), ip: c.ip.to_string(), code });
        self.asking = Some(c.id);
        self.guests.push(c);
    }

    fn answer_request(&mut self, ok: bool) {
        self.info.request = None;
        let Some(id) = self.asking.take() else { return };
        let Some(i) = self.guests.iter().position(|c| c.id == id) else { return };
        let mut c = self.guests.swap_remove(i);
        if !ok {
            c.send(&Msg::Denied {
                reason: tr(
                    "De hoofdcomputer heeft het koppelen geweigerd.",
                    "The main computer denied the pairing.",
                )
                .into(),
            });
            return;
        }
        if let Some(mut old) = self.conn.take() {
            old.send(&Msg::Denied {
                reason: tr(
                    "Er is een andere reservecomputer gekoppeld.",
                    "Another backup computer has been paired.",
                )
                .into(),
            });
        }
        self.set.key = crate::pairing::random_hex(16);
        self.set.peer = c.facts.name.clone();
        self.save();
        self.welcome(c, true);
    }

    /// Hoofdcomputer: deze reserve hoort erbij.
    fn welcome(&mut self, mut c: Conn, main_leads: bool) {
        c.trusted.store(true, Ordering::SeqCst);
        let m = Msg::Welcome {
            key: self.set.key.clone(),
            run: self.run,
            facts: self.last_facts.clone(),
            main_leads,
        };
        if !c.send(&m) {
            return;
        }
        log::info!(
            "Reservecomputer {} ({}) verbonden; het licht is {}",
            c.facts.name,
            c.ip,
            if main_leads { "hier" } else { "daar" }
        );
        self.info.peer = c.facts.name.clone();
        self.set.peer = c.facts.name.clone();
        self.info.address = c.ip.to_string();
        self.info.closed = false;
        self.info.note = None;
        self.lost = None;
        self.conn = Some(c);
        if main_leads {
            // Hij had het al, of niemand had het.
            if self.duty != Duty::Light {
                self.synced = false;
                self.take_light("de reserve loopt mee");
            }
        } else {
            self.info.took_over = false;
            self.synced = false;
            self.set_duty(Duty::Following);
        }
    }

    // --- Reserve: verbinden -----------------------------------------------------

    fn connect(&mut self) {
        let now = Instant::now();
        if self.set.address.is_empty() || now < self.next_try {
            return;
        }
        let Ok(addr) = parse_address(&self.set.address, self.port) else { return };
        let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT);
        self.next_try = Instant::now() + RETRY_EVERY;
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                if self.set.key.is_empty() && self.info.note.is_none() {
                    self.info.note = Some(tr!(
                        "Geen verbinding met {addr} ({e}). Staat de andere computer aan en is hij als hoofdcomputer ingesteld?" => "No connection to {addr} ({e}). Is the other computer on and set as the main computer?"
                    ));
                }
                if !self.set.key.is_empty() && now >= self.next_search {
                    self.next_search = now + SEARCH_EVERY;
                    self.search();
                }
                return;
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        let Ok(mut c) = Conn::new(id, stream, true, self.tx.clone()) else { return };
        let has_light = self.duty == Duty::Light && !self.set.key.is_empty();
        let hello = Msg::Hello {
            protocol: PROTOCOL,
            key: self.set.key.clone(),
            run: self.run,
            facts: self.last_facts.clone(),
            claim: Claim {
                has_light,
                operated: self.state.show_control().operated_since(self.since),
                main_run: self.main_run,
            },
        };
        if c.send(&hello) {
            self.info.note = None;
            self.conn = Some(c);
        }
    }

    // --- Berichten van de gekoppelde computer -------------------------------------

    fn message(&mut self, m: Msg, show: Option<Box<Show>>) {
        match m {
            Msg::Hello { .. } | Msg::Beat => {}
            Msg::Code { code } => self.info.code = Some(code),
            Msg::Denied { reason } => {
                self.info.note = Some(reason);
                self.info.code = None;
                self.conn = None;
                self.lost = None;
                self.set.address.clear();
                if !self.set.key.is_empty() {
                    // Niet zelf gaan sturen: de hoofdcomputer heeft het licht.
                    self.set.key.clear();
                    self.info.closed = true;
                    self.apply_duty();
                }
                self.save();
            }
            Msg::Welcome { key, run, facts, main_leads } => {
                if self.set.role != Role::Backup {
                    return;
                }
                log::info!("Reservecomputer: verbonden met hoofdcomputer {}", facts.name);
                self.main_run = Some(run);
                self.lost = None;
                self.info.code = None;
                self.info.closed = false;
                self.info.peer = facts.name.clone();
                if self.set.key != key || self.set.peer != facts.name {
                    self.set.key = key;
                    self.set.peer = facts.name.clone();
                    self.save();
                }
                if let Some(c) = &mut self.conn {
                    c.facts = facts;
                }
                self.synced = false;
                if main_leads {
                    self.info.took_over = false;
                    self.set_duty(Duty::Following);
                } else {
                    self.set_duty(Duty::Light);
                }
            }
            Msg::Facts(f) => {
                if let Some(c) = &mut self.conn {
                    c.facts = f;
                }
            }
            Msg::Take => {
                if self.duty == Duty::Light {
                    self.give_light();
                }
            }
            Msg::Bye => {
                log::info!("Reservecomputer: {} is afgesloten", self.set.peer);
                self.conn = None;
                self.split = Instant::now();
                self.lost = None;
                self.info.closed = true;
                if self.duty == Duty::Following {
                    if self.set.role == Role::Main && self.synced {
                        self.take_light("de reserve is afgesloten");
                    } else {
                        self.apply_duty();
                    }
                }
            }
            Msg::Sync(s) => self.sync(*s, show),
            Msg::Want { hash, from } => self.send_video(hash, from),
            Msg::Video { hash, from, size, data } => self.video_part(hash, from, size, &data),
        }
    }

    // --- Video's ----------------------------------------------------------------------

    fn send_video(&mut self, hash: String, from: usize) {
        let show = self.state.show_control().lock().show.clone();
        let Some(clip) = show.media.iter().filter_map(|m| m.frames.clip()).find(|c| c.hash == hash)
        else {
            return;
        };
        let Some((bytes, part)) = clip.bytes().and_then(|b| Some((b, video_piece(b, from)?)))
        else {
            return;
        };
        let m = Msg::Video { hash, from, size: bytes.len(), data: BASE64.encode(part) };
        if let Some(c) = &mut self.conn {
            c.send(&m);
        }
    }

    fn video_part(&mut self, hash: String, from: usize, size: usize, data: &str) {
        let Some(f) = self.fetch.as_mut().filter(|f| f.hash == hash && f.got.len() == from) else {
            return;
        };
        let part = BASE64.decode(data).unwrap_or_default();
        if part.is_empty() || size > MAX_MESSAGE || f.got.len() + part.len() > size {
            self.fetch = None;
            return;
        }
        f.got.extend(part);
        if f.got.len() < size {
            self.ask_video();
            return;
        }
        // De aanvraag blijft staan: zo wordt hij niet meteen opnieuw gevraagd.
        f.asked = Instant::now();
        let got = std::mem::take(&mut f.got);
        // Op schijf zetten kan even duren; de regelthread mag niet stilvallen.
        let (sc, tx) = (self.state.show_control().clone(), self.state.sender());
        std::thread::spawn(move || match sterklicht_show::video::add(got) {
            Ok(_) => {
                log::info!("Reservecomputer: video ontvangen");
                for m in show_msgs(&sc, Changed { show: true, ..Changed::default() }) {
                    let _ = tx.send(to_json(&m));
                }
            }
            Err(e) => log::warn!("Reservecomputer: video niet overgenomen: {e}"),
        });
    }

    fn ask_video(&mut self) {
        if let (Some(f), Some(c)) = (&mut self.fetch, &mut self.conn) {
            f.asked = Instant::now();
            c.send(&Msg::Want { hash: f.hash.clone(), from: f.got.len() });
        }
    }

    /// Haalt video's op die in de show staan maar niet op deze computer.
    fn fetch_videos(&mut self, now: Instant) {
        if self.fetch.as_ref().is_some_and(|f| now - f.asked < VIDEO_RETRY) {
            return;
        }
        let missing = {
            let core = self.state.show_control().lock();
            let clips = core.show.media.iter().filter_map(|m| m.frames.clip());
            clips.filter(|c| c.missing()).map(|c| c.hash.clone()).collect::<Vec<_>>()
        };
        // Na een stilte de volgende proberen: misschien heeft de ander deze niet.
        let last = self.fetch.take().and_then(|f| missing.iter().position(|h| *h == f.hash));
        let next = last.map_or(0, |i| (i + 1) % missing.len());
        if let Some(hash) = missing.get(next) {
            self.fetch = Some(Fetch { hash: hash.clone(), got: Vec::new(), asked: now });
            self.ask_video();
        }
    }

    fn sync(&mut self, s: Sync, show: Option<Box<Show>>) {
        if self.duty == Duty::Light {
            // Allebei het licht: opnieuw verbinden, dan wordt er gekozen.
            self.drop_conn();
            return;
        }
        let sc = self.state.show_control();
        if show.is_some() && !std::mem::replace(&mut self.saved_own, true) {
            let own = sc.lock().show.clone();
            if show.as_deref() != Some(&own) {
                sc.backup(&own, "voor-meelopen");
            }
        }
        // Zonder show weten we niet bij welke cues de stand hoort.
        if show.is_none() && !self.synced {
            return;
        }
        let new_show = show.is_some();
        sc.follow(show.map(|s| *s), Some(s.live));
        self.state.set_channels(&s.dmx);
        if let Some(c) = &mut self.conn {
            match c.frame {
                Some((n, t)) if n == s.frame => c.stuck = t.elapsed() > TIMEOUT,
                _ => {
                    c.frame = Some((s.frame, Instant::now()));
                    c.stuck = false;
                }
            }
        }
        if !self.synced {
            self.synced = true;
            self.state.close_welcome();
            self.apply_duty();
        }
        self.show_screens(new_show);
        if s.yours {
            self.take_light("gekregen van de andere computer");
            self.state.show_control().mark_operated();
        }
    }

    /// Werkt de schermen van deze computer bij; de rest (afspelen, uitvoer)
    /// volgt vanzelf.
    fn show_screens(&mut self, new_show: bool) {
        let sc = self.state.show_control();
        let tx = self.state.sender();
        if new_show {
            let all = Changed { show: true, programmer: true, playback: true, masters: true };
            for m in show_msgs(sc, all) {
                let _ = tx.send(to_json(&m));
            }
        }
        let prog = to_json(&ServerMsg::Programmer(sc.programmer()));
        let masters = to_json(&ServerMsg::Masters(sc.masters()));
        for (new, old) in [(prog, &mut self.last_prog), (masters, &mut self.last_masters)] {
            if new != *old {
                let _ = tx.send(new.clone());
                *old = new;
            }
        }
    }

    // --- Vaste werk -----------------------------------------------------------------

    fn send_sync(&mut self, yours: bool) {
        let Some(c) = &mut self.conn else { return };
        let sc = self.state.show_control();
        let now = Instant::now();
        let (rev, show, live) = {
            let core = sc.lock();
            let new = c.sent_rev != Some(core.rev);
            // Nieuwe show, maar net pas een gestuurd: even wachten. De stand
            // apart sturen kan niet, die hoort bij deze show.
            if new && !yours && c.sent_show.is_some_and(|t| now - t < SHOW_EVERY) {
                return;
            }
            (core.rev, new.then(|| core.show.clone()), core.live(now))
        };
        if show.is_some() {
            c.sent_show = Some(now);
        }
        c.sent_rev = Some(rev);
        c.sent_sync = Some(now);
        let m = Msg::Sync(Box::new(Sync {
            show: show.map(|s| s.to_json()),
            live,
            dmx: self.state.channels(),
            frame: sc.frame_count(),
            yours,
        }));
        c.send(&m);
    }

    /// Is de reserve gekoppeld en welkom geheten?
    fn linked(&self) -> bool {
        self.conn.is_some() && !self.set.key.is_empty() && !self.info.peer.is_empty() && {
            // Bij de reserve pas na het welkom: dan zijn de gegevens van de ander er.
            self.conn.as_ref().is_some_and(|c| !c.facts.version.is_empty())
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.update_facts();
        self.accept();
        // Stilte: verbinding opgeven.
        if let Some(c) = &self.conn {
            // Wachten op toestemming mag wel lang stil zijn.
            if self.info.code.is_none() && now.saturating_duration_since(c.heard()) > TIMEOUT {
                self.drop_conn();
            }
        }
        // De uitvoerlus van de ander staat stil terwijl het programma nog leeft.
        let stuck = self.conn.as_ref().is_some_and(|c| c.stuck && c.taking.is_none());
        if stuck && self.may_take() {
            log::warn!("Reservecomputer: de andere computer stuurt geen licht meer");
            self.take();
            self.info.took_over = true;
        }
        if self.conn.as_ref().and_then(|c| c.taking).is_some_and(|t| now - t > TAKE_TIMEOUT) {
            // Geen antwoord: dan toch nemen, en opnieuw verbinden.
            self.drop_conn();
            self.take_light("de andere computer antwoordt niet");
            self.state.show_control().mark_operated();
        }
        if let Some(t) = self.lost {
            if self.may_take() && now.saturating_duration_since(t) > TIMEOUT {
                self.info.took_over = true;
                self.take_light("de andere computer is uitgevallen");
            }
        }
        if self.duty == Duty::Waiting && now - self.since > START_WAIT && !self.linked() {
            self.take_light("de andere computer is er niet");
        }
        if self.set.role == Role::Backup && self.conn.is_none() {
            self.connect();
        }
        if self.linked() {
            let c = self.conn.as_ref().expect("verbonden");
            if self.duty == Duty::Light {
                if c.sent_sync.is_none_or(|t| now - t >= SYNC_EVERY) {
                    self.send_sync(false);
                }
                // Terwijl een grote wijziging wacht, toch laten horen.
                self.beat(now);
            } else {
                self.beat(now);
                if self.synced {
                    self.fetch_videos(now);
                }
            }
        }
    }

    fn beat(&mut self, now: Instant) {
        if let Some(c) = self.conn.as_mut().filter(|c| now - c.sent_beat >= BEAT_EVERY) {
            c.sent_beat = now;
            c.send(&Msg::Beat);
        }
    }

    /// Mag deze computer het licht uit zichzelf overnemen?
    fn may_take(&self) -> bool {
        self.duty == Duty::Following
            && self.synced
            && !self.info.closed
            && (self.set.role == Role::Main || self.set.auto)
    }

    fn update_facts(&mut self) {
        let f = self.state.reserve_facts();
        let f = Facts {
            name: self.info.name.clone(),
            version: env!("CARGO_PKG_VERSION").into(),
            universes: f.0,
            artnet: f.1.artnet,
            sacn: f.1.sacn,
            usb: f.1.usb.len(),
        };
        if f != self.last_facts {
            self.last_facts = f.clone();
            if self.linked() {
                if let Some(c) = &mut self.conn {
                    c.send(&Msg::Facts(f));
                }
            }
        }
    }

    /// Nieuwe stand naar de schermen, als er iets veranderd is.
    fn publish(&mut self) {
        let linked = self.linked();
        let i = &mut self.info;
        i.role = self.set.role;
        i.duty = self.duty;
        i.auto = self.set.auto;
        i.paired = !self.set.key.is_empty();
        i.linked = linked;
        i.synced = linked
            && match self.duty {
                Duty::Light => self.conn.as_ref().is_some_and(|c| c.sent_rev.is_some()),
                _ => self.synced,
            };
        if i.peer.is_empty() {
            i.peer = self.set.peer.clone();
        }
        if self.set.role == Role::Off {
            i.peer.clear();
        }
        if self.set.role != Role::Main {
            i.address = self.set.address.clone();
        }
        i.warnings = match (&self.conn, self.set.role) {
            (Some(c), Role::Main) if linked => differences(&self.last_facts, &c.facts),
            (Some(c), Role::Backup) if linked => differences(&c.facts, &self.last_facts),
            _ => Vec::new(),
        };
        let ctl = self.state.reserve();
        let changed = match ctl.info.lock() {
            Ok(mut old) if *old != *i => {
                *old = i.clone();
                true
            }
            _ => false,
        };
        if changed {
            let msg = to_json(&ServerMsg::Reserve(i.clone()));
            let _ = self.state.sender().send(msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::{ShowCmd, ShowControl};

    #[test]
    fn wie_houdt_het_licht_na_een_losse_kabel() {
        let claim = |operated, main_run| Claim { has_light: true, operated, main_run };
        // Nergens bediend: de hoofdcomputer, tenzij die opnieuw is gestart.
        assert!(main_leads(None, 7, &claim(None, Some(7))));
        assert!(!main_leads(None, 8, &claim(None, Some(7))));
        assert!(!main_leads(None, 8, &claim(None, None)));
        // Eén is er bediend: die.
        assert!(!main_leads(None, 7, &claim(Some(3.0), Some(7))));
        assert!(main_leads(Some(9.0), 8, &claim(None, Some(7))));
        // Allebei: de laatste; bij (bijna) gelijk de hoofdcomputer.
        assert!(!main_leads(Some(9.0), 7, &claim(Some(3.0), Some(7))));
        assert!(main_leads(Some(3.5), 7, &claim(Some(3.0), Some(7))));
    }

    #[test]
    fn verschillen_worden_gemeld() {
        let main = Facts {
            version: "1".into(),
            universes: 4,
            artnet: true,
            sacn: true,
            usb: 1,
            ..Default::default()
        };
        assert!(differences(&main, &main).is_empty());
        let backup = Facts { version: "2".into(), universes: 2, artnet: true, ..Facts::default() };
        let d = differences(&main, &backup);
        assert_eq!(d.len(), 4, "{d:?}");
        assert!(d[1].contains("4 universes") && d[2].contains("sACN") && d[3].contains("USB"));
        // Meer op de reserve is geen probleem.
        assert!(differences(&Facts { version: "2".into(), ..Facts::default() }, &backup).is_empty());
    }

    #[test]
    fn taak_bij_het_starten() {
        let s = |role, key: &str, has_light| ReserveSettings {
            role,
            key: key.into(),
            has_light,
            ..Default::default()
        };
        assert_eq!(ReserveSettings::default().start_duty(), Duty::Light);
        assert_eq!(s(Role::Main, "", false).start_duty(), Duty::Light);
        assert_eq!(s(Role::Main, "k", false).start_duty(), Duty::Waiting);
        assert_eq!(s(Role::Backup, "k", false).start_duty(), Duty::Following);
        assert_eq!(s(Role::Backup, "k", true).start_duty(), Duty::Waiting);
        // Zolang de taak niet duidelijk is, gaat er niets naar buiten.
        assert_eq!(ReserveCtl::new(&s(Role::Main, "k", false)).0.gate().get(), Sending::Nothing);
        assert_eq!(ReserveCtl::new(&ReserveSettings::default()).0.gate().get(), Sending::All);
        assert!(
            s(Role::Backup, "", false).sacn_priority() > s(Role::Main, "", false).sacn_priority()
        );
    }

    #[test]
    fn adres_met_en_zonder_poort() {
        assert_eq!(parse_address(" 10.0.0.4 ", 8088).unwrap().to_string(), "10.0.0.4:8088");
        assert_eq!(parse_address("10.0.0.4:9000", 8088).unwrap().port(), 9000);
        assert!(parse_address("hoofd", 8088).is_err());
    }

    /// Stuurt de stand door zoals over het netwerk.
    fn copy(from: &ShowControl, to: &ShowControl) {
        let core = from.lock();
        let m = Msg::Sync(Box::new(Sync {
            show: Some(core.show.to_json()),
            live: core.live(Instant::now()),
            dmx: vec![],
            frame: 0,
            yours: false,
        }));
        drop(core);
        let Msg::Sync(s) = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap()
        else {
            panic!()
        };
        to.follow(Some(Show::from_json(&s.show.unwrap()).unwrap()), Some(s.live));
    }

    #[test]
    fn reserve_geeft_hetzelfde_licht() {
        let library = crate::library::LibraryCtl::load(None);
        let show = crate::testshow::build(&|k| library.fixture(k)).unwrap();
        let a = ShowControl::new(show, None, 2);
        let b = ShowControl::new(Show::default(), None, 2);
        b.set_passive(true);
        let run = |json: &str| a.apply(serde_json::from_str::<ShowCmd>(json).unwrap()).unwrap();
        run(r#"{"op":"go"}"#);
        run(r#"{"op":"go"}"#);
        run(r#"{"op":"sub_level","id":1,"level":40000}"#);
        run(r#"{"op":"command","text":"1 @ 50"}"#);
        run(r#"{"op":"effect_start","preset":"pulse"}"#);
        // En een op de maat, met een ander tempo dan waar de klok mee begint.
        run(r#"{"op":"effect_start","preset":"pulse"}"#);
        let mut e = a.programmer().effects[1].clone();
        e.beats = Some(4.0);
        a.apply(ShowCmd::EffectEdit { effect: e }).unwrap();
        let t = Instant::now();
        (0..4).for_each(|i| a.lock().beat.tap(t + Duration::from_millis(50 * i)));
        a.lock().beat.follow(90.0, t + Duration::from_millis(150), t + Duration::from_millis(200));
        run(r#"{"op":"grandmaster","level":60000}"#);
        run(r#"{"op":"smoke_timer","on":true}"#);
        run(r#"{"op":"macro_store","id":50,"name":"m","steps":[
            {"wait":0,"do":"grandmaster","level":10,"fade":5},
            {"wait":60,"do":"go"}]}"#);
        run(r#"{"op":"macro_run","id":50}"#);
        std::thread::sleep(Duration::from_millis(300));
        a.macro_tick(Instant::now());
        a.lock().levels(Instant::now());
        copy(&a, &b);
        // Midden in een fade, met effect, submaster en programmer. De tijden zijn
        // hooguit een fractie verschoven door het versturen.
        for later in [0, 400, 2000, 9000] {
            let t = Instant::now() + Duration::from_millis(later);
            let (x, y) = (a.lock().levels(t), b.lock().levels(t));
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>());
            for (n, attrs) in &x {
                for (k, v) in attrs {
                    let d = v.abs_diff(y[n][k]);
                    assert!(d < 1000, "lamp {n} {k:?} na {later} ms: {v} en {}", y[n][k]);
                }
            }
        }
        assert_eq!(a.lock().beat.bpm(), b.lock().beat.bpm());
        assert_eq!(a.masters(), b.masters());
        assert_eq!(a.macros().len(), 1);
        assert_eq!(b.macros().len(), 1);
        // Meelopen: niets te bedienen, en de macro loopt alleen op de ander door.
        assert!(b.apply(ShowCmd::Go).unwrap_err().contains("loopt mee"));
        let gm = b.lock().grandmaster;
        let later = Instant::now() + Duration::from_secs(3);
        assert_eq!(b.macro_tick(later).0, Changed::default());
        assert_eq!(b.lock().grandmaster, gm);
        // Overgenomen: de macro gaat verder.
        b.set_passive(false);
        assert!(b.macro_tick(later).0.masters);
        assert!(b.lock().grandmaster < gm);
    }

    #[test]
    fn video_gaat_in_stukken() {
        let bytes: Vec<u8> = (0..VIDEO_PIECE * 2 + 5).map(|i| i as u8).collect();
        let mut got = Vec::new();
        while let Some(p) = video_piece(&bytes, got.len()) {
            got.extend_from_slice(p);
        }
        assert_eq!(got, bytes);
        assert!(video_piece(&bytes, bytes.len() + 1).is_none());
        // Een stuk past ruim in een bericht en gaat heen en terug.
        let m = Msg::Want { hash: "ab".into(), from: 3 };
        let text = serde_json::to_string(&m).unwrap();
        assert!(matches!(serde_json::from_str(&text), Ok(Msg::Want { from: 3, .. })));
    }
}
