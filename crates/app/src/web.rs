//! Bedienpagina en WebSocket.
//!
//! Elke browser (scherm, later tablet) praat via dezelfde WebSocket met de
//! kern. Een wijziging van het ene scherm gaat direct naar alle andere.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sterklicht_lang::tr;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::header;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sterklicht_core::{replace_outputs, OutputStatus, PendingOutputs, SharedState};
use sterklicht_show::MAX_UNIVERSES;
use tokio::sync::broadcast;

use crate::actions::Action;
use crate::library::{self, LibraryCtl, LibraryInfo};
use crate::midi::{MidiCtx, MidiInfo};
use crate::network::{self, Interface};
use crate::pairing::{self, Pairing};
use crate::settings::{self, Language, NetworkSettings, Settings};
use crate::show::{BackupInfo, Masters, ProgrammerData, ShowCmd, ShowControl, ShowData};
use crate::surface::{self as panel, PanelMode, SharedInfo, SurfaceInfo};

/// Antwoord op /sterklicht: zo herkent een tweede start dat Sterklicht al draait.
pub const ALIVE: &str = "Sterklicht draait";

const INDEX_HTML: &str = include_str!("../static/index.html");
const PAIR_HTML: &str = include_str!("../static/koppelen.html");
const TABLET_HTML: &str = include_str!("../static/tablet.html");
pub(crate) const PHONE_HTML: &str = include_str!("../static/telefoon.html");
const WORDMARK: &[u8] = include_bytes!("../static/wordmark-dark.png");
/// Permanent Marker, voor getypte tekst op de tape van het paneel (Apache 2.0).
const MARKER_FONT: &[u8] = include_bytes!("../static/fonts/permanent-marker.woff2");
const ICON: &[u8] = include_bytes!("../static/icon-dark.png");

/// Overige bestanden van de bedienpagina: pad, type en inhoud.
const FILES: &[(&str, &str, &str)] = &[
    ("/js/en.js", "text/javascript; charset=utf-8", include_str!("../static/js/en.js")),
    ("/js/lang.js", "text/javascript; charset=utf-8", include_str!("../static/js/lang.js")),
    ("/js/phone.js", "text/javascript; charset=utf-8", include_str!("../static/js/phone.js")),
    ("/app.css", "text/css; charset=utf-8", include_str!("../static/app.css")),
    (
        "/js/livelight.js",
        "text/javascript; charset=utf-8",
        include_str!("../static/js/livelight.js"),
    ),
    ("/js/core.js", "text/javascript; charset=utf-8", include_str!("../static/js/core.js")),
    ("/js/channels.js", "text/javascript; charset=utf-8", include_str!("../static/js/channels.js")),
    ("/js/playback.js", "text/javascript; charset=utf-8", include_str!("../static/js/playback.js")),
    ("/js/tracking.js", "text/javascript; charset=utf-8", include_str!("../static/js/tracking.js")),
    (
        "/js/programmer.js",
        "text/javascript; charset=utf-8",
        include_str!("../static/js/programmer.js"),
    ),
    ("/js/effects.js", "text/javascript; charset=utf-8", include_str!("../static/js/effects.js")),
    ("/js/smoke.js", "text/javascript; charset=utf-8", include_str!("../static/js/smoke.js")),
    ("/js/patch.js", "text/javascript; charset=utf-8", include_str!("../static/js/patch.js")),
    ("/js/macros.js", "text/javascript; charset=utf-8", include_str!("../static/js/macros.js")),
    ("/js/presets.js", "text/javascript; charset=utf-8", include_str!("../static/js/presets.js")),
    ("/js/faders.js", "text/javascript; charset=utf-8", include_str!("../static/js/faders.js")),
    ("/js/admin.js", "text/javascript; charset=utf-8", include_str!("../static/js/admin.js")),
    ("/js/music.js", "text/javascript; charset=utf-8", include_str!("../static/js/music.js")),
    ("/js/timecode.js", "text/javascript; charset=utf-8", include_str!("../static/js/timecode.js")),
    ("/js/reserve.js", "text/javascript; charset=utf-8", include_str!("../static/js/reserve.js")),
    ("/js/rdm.js", "text/javascript; charset=utf-8", include_str!("../static/js/rdm.js")),
    ("/js/deck.js", "text/javascript; charset=utf-8", include_str!("../static/js/deck.js")),
    ("/js/midicon.js", "text/javascript; charset=utf-8", include_str!("../static/js/midicon.js")),
    ("/js/output.js", "text/javascript; charset=utf-8", include_str!("../static/js/output.js")),
    ("/js/views.js", "text/javascript; charset=utf-8", include_str!("../static/js/views.js")),
    ("/js/welcome.js", "text/javascript; charset=utf-8", include_str!("../static/js/welcome.js")),
    ("/js/fixture.js", "text/javascript; charset=utf-8", include_str!("../static/js/fixture.js")),
    ("/js/stage.js", "text/javascript; charset=utf-8", include_str!("../static/js/stage.js")),
    ("/js/view3d.js", "text/javascript; charset=utf-8", include_str!("../static/js/view3d.js")),
    ("/js/print.js", "text/javascript; charset=utf-8", include_str!("../static/js/print.js")),
    ("/js/library.js", "text/javascript; charset=utf-8", include_str!("../static/js/library.js")),
    ("/js/tablet.js", "text/javascript; charset=utf-8", include_str!("../static/js/tablet.js")),
    ("/js/remote.js", "text/javascript; charset=utf-8", include_str!("../static/js/remote.js")),
    ("/js/panel.js", "text/javascript; charset=utf-8", include_str!("../static/js/panel.js")),
    ("/panel.css", "text/css; charset=utf-8", include_str!("../static/panel.css")),
    ("/js/scenes.js", "text/javascript; charset=utf-8", include_str!("../static/js/scenes.js")),
    ("/scenes.css", "text/css; charset=utf-8", include_str!("../static/scenes.css")),
    (
        "/js/scenesetup.js",
        "text/javascript; charset=utf-8",
        include_str!("../static/js/scenesetup.js"),
    ),
    ("/tablet.css", "text/css; charset=utf-8", include_str!("../static/tablet.css")),
];

/// Alles wat nodig is om de netwerkuitgang te wisselen.
#[derive(Clone)]
pub struct NetworkControl {
    pub outputs: PendingOutputs,
    pub settings: Arc<Mutex<Settings>>,
    pub settings_path: Option<PathBuf>,
    pub warnings: Arc<Mutex<Vec<String>>>,
    /// Eén netwerkwijziging tegelijk, zie [`change_network`].
    pub changing: Arc<Mutex<()>>,
}

/// Gedeelde gegevens voor alle verbindingen.
#[derive(Clone)]
pub struct AppState {
    dmx: SharedState,
    status: Arc<Mutex<Vec<OutputStatus>>>,
    net: NetworkControl,
    surface: SharedInfo,
    deck: crate::deck::SharedDeck,
    /// De Elation MIDIcon: indeling en pagina's.
    midicon: crate::midicon::SharedMc,
    /// De MIDI-poort waarop de MIDIcon-thread zoekt.
    midicon_port: Option<sterklicht_control::SharedPort>,
    /// Poorten die de thread voor "andere MIDI-apparaten" overslaat.
    midi_skip: sterklicht_control::SharedSkip,
    /// Het verbonden BCF2000-apparaat zelf (om het in te stellen).
    bcf_device: Option<sterklicht_control::SharedSurface>,
    /// De MIDI-indeling die de BCF2000-thread gebruikt.
    bcf_map: Option<sterklicht_control::SharedMap>,
    show: ShowControl,
    midi: MidiCtx,
    time: crate::timecode::TimeCtl,
    music: crate::music::MusicCtl,
    library: LibraryCtl,
    update: crate::update::UpdateCtl,
    /// Sterklicht OS: er wordt een IP-adres ingesteld.
    osnet_busy: Arc<std::sync::atomic::AtomicBool>,
    wifi_busy: Arc<std::sync::atomic::AtomicBool>,
    rdm: crate::rdm::RdmCtl,
    reserve: crate::reserve::ReserveCtl,
    pairing: Pairing,
    /// Ingetrokken tablets: hun open verbindingen gaan dicht.
    revoked: broadcast::Sender<String>,
    port: u16,
    remote: bool,
    /// Welkomstscherm nog tonen (tot iemand een keuze maakt).
    welcome: Arc<std::sync::atomic::AtomicBool>,
    quit: Arc<tokio::sync::Notify>,
    /// Dit is de telefoon-app (zie [`crate::phone`]).
    phone: bool,
    /// Schoolstand: zijn de instellingen open (zie [`crate::school`])?
    school: crate::school::SchoolLock,
    tx: broadcast::Sender<String>,
}

impl AppState {
    pub fn new(
        dmx: SharedState,
        status: Arc<Mutex<Vec<OutputStatus>>>,
        net: NetworkControl,
        surface: SharedInfo,
        show: ShowControl,
    ) -> Self {
        let (tx, _) = broadcast::channel(1024);
        let midi = MidiCtx::new(show.clone(), net.settings.clone(), net.settings_path.clone());
        let time = crate::timecode::TimeCtl::new(
            show.clone(),
            net.settings.lock().map(|s| s.time.clone()).unwrap_or_default(),
        );
        time.set_osc_devices(
            net.settings.lock().map(|s| s.osc_devices.clone()).unwrap_or_default(),
        );
        let music = crate::music::MusicCtl::new(
            show.clone(),
            net.settings.lock().map(|s| s.music.clone()).unwrap_or_default(),
        );
        let library =
            LibraryCtl::load(net.settings_path.as_ref().and_then(|p| p.parent()).map(Into::into));
        Self {
            dmx,
            status,
            net,
            surface,
            deck: Arc::new(Mutex::new(crate::deck::DeckInfo::new(&Default::default()))),
            midicon: Arc::new(Mutex::new(crate::midicon::McState::new(&Default::default()))),
            midicon_port: None,
            midi_skip: Default::default(),
            bcf_device: None,
            bcf_map: None,
            show,
            midi,
            time,
            music,
            library,
            update: Default::default(),
            osnet_busy: Default::default(),
            wifi_busy: Default::default(),
            rdm: Default::default(),
            reserve: crate::reserve::ReserveCtl::new(&Default::default()).0,
            pairing: Pairing::default(),
            revoked: broadcast::channel(16).0,
            port: 8080,
            remote: false,
            welcome: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            quit: Arc::new(tokio::sync::Notify::new()),
            phone: false,
            school: Default::default(),
            tx,
        }
    }

    /// Poort en of de bedienpagina ook vanaf het netwerk bereikbaar is.
    pub fn with_server(mut self, port: u16, remote: bool) -> Self {
        self.port = port;
        self.remote = remote;
        self
    }

    /// De Stream Deck (indeling uit de bewaarde instellingen).
    pub fn with_bcf2000(
        mut self,
        device: sterklicht_control::SharedSurface,
        map: sterklicht_control::SharedMap,
    ) -> Self {
        self.bcf_device = Some(device);
        self.bcf_map = Some(map);
        self
    }

    pub fn with_deck(mut self, deck: crate::deck::SharedDeck) -> Self {
        self.deck = deck;
        self
    }

    /// De Elation MIDIcon (indeling uit de bewaarde instellingen).
    pub fn with_midicon(
        mut self,
        mc: crate::midicon::SharedMc,
        port: sterklicht_control::SharedPort,
    ) -> Self {
        self.midicon = mc;
        self.midicon_port = Some(port);
        self
    }

    pub fn with_reserve(mut self, ctl: crate::reserve::ReserveCtl) -> Self {
        self.reserve = ctl;
        self
    }

    pub fn reserve(&self) -> &crate::reserve::ReserveCtl {
        &self.reserve
    }

    pub fn reserve_settings(&self) -> crate::reserve::ReserveSettings {
        self.net.settings.lock().map(|s| s.reserve.clone()).unwrap_or_default()
    }

    /// Aantal universes en de netwerkinstellingen, voor de andere computer.
    pub fn reserve_facts(&self) -> (u16, NetworkSettings) {
        (
            self.show.universes(),
            self.net.settings.lock().map(|s| s.network.clone()).unwrap_or_default(),
        )
    }

    pub fn show_control(&self) -> &ShowControl {
        &self.show
    }

    /// Bouwt de uitgangen opnieuw met dezelfde instellingen.
    pub fn rebuild_outputs(&self) {
        match change_network(self, |now| now) {
            Ok(m) => {
                let _ = self.tx.send(to_json(&m));
            }
            Err(e) => log::warn!("Uitgangen niet vernieuwd: {e}"),
        }
    }

    /// De losse kanalen die niet op 0 staan.
    pub fn channels(&self) -> Vec<(u16, u16, u8)> {
        let Ok(d) = self.dmx.read() else { return Vec::new() };
        d.iter()
            .flat_map(|(n, u)| {
                let on = u.as_slice().iter().enumerate().filter(|(_, v)| **v > 0);
                on.map(move |(c, v)| (n, c as u16 + 1, *v))
            })
            .collect()
    }

    /// Zet de losse kanalen zoals op de andere computer.
    pub fn set_channels(&self, list: &[(u16, u16, u8)]) {
        if self.channels() == list {
            return;
        }
        if let Ok(mut d) = self.dmx.write() {
            d.clear();
            for (u, c, v) in list {
                // Een universe die hier niet bestaat: daar is al voor gewaarschuwd.
                let _ = d.set(*u, *c, *v);
            }
        }
        let _ = self.tx.send(to_json(&hello(self)));
    }

    /// Het welkomstscherm is niet meer nodig: de show loopt al.
    pub fn close_welcome(&self) {
        if self.welcome.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let _ = self.tx.send(to_json(&welcome_msg(self)));
        }
    }

    /// De lijst met poorten die niet als "ander MIDI-apparaat" meedoen.
    pub fn midi_skip(&self) -> sterklicht_control::SharedSkip {
        self.midi_skip.clone()
    }

    /// Bij het starten: eerst vragen of je verder wilt, een nieuwe show wilt of er een opent.
    pub fn with_welcome(self) -> Self {
        self.welcome.store(true, std::sync::atomic::Ordering::SeqCst);
        self
    }

    /// Dit is de telefoon-app.
    pub fn with_phone(mut self) -> Self {
        self.phone = true;
        self
    }

    pub fn is_phone(&self) -> bool {
        self.phone
    }

    pub fn school_lock(&self) -> &crate::school::SchoolLock {
        &self.school
    }

    pub fn settings_path(&self) -> Option<std::path::PathBuf> {
        self.net.settings_path.clone()
    }

    pub(crate) fn settings(&self) -> Settings {
        self.net.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Wordt gesignaleerd als iemand op "Sterklicht afsluiten" drukt.
    pub fn quit_handle(&self) -> Arc<tokio::sync::Notify> {
        self.quit.clone()
    }

    pub fn midi(&self) -> MidiCtx {
        self.midi.clone()
    }

    /// Tijdcode en triggers van buitenaf.
    pub fn time(&self) -> crate::timecode::TimeCtl {
        self.time.clone()
    }

    /// Meeluisteren met de muziek.
    pub fn music(&self) -> crate::music::MusicCtl {
        self.music.clone()
    }

    /// Hiermee kunnen andere delen (zoals het paneel) iets naar alle schermen sturen.
    pub fn sender(&self) -> broadcast::Sender<String> {
        self.tx.clone()
    }
}

/// Berichten van een scherm naar de kern.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ClientMsg {
    Set {
        universe: u16,
        channel: u16,
        value: u8,
    },
    Clear,
    /// Vraag de lijst met netwerkkaarten opnieuw op.
    GetNetwork,
    /// Nieuwe netwerkinstellingen: direct toepassen en bewaren.
    Network {
        settings: NetworkSettings,
    },
    /// Verplaats de bank van het bedieningspaneel.
    Bank {
        universe: u16,
        first_channel: u16,
    },
    /// Alles van de show: patch, programmer, cues en afspelen.
    Show {
        cmd: Box<ShowCmd>,
    },
    /// Vraag de lijst met automatische back-ups op.
    GetBackups,
    /// Stand van het bedieningspaneel: kanalen of masters.
    Panel {
        mode: PanelMode,
        #[serde(default)]
        sub_page: Option<u32>,
    },
    /// Eigenschappen op de draaiknoppen van het paneel (de encoderbalk).
    #[serde(rename = "panel_encoders")]
    PanelEncoders {
        attrs: Vec<sterklicht_show::fixture::Attribute>,
    },
    /// Eigen functie op een element van de BCF2000. `reset` = terug naar de
    /// standaard; anders `action` (`null` = doet niets).
    #[serde(rename = "panel_assign")]
    PanelAssign {
        mode: PanelMode,
        element: panel::Element,
        #[serde(default)]
        action: Option<Action>,
        #[serde(default)]
        reset: bool,
    },
    /// Alle eigen functies van de BCF2000 terug naar de standaard.
    #[serde(rename = "panel_reset")]
    PanelReset,
    /// De Sterklicht-indeling op de BCF2000 zelf zetten (preset 1 overschrijven).
    #[serde(rename = "panel_program")]
    PanelProgram,
    /// Kanaal en CC-nummers die de BCF2000 stuurt.
    #[serde(rename = "panel_midi")]
    PanelMidi {
        midi: crate::surface::PanelMidi,
    },
    /// Eigen functie op een element van de MIDIcon. `reset` = terug naar de
    /// standaard; anders `action` (`null` = doet niets).
    #[serde(rename = "midicon_assign")]
    MidiconAssign {
        element: sterklicht_control::McElement,
        #[serde(default)]
        action: Option<Action>,
        #[serde(default)]
        reset: bool,
    },
    /// Alle eigen functies van de MIDIcon terug naar de standaard.
    #[serde(rename = "midicon_reset")]
    MidiconReset,
    /// Welke MIDI-poort de MIDIcon is (deel van de naam; leeg = automatisch).
    #[serde(rename = "midicon_port")]
    MidiconPort {
        port: String,
    },
    /// Eén knop van de Stream Deck instellen (`key: null` = leeg).
    #[serde(rename = "deck_key")]
    DeckKey {
        page: usize,
        index: u8,
        #[serde(default)]
        key: Option<crate::deck::DeckKey>,
    },
    /// Pagina op de Stream Deck zetten.
    #[serde(rename = "deck_page")]
    DeckPage {
        page: usize,
    },
    #[serde(rename = "deck_add_page")]
    DeckAddPage,
    #[serde(rename = "deck_remove_page")]
    DeckRemovePage {
        page: usize,
    },
    /// Helderheid van de Stream Deck (0–100).
    #[serde(rename = "deck_brightness")]
    DeckBrightness {
        value: u8,
    },
    /// Stream Deck terug naar de standaardindeling.
    #[serde(rename = "deck_reset")]
    DeckReset,
    /// MIDI-functie leren (of stoppen met `null`).
    #[serde(rename = "midi_learn")]
    MidiLearn {
        action: Option<Action>,
    },
    #[serde(rename = "midi_delete")]
    MidiDelete {
        index: usize,
    },
    /// Tijdcodebron en triggers van buitenaf instellen.
    #[serde(rename = "time_settings")]
    TimeSettings {
        settings: crate::timecode::TimeSettings,
    },
    /// Cues wel of niet laten starten door tijdcode en klok.
    #[serde(rename = "time_follow")]
    TimeFollow {
        on: bool,
    },
    /// Tijden opnemen: elke GO krijgt de tijdcode van dat moment.
    #[serde(rename = "time_record")]
    TimeRecord {
        on: bool,
    },
    /// Geluidsingangen voor LTC opnieuw opzoeken.
    #[serde(rename = "time_inputs")]
    TimeInputs,
    /// Meeluisteren met de muziek instellen.
    #[serde(rename = "music_settings")]
    MusicSettings {
        settings: crate::music::MusicSettings,
    },
    /// Meeluisteren aan of uit.
    #[serde(rename = "music_listen")]
    MusicListen {
        on: bool,
    },
    /// Geluidsingangen voor de muziek opnieuw opzoeken.
    #[serde(rename = "music_inputs")]
    MusicInputs,
    /// Gegevens voor het Beheer-scherm.
    #[serde(rename = "get_admin")]
    GetAdmin,
    /// Profiel uit de armatuurbibliotheek aan de show toevoegen.
    #[serde(rename = "library_add")]
    LibraryAdd {
        key: String,
    },
    /// De ingebouwde testshow laden (de huidige show gaat eerst in een back-up).
    #[serde(rename = "test_show")]
    TestShow,
    /// De ingebouwde demoshow laden (net als de testshow, met back-up).
    #[serde(rename = "demo_show")]
    DemoShow,
    /// Preview: de stand van een cue opvragen, zonder hem af te spelen.
    Preview {
        cue: String,
    },
    /// Reservecomputer: rol, koppelen en het licht overnemen.
    Reserve {
        order: crate::reserve::Order,
    },
    /// Art-Net-nodes in het netwerk zoeken (ArtPoll).
    #[serde(rename = "artnet_discover")]
    ArtnetDiscover,
    /// Een node instellen (ArtAddress): naam en universes.
    #[serde(rename = "artnet_program")]
    ArtnetProgram {
        ip: std::net::Ipv4Addr,
        #[serde(default)]
        bind_index: u8,
        change: sterklicht_output::nodes::NodeChange,
    },
    /// RDM: lampen zoeken op alle uitgangen die het kunnen.
    #[serde(rename = "rdm_discover")]
    RdmDiscover,
    /// RDM: huidige lijst opvragen.
    #[serde(rename = "get_rdm")]
    GetRdm,
    /// RDM: een lamp laten knipperen (identify) of daarmee stoppen.
    #[serde(rename = "rdm_identify")]
    RdmIdentify {
        uid: sterklicht_output::rdm::Uid,
        on: bool,
    },
    /// RDM: identify op alle lampen uit.
    #[serde(rename = "rdm_identify_off")]
    RdmIdentifyOff,
    /// RDM: adres, modus en/of naam van een lamp instellen.
    #[serde(rename = "rdm_set")]
    RdmSet {
        uid: sterklicht_output::rdm::Uid,
        change: crate::rdm::RdmChange,
    },
    /// RDM: een lamp opnieuw uitlezen.
    #[serde(rename = "rdm_refresh")]
    RdmRefresh {
        uid: sterklicht_output::rdm::Uid,
    },
    /// De webinterface van een node openen in de browser van deze computer.
    #[serde(rename = "artnet_web")]
    ArtnetWeb {
        ip: std::net::Ipv4Addr,
    },
    /// Armatuurbibliotheek bijwerken via internet.
    #[serde(rename = "library_update")]
    LibraryUpdate,
    /// Taal van alle schermen, tablets en meldingen.
    #[serde(rename = "language")]
    Language {
        lang: Language,
    },
    /// Zoeken naar een nieuwe versie van Sterklicht.
    #[serde(rename = "update_check")]
    UpdateCheck,
    /// Nieuwe versie downloaden en installeren.
    #[serde(rename = "update_install")]
    UpdateInstall,
    /// Sterklicht OS: bijwerken met een updatebestand op een USB-stick.
    #[serde(rename = "update_usb")]
    UpdateUsb,
    /// Sterklicht OS: opnieuw opstarten met de vorige versie.
    #[serde(rename = "update_back")]
    UpdateBack,
    /// Sterklicht OS: de netwerkpoorten opnieuw uitlezen.
    #[serde(rename = "osnet_get")]
    OsnetGet,
    /// Sterklicht OS: vast IP-adres voor een netwerkpoort (`null`: automatisch).
    #[serde(rename = "osnet_set")]
    OsnetSet {
        mac: String,
        fixed: Option<crate::osnet::Fixed>,
    },
    /// Sterklicht OS: wifi-netwerken in de buurt zoeken.
    #[serde(rename = "wifi_scan")]
    WifiScan,
    /// Sterklicht OS: verbinden met een wifi-netwerk. `id`: de naam in hex.
    /// Zonder wachtwoord geldt het bewaarde.
    #[serde(rename = "wifi_join")]
    WifiJoin {
        id: String,
        #[serde(default)]
        password: Option<String>,
        /// Zelf ingetypte naam: het netwerk kan verborgen zijn.
        #[serde(default)]
        hidden: bool,
    },
    /// Sterklicht OS: een bewaard wifi-netwerk vergeten.
    #[serde(rename = "wifi_forget")]
    WifiForget {
        id: String,
    },
    /// Na het vervangen van het AppImage: opnieuw starten.
    #[serde(rename = "update_restart")]
    UpdateRestart,
    /// Sterklicht OS: de computer uitzetten (`reboot`: opnieuw opstarten).
    #[serde(rename = "power")]
    Power {
        #[serde(default)]
        reboot: bool,
    },
    /// Tablet koppelen: toestaan, weigeren of later intrekken (alleen op de lichttafel zelf).
    #[serde(rename = "pair_approve")]
    PairApprove {
        id: String,
    },
    #[serde(rename = "pair_deny")]
    PairDeny {
        id: String,
    },
    /// Een OSC-app toestaan of weigeren.
    #[serde(rename = "osc_pair")]
    OscPair {
        id: String,
        ok: bool,
    },
    #[serde(rename = "osc_revoke")]
    OscRevoke {
        ip: std::net::IpAddr,
    },
    #[serde(rename = "pair_revoke")]
    PairRevoke {
        id: String,
    },
    /// Rechten van een gekoppelde tablet: alles, alleen afspelen of meekijken.
    #[serde(rename = "pair_access")]
    PairAccess {
        id: String,
        access: pairing::Access,
    },
    /// Tablet: bedienpagina ook via het netwerk (na opnieuw starten).
    Remote {
        on: bool,
    },
    /// Sterklicht afsluiten (knop in Beheer).
    Quit,
    /// Telefoon-app: licht sturen of niet.
    #[serde(rename = "phone_light")]
    PhoneLight {
        on: bool,
    },
    /// Telefoon-app: de schoolstand.
    School {
        cmd: crate::school::SchoolCmd,
    },
    /// Volledig armatuurtype opvragen (voor de fixture builder).
    #[serde(rename = "get_type")]
    GetType {
        key: String,
    },
    /// Keuze op het welkomstscherm: "continue" of "new" (openen gaat via open_show).
    Welcome {
        choice: String,
    },
}

/// Berichten van de kern naar de schermen.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerMsg {
    /// De taal is gewisseld: elk scherm laadt zichzelf opnieuw.
    Language {
        lang: Language,
    },
    Hello {
        /// Zo merkt een scherm na een onderbreking dat de taal is gewisseld.
        lang: Language,
        universes: u16,
        values: Vec<Vec<u8>>,
    },
    Set {
        universe: u16,
        channel: u16,
        value: u8,
    },
    Clear,
    Status {
        outputs: Vec<StatusItem>,
    },
    Network {
        interfaces: Vec<Interface>,
        /// Aangesloten USB-DMX-adapters.
        usb_ports: Vec<sterklicht_output::usb::UsbPort>,
        settings: NetworkSettings,
        warnings: Vec<String>,
    },
    /// Stand van een cue voor Preview (alleen naar het scherm dat erom vroeg).
    Preview {
        cue: String,
        levels: sterklicht_show::Levels,
        #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        pixels: crate::show::PixelColors,
    },
    /// Gevonden Art-Net-nodes.
    #[serde(rename = "artnet_nodes")]
    ArtnetNodes {
        searching: bool,
        nodes: Vec<sterklicht_output::nodes::Node>,
        error: Option<String>,
        message: Option<String>,
    },
    /// RDM-lampen: gevonden, uitgelezen, bezig.
    Rdm(crate::rdm::RdmInfo),
    /// Reservecomputer: rol, verbinding en wie het licht heeft.
    Reserve(crate::reserve::ReserveInfo),
    /// Stand van het bedieningspaneel (BCF2000).
    Surface(SurfaceInfo),
    /// Stream Deck: model, pagina's en indeling.
    Deck(crate::deck::DeckInfo),
    /// Elation MIDIcon: pagina's en wat elk element doet.
    Midicon(crate::midicon::MidiconInfo),
    /// Patch, groepen, presets en cuelijst.
    ShowData(ShowData),
    Programmer(ProgrammerData),
    Playback(sterklicht_show::PlaybackStatus),
    /// Uitvoer per armatuur en attribuut (voor de tegels op het scherm).
    Output {
        levels: sterklicht_show::Levels,
        /// Kleuren van losse pixels, alleen van lampen waar die gezet zijn.
        #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        pixels: crate::show::PixelColors,
    },
    /// Wat er echt naar buiten gaat: DMX-waarden per universe, na alles.
    Dmxout {
        values: Vec<Vec<u8>>,
    },
    /// Grandmaster, blackout en submasterfaders.
    Masters(Masters),
    /// Rook en haze: wat er nu uitgaat, stoot, timer, noodstop.
    Smoke(crate::smoke::SmokeStatus),
    /// Macro's die nu lopen.
    Macros {
        running: Vec<crate::macros::RunInfo>,
    },
    Backups {
        list: Vec<BackupInfo>,
    },
    /// Andere MIDI-apparaten en hun functies.
    Midi(MidiInfo),
    /// Tijdcode, en triggers van buitenaf.
    Time(crate::timecode::TimeInfo),
    /// De maat van de muziek.
    Music(crate::music::MusicInfo),
    /// Beheer: tablet, mappen.
    Admin(AdminInfo),
    /// Alleen in de telefoon-app.
    Phone(crate::phone::PhoneInfo),
    /// Sterklicht stopt.
    Bye,
    /// Tablets: wachtende verzoeken en gekoppelde apparaten.
    Pairing {
        requests: Vec<pairing::Request>,
        devices: Vec<pairing::DeviceInfo>,
    },
    /// Alleen naar dit scherm: ben je de lichttafel zelf of een tablet?
    You {
        tablet: Option<String>,
        /// Rechten van deze tablet (alleen bij een tablet).
        #[serde(skip_serializing_if = "Option::is_none")]
        access: Option<pairing::Access>,
    },
    /// Stand van de armatuurbibliotheek (na bijwerken: zoeklijst opnieuw ophalen).
    Library(LibraryInfo),
    /// Updates van Sterklicht zelf.
    Update(crate::update::UpdateInfo),
    /// Sterklicht OS: netwerkpoorten van de lichttafel zelf. `done`: antwoord
    /// op een wijziging.
    Osnet {
        ports: Vec<crate::osnet::Port>,
        busy: bool,
        done: bool,
        error: Option<String>,
    },
    /// Sterklicht OS: wifi. `busy`: `scan`, `join` of `forget`; `done`: wat
    /// er net klaar is.
    Wifi {
        info: crate::wifi::Info,
        busy: Option<&'static str>,
        done: Option<&'static str>,
        error: Option<String>,
    },
    /// Volledig armatuurtype (antwoord op get_type).
    Fixturetype {
        fixture_type: sterklicht_show::FixtureType,
    },
    /// Welkomstscherm: tonen (`pending`) of bij iedereen sluiten.
    Welcome(WelcomeInfo),
    Error {
        message: String,
    },
}

#[derive(Debug, Serialize)]
pub struct WelcomeInfo {
    pub pending: bool,
    pub show_name: String,
    pub fixtures: usize,
    pub cues: usize,
    /// Cue waar de show verder gaat.
    pub cue: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AdminInfo {
    /// Nu bereikbaar vanaf het netwerk?
    pub remote_active: bool,
    /// Zo ingesteld voor de volgende start.
    pub remote_saved: bool,
    /// Adressen om op een tablet in te typen.
    pub addresses: Vec<String>,
    pub show_file: Option<String>,
    pub backup_dir: Option<String>,
    pub settings_file: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StatusItem {
    name: String,
    ok: bool,
    error: Option<String>,
    /// Stuurt niet: de andere computer heeft het licht.
    standby: bool,
}

pub fn router(state: AppState) -> Router {
    spawn_status_ticker(state.clone());
    spawn_show_ticker(state.clone());
    crate::macros::spawn(state.show.clone(), state.tx.clone());
    let phone = if state.is_phone() { crate::phone::routes() } else { Router::new() };
    Router::new()
        .merge(phone)
        .route("/koppelen", get(|| async { Html(PAIR_HTML) }).post(pair_request))
        .route("/koppelen/status", get(pair_status))
        .route("/", get(|| async { Html(INDEX_HTML) }))
        .route("/tablet", get(|| async { Html(TABLET_HTML) }))
        .route("/logo.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], WORDMARK) }))
        .route("/icon.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], ICON) }))
        .route(
            "/fonts/permanent-marker.woff2",
            get(|| async { ([(header::CONTENT_TYPE, "font/woff2")], MARKER_FONT) }),
        )
        .route("/ws", get(ws_handler))
        .route("/show.json", get(download_show))
        .route("/bibliotheek.json", get(library_index))
        .route(
            "/bibliotheek",
            axum::routing::post(library_upload).layer(DefaultBodyLimit::max(200 * 1024 * 1024)),
        )
        .route(
            "/umx2-firmware",
            axum::routing::post(umx2_firmware)
                .layer(DefaultBodyLimit::max(sterklicht_output::umx2::MAX_FIRMWARE)),
        )
        .route("/gdtf", get(gdtf_download).post(gdtf_upload).layer(DefaultBodyLimit::max(MAX_PLAN)))
        .route(
            "/lichtplan",
            get(plan_download).post(plan_upload).layer(DefaultBodyLimit::max(MAX_PLAN)),
        )
        .route(
            "/beeld",
            axum::routing::post(media_upload)
                .layer(DefaultBodyLimit::max(sterklicht_show::media::MAX_FILE + 1024)),
        )
        .route("/beeld/{id}", get(media_png))
        .route("/sterklicht", get(|| async { ALIVE }))
        .route("/js/taal.js", get(language_js))
        .fallback(static_file)
        .layer(axum::middleware::from_fn_with_state(state.clone(), gate))
        .layer(axum::middleware::map_response(no_cache))
        .with_state(state)
}

/// Pagina's en scripts zitten in het programma zelf. Na een update moet het
/// venster (WebView2/WebKitGTK) of een tablet-browser die altijd opnieuw
/// ophalen en nooit een oude kopie uit de eigen cache tonen.
async fn no_cache(mut resp: axum::response::Response) -> axum::response::Response {
    resp.headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(axum::http::HeaderValue::from_static("no-cache, no-store, must-revalidate"));
    resp
}

/// Wie er aan de andere kant zit: de lichttafel zelf (`device: None`) of een
/// gekoppelde tablet.
#[derive(Debug, Clone)]
pub struct Peer {
    pub device: Option<pairing::Device>,
}

/// Zonder koppeling bereikbaar (voor de pagina Koppelen).
const OPEN_PATHS: &[&str] = &[
    "/koppelen",
    "/koppelen/status",
    "/logo.png",
    "/icon.png",
    "/app.css",
    "/sterklicht",
    "/js/taal.js",
    "/js/en.js",
    "/js/lang.js",
];

/// Alleen deze computer zelf, of een tablet die op de lichttafel is goedgekeurd.
async fn gate(
    State(state): State<AppState>,
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::StatusCode;
    let ip = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0.ip());
    let peer = match ip {
        Some(ip) if pairing::is_local(ip) => Some(Peer { device: None }),
        _ => req
            .headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(pairing::token_from_cookie)
            .and_then(|t| {
                let s = state.net.settings.lock().ok()?;
                pairing::find(&s.devices, t).cloned()
            })
            .map(|d| Peer { device: Some(d) }),
    };
    let path = req.uri().path().to_string();
    match peer {
        // Een tablet die gewoon het adres opent, krijgt de tabletschermen.
        Some(Peer { device: Some(_) }) if path == "/" && req.uri().query().is_none() => {
            axum::response::Redirect::to("/tablet").into_response()
        }
        // Met beperkte rechten alleen de tabletschermen, niet de volledige tafel.
        Some(Peer { device: Some(d) }) if !d.access.is_full() && path == "/" => {
            axum::response::Redirect::to("/tablet").into_response()
        }
        Some(p) => {
            req.extensions_mut().insert(p);
            next.run(req).await
        }
        None if OPEN_PATHS.contains(&path.as_str()) => next.run(req).await,
        None if path == "/" || path == "/tablet" => {
            let back = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
            let to = format!("/koppelen?terug={}", url_encode(&format!("{path}{back}")));
            axum::response::Redirect::to(&to).into_response()
        }
        None => (
            StatusCode::UNAUTHORIZED,
            tr("Deze tablet is nog niet gekoppeld.", "This tablet has not been paired yet."),
        )
            .into_response(),
    }
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Deserialize)]
struct PairAsk {
    #[serde(default)]
    name: String,
}

/// Een tablet vraagt om te koppelen.
async fn pair_request(
    State(state): State<AppState>,
    axum::extract::ConnectInfo(addr): axum::extract::ConnectInfo<std::net::SocketAddr>,
    axum::Json(ask): axum::Json<PairAsk>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    if !state.remote {
        return (
            StatusCode::FORBIDDEN,
            tr(
                "Tablet-toegang staat uit (Beheer › Tablet).",
                "Tablet access is off (Settings › Control › Tablet).",
            ),
        )
            .into_response();
    }
    match state.pairing.request(&ask.name, addr.ip()) {
        Ok(r) => {
            log::info!("Tablet wil koppelen: {} ({})", r.name, r.ip);
            let _ = state.tx.send(to_json(&pairing_msg(&state)));
            axum::Json(serde_json::json!({ "id": r.id, "code": r.code })).into_response()
        }
        Err(e) => (StatusCode::TOO_MANY_REQUESTS, e).into_response(),
    }
}

#[derive(Deserialize)]
struct PairPoll {
    id: String,
}

/// De tablet vraagt of hij al is goedgekeurd. Zo ja, dan krijgt hij de sleutel als cookie.
async fn pair_status(
    State(state): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<PairPoll>,
) -> axum::response::Response {
    let reply = |s: &str| axum::Json(serde_json::json!({ "state": s }));
    match state.pairing.poll(&q.id) {
        pairing::State::Waiting => reply("waiting").into_response(),
        pairing::State::Denied => {
            let _ = state.tx.send(to_json(&pairing_msg(&state)));
            reply("denied").into_response()
        }
        pairing::State::Gone => reply("gone").into_response(),
        pairing::State::Approved(token) => {
            let cookie = format!(
                "{}={token}; Path=/; Max-Age=315360000; HttpOnly; SameSite=Strict",
                pairing::COOKIE
            );
            ([(header::SET_COOKIE, cookie)], reply("approved")).into_response()
        }
    }
}

fn pairing_msg(state: &AppState) -> ServerMsg {
    let devices = state.net.settings.lock().map(|s| s.devices.clone()).unwrap_or_default();
    ServerMsg::Pairing { requests: state.pairing.waiting(), devices: state.pairing.infos(&devices) }
}

/// De uitvoer van dit moment, voor de schermen.
fn output_msg(state: &AppState) -> ServerMsg {
    let (levels, pixels) = state.show.screen(&state.show.output());
    ServerMsg::Output { levels, pixels }
}

pub(crate) fn to_json(msg: &ServerMsg) -> String {
    serde_json::to_string(msg).expect("bericht is altijd te serialiseren")
}

fn status_msg(state: &AppState) -> ServerMsg {
    let outputs = state
        .status
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|s| StatusItem {
            name: s.name,
            ok: s.ok,
            error: s.last_error.filter(|_| !s.ok),
            standby: s.standby,
        })
        .collect();
    ServerMsg::Status { outputs }
}

fn spawn_status_ticker(state: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            let _ = state.tx.send(to_json(&status_msg(&state)));
        }
    });
}

/// Tien keer per seconde: voortgang van fades en de uitvoer per armatuur, alleen als die veranderd is.
fn spawn_show_ticker(state: AppState) {
    // Elke 10 minuten een back-up als de show is veranderd.
    let backup = state.show.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(600));
        tick.tick().await;
        let mut last_rev = backup.lock().rev;
        loop {
            tick.tick().await;
            let (rev, show) = {
                let core = backup.lock();
                (core.rev, core.show.clone())
            };
            if rev != last_rev {
                last_rev = rev;
                let b = backup.clone();
                let _ = tokio::task::spawn_blocking(move || b.backup(&show, "automatisch")).await;
            }
        }
    });
    // Eén keer kort na het starten stil zoeken naar een nieuwe versie.
    {
        let (up, tx) = (state.update.clone(), state.tx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            if up.start(tr("Zoeken naar updates…", "Checking for updates…")) {
                up.check(true);
                let _ = tx.send(to_json(&ServerMsg::Update(up.info())));
            }
        });
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        let mut last_play = String::new();
        let mut last_out = String::new();
        let mut last_dmx = String::new();
        let mut last_smoke = String::new();
        let mut last_universes = state.show.universes();
        loop {
            tick.tick().await;
            // De show kan meer universes nodig hebben gekregen.
            let universes = state.show.universes();
            if universes != last_universes {
                last_universes = universes;
                let _ = state.tx.send(to_json(&hello(&state)));
                let _ = state.tx.send(to_json(&network_msg(&state)));
            }
            // Kijkt er niemand mee, dan hoeft er niets uitgerekend. Wie erbij komt,
            // krijgt eerst zelf de hele stand.
            if state.tx.receiver_count() == 0 {
                continue;
            }
            let play = to_json(&ServerMsg::Playback(state.show.playback()));
            if play != last_play {
                let _ = state.tx.send(play.clone());
                last_play = play;
            }
            let (levels, pixels) = state.show.screen(&state.show.recent_output());
            let out = to_json(&ServerMsg::Output { levels, pixels });
            if out != last_out {
                let _ = state.tx.send(out.clone());
                last_out = out;
            }
            let smoke = to_json(&ServerMsg::Smoke(state.show.smoke()));
            if smoke != last_smoke {
                let _ = state.tx.send(smoke.clone());
                last_smoke = smoke;
            }
            let dmx = to_json(&ServerMsg::Dmxout { values: state.show.dmx_out() });
            if dmx != last_dmx {
                let _ = state.tx.send(dmx.clone());
                last_dmx = dmx;
            }
        }
    });
}

/// De gekozen taal, voordat de andere scripts van de pagina laden.
async fn language_js(State(state): State<AppState>) -> impl IntoResponse {
    let code = language(&state).code();
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        format!("\"use strict\";\nconst LANG = \"{code}\";\n"),
    )
}

fn language(state: &AppState) -> Language {
    state.net.settings.lock().map(|s| s.language).unwrap_or_default()
}

async fn static_file(uri: axum::http::Uri) -> axum::response::Response {
    match FILES.iter().find(|(p, _, _)| *p == uri.path()) {
        Some((_, mime, body)) => ([(header::CONTENT_TYPE, *mime)], *body).into_response(),
        None => {
            (axum::http::StatusCode::NOT_FOUND, tr("Niet gevonden", "Not found")).into_response()
        }
    }
}

async fn library_index(State(state): State<AppState>) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/json")], state.library.index_json().as_ref().clone())
}

/// Bijwerken met een zip-bestand van open-fixture-library (uit Beheer).
async fn library_upload(
    State(state): State<AppState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    use axum::http::StatusCode;
    if !state.library.start() {
        return (
            StatusCode::CONFLICT,
            tr("de bibliotheek wordt al bijgewerkt", "the library is already being updated")
                .to_string(),
        );
    }
    let _ = state.tx.send(to_json(&ServerMsg::Library(state.library.info())));
    let lib = state.library.clone();
    let result = tokio::task::spawn_blocking(move || lib.install_zip(&body, &library::today()))
        .await
        .unwrap_or_else(|e| Err(tr!("interne fout: {e}" => "internal error: {e}")));
    let ok = result.is_ok();
    let error = result.as_ref().err().cloned().unwrap_or_default();
    let info = state.library.finish(result);
    let _ = state.tx.send(to_json(&ServerMsg::Library(info)));
    if ok {
        (StatusCode::OK, String::new())
    } else {
        (StatusCode::BAD_REQUEST, error)
    }
}

/// Grootste GDTF- of MVR-bestand (er zitten 3D-modellen in).
const MAX_PLAN: usize = 300 * 1024 * 1024;

/// Een tablet met beperkte rechten mag de show niet wijzigen.
fn may_edit(peer: &Peer) -> Result<(), (axum::http::StatusCode, String)> {
    if peer.device.as_ref().is_some_and(|d| !d.access.is_full()) {
        return Err((
            axum::http::StatusCode::FORBIDDEN,
            tr("deze tablet mag de show niet wijzigen", "this tablet may not change the show")
                .into(),
        ));
    }
    Ok(())
}

/// Leest of schrijft een bestand in een aparte thread, zodat de uitvoer doorloopt.
async fn in_background<T: Send + 'static>(
    read: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, (axum::http::StatusCode, String)> {
    tokio::task::spawn_blocking(read)
        .await
        .unwrap_or_else(|e| Err(tr!("interne fout: {e}" => "internal error: {e}")))
        .map_err(|e| (axum::http::StatusCode::BAD_REQUEST, e))
}

/// Een GDTF-profiel van een fabrikant (uit Patch). Geeft de sleutel van het profiel.
async fn gdtf_upload(
    State(state): State<AppState>,
    axum::Extension(peer): axum::Extension<Peer>,
    body: axum::body::Bytes,
) -> Result<String, (axum::http::StatusCode, String)> {
    may_edit(&peer)?;
    let show = state.show.clone();
    let (msgs, key) = in_background(move || {
        let fixture_type = sterklicht_show::gdtf::parse(&body)?.fixture_type;
        let key = fixture_type.key.clone();
        let changed = show.apply(ShowCmd::AddLibraryType { fixture_type })?;
        Ok((show_msgs(&show, changed), key))
    })
    .await?;
    for m in msgs {
        let _ = state.tx.send(to_json(&m));
    }
    Ok(key)
}

#[derive(Deserialize)]
struct PlanQuery {
    /// Alleen kijken wat er zou gebeuren.
    #[serde(default)]
    proef: bool,
    #[serde(default)]
    update: bool,
    #[serde(default)]
    places: bool,
    origin: Option<sterklicht_show::mvr::Origin>,
}

/// Een lichtplan (MVR) inlezen, of met `proef=true` alleen het verslag ervan.
async fn plan_upload(
    State(state): State<AppState>,
    axum::Extension(peer): axum::Extension<Peer>,
    axum::extract::Query(q): axum::extract::Query<PlanQuery>,
    body: axum::body::Bytes,
) -> Result<axum::response::Response, (axum::http::StatusCode, String)> {
    may_edit(&peer)?;
    let show = state.show.clone();
    let options =
        sterklicht_show::mvr::Options { update: q.update, places: q.places, origin: q.origin };
    let (report, msgs) = in_background(move || {
        let plan = Arc::new(sterklicht_show::mvr::parse(&body)?);
        if q.proef {
            return Ok((Some(show.preview_plan(&plan, options)?), Vec::new()));
        }
        let changed = show.apply(ShowCmd::ImportPlan { plan, options })?;
        Ok((None, show_msgs(&show, changed)))
    })
    .await?;
    for m in msgs {
        let _ = state.tx.send(to_json(&m));
    }
    Ok(axum::Json(report).into_response())
}

/// Bewaart de firmware voor een SandBox UMX2 (gekozen in Beheer > Netwerk).
/// Een ingestelde UMX2 probeert het vanzelf opnieuw en vindt dan het bestand.
async fn umx2_firmware(
    State(state): State<AppState>,
    axum::Extension(peer): axum::Extension<Peer>,
    body: axum::body::Bytes,
) -> axum::response::Response {
    use axum::http::StatusCode;
    if peer.device.is_some_and(|d| !d.access.is_full()) {
        return (
            StatusCode::FORBIDDEN,
            tr("deze tablet mag geen instellingen wijzigen", "this tablet may not change settings"),
        )
            .into_response();
    }
    match sterklicht_output::umx2::install_firmware(&body) {
        Ok(()) => {
            let _ = state.tx.send(to_json(&network_msg(&state)));
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

#[derive(Deserialize)]
struct MediaName {
    #[serde(default)]
    naam: String,
}

/// Leest een foto of GIF en zet hem in de show. Antwoordt met het id.
async fn media_upload(
    State(state): State<AppState>,
    axum::Extension(peer): axum::Extension<Peer>,
    axum::extract::Query(q): axum::extract::Query<MediaName>,
    body: axum::body::Bytes,
) -> axum::response::Response {
    use axum::http::StatusCode;
    if peer.device.is_some_and(|d| !d.access.is_full()) {
        return (
            StatusCode::FORBIDDEN,
            tr("deze tablet mag de show niet wijzigen", "this tablet may not change the show"),
        )
            .into_response();
    }
    let show = state.show.clone();
    // Inlezen kan even duren en mag de uitvoer niet ophouden.
    let result = tokio::task::spawn_blocking(move || {
        let frames = Arc::new(sterklicht_show::media::decode(&body)?);
        let changed = show.apply(ShowCmd::MediaAdd { name: q.naam, frames: frames.clone() })?;
        let id = show
            .lock()
            .show
            .media
            .iter()
            .rev()
            .find(|m| Arc::ptr_eq(&m.frames, &frames))
            .map(|m| m.id);
        Ok((show_msgs(&show, changed), id.unwrap_or(0)))
    })
    .await
    .unwrap_or_else(|_| {
        Err(tr(
            "dit bestand is niet te lezen als foto of GIF",
            "this file cannot be read as a photo or GIF",
        )
        .to_string())
    });
    match result {
        Ok((msgs, id)) => {
            for m in msgs {
                let _ = state.tx.send(to_json(&m));
            }
            id.to_string().into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

/// Het eerste beeld van een foto of GIF, als plaatje op de knop.
async fn media_png(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<u32>,
) -> axum::response::Response {
    let frames = state.show.lock().show.media.iter().find(|m| m.id == id).map(|m| m.frames.clone());
    match frames {
        Some(f) => ([(header::CONTENT_TYPE, "image/png")], f.png()).into_response(),
        None => {
            (axum::http::StatusCode::NOT_FOUND, tr("Niet gevonden", "Not found")).into_response()
        }
    }
}

async fn download_show(State(state): State<AppState>) -> impl IntoResponse {
    let (name, text) = {
        let core = state.show.lock();
        (core.show.name.clone(), core.show.to_json())
    };
    let file = format!("{}.sterklicht.json", file_stem(&name));
    attachment("application/json; charset=utf-8", &file, text.into_bytes())
}

/// Naam van de show als bestandsnaam, zonder tekens die daar niet in mogen.
fn file_stem(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
        .collect();
    if safe.trim().is_empty() {
        "show".to_string()
    } else {
        safe.trim().to_string()
    }
}

/// Een bestand om op te slaan. Letters met accenten gaan apart mee (RFC 5987),
/// want in de gewone bestandsnaam mag alleen ASCII.
fn attachment(kind: &str, file: &str, data: Vec<u8>) -> axum::response::Response {
    let plain: String =
        file.chars().map(|c| if c.is_ascii() && c != '"' { c } else { '_' }).collect();
    let mut full = String::new();
    for b in file.bytes() {
        if b.is_ascii_alphanumeric() || b"-._".contains(&b) {
            full.push(b as char);
        } else {
            full.push_str(&format!("%{b:02X}"));
        }
    }
    let how = format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{full}");
    ([(header::CONTENT_TYPE, kind.to_string()), (header::CONTENT_DISPOSITION, how)], data)
        .into_response()
}

#[derive(Deserialize)]
struct TypeQuery {
    key: String,
    /// In een zip, om in te sturen voor de website.
    #[serde(default)]
    zip: bool,
}

/// Een profiel uit de show als GDTF-bestand.
async fn gdtf_download(
    State(state): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<TypeQuery>,
) -> Result<axum::response::Response, (axum::http::StatusCode, String)> {
    let t = state.show.lock().show.patch.kind(&q.key).cloned();
    let Some(t) = t else {
        let e = tr("dit profiel staat niet in de show", "this profile is not in the show");
        return Err((axum::http::StatusCode::NOT_FOUND, e.into()));
    };
    let mut file = sterklicht_show::gdtf_write::file_name(&t);
    if q.zip {
        file = file.replace(".gdtf", ".zip");
    }
    let data = in_background(move || match q.zip {
        true => sterklicht_show::gdtf_write::write_zip(&t),
        false => sterklicht_show::gdtf_write::write(&t),
    })
    .await?;
    Ok(attachment("application/octet-stream", &file, data))
}

/// De lampen van de show als lichtplan (MVR).
async fn plan_download(
    State(state): State<AppState>,
) -> Result<axum::response::Response, (axum::http::StatusCode, String)> {
    let show = state.show.lock().show.clone();
    let file = format!("{}.mvr", file_stem(&show.name));
    let data = in_background(move || sterklicht_show::mvr_write::write(&show)).await?;
    Ok(attachment("application/octet-stream", &file, data))
}

/// Berichten voor de schermen na een showcommando.
pub(crate) fn show_msgs(show: &ShowControl, c: crate::show::Changed) -> Vec<ServerMsg> {
    let mut out = Vec::new();
    if c.show {
        out.push(ServerMsg::ShowData(show.data()));
    }
    if c.programmer || c.show {
        out.push(ServerMsg::Programmer(show.programmer()));
    }
    if c.playback || c.show {
        out.push(ServerMsg::Playback(show.playback()));
    }
    if c.masters {
        out.push(ServerMsg::Masters(show.masters()));
    }
    out
}

fn hello(state: &AppState) -> ServerMsg {
    let values: Vec<Vec<u8>> = match state.dmx.read() {
        Ok(d) => d.iter().map(|(_, u)| u.as_slice().to_vec()).collect(),
        Err(_) => Vec::new(),
    };
    ServerMsg::Hello { lang: language(state), universes: values.len() as u16, values }
}

fn network_msg(state: &AppState) -> ServerMsg {
    ServerMsg::Network {
        interfaces: network::list_interfaces(),
        usb_ports: sterklicht_output::usb::list_ports(),
        settings: NetworkSettings {
            universes: state.show.universes(),
            ..state.net.settings.lock().map(|s| s.network.clone()).unwrap_or_default()
        },
        warnings: state.net.warnings.lock().map(|w| w.clone()).unwrap_or_default(),
    }
}

/// Waar een ArtPoll heen gaat: de broadcast van elke netwerkkaart, de
/// algemene broadcast en de ingestelde Art-Net-nodes.
fn discover_targets(state: &AppState) -> Vec<std::net::Ipv4Addr> {
    let mut out: Vec<std::net::Ipv4Addr> =
        network::list_interfaces().into_iter().filter_map(|i| i.broadcast).collect();
    out.push(std::net::Ipv4Addr::BROADCAST);
    if let Ok(s) = state.net.settings.lock() {
        out.extend(s.network.artnet_nodes.iter().map(|n| n.ip));
    }
    out.sort();
    out.dedup();
    out
}

/// Waar RDM zoekt: Art-Net als dat aan staat, over alle universes van de show.
fn rdm_plan(state: &AppState) -> crate::rdm::SearchPlan {
    let (artnet, sacn) = state
        .net
        .settings
        .lock()
        .map(|s| (s.network.artnet, s.network.sacn))
        .unwrap_or((false, false));
    crate::rdm::SearchPlan {
        artnet_targets: if artnet { discover_targets(state) } else { Vec::new() },
        universes: (1..=state.show.universes()).collect(),
        sacn,
    }
}

fn rdm_act(
    state: &AppState,
    uid: sterklicht_output::rdm::Uid,
    what: crate::rdm::Action,
) -> Result<ServerMsg, String> {
    let tx = state.tx.clone();
    Ok(ServerMsg::Rdm(state.rdm.act(uid, what, move |i| {
        let _ = tx.send(to_json(&ServerMsg::Rdm(i)));
    })?))
}

fn admin_msg(state: &AppState) -> ServerMsg {
    let show_path = |p: Option<&PathBuf>| p.map(|p| p.display().to_string());
    ServerMsg::Admin(AdminInfo {
        remote_active: state.remote,
        remote_saved: state.net.settings.lock().map(|s| s.remote).unwrap_or(false),
        addresses: std::iter::once(crate::mdns::url(state.port))
            .chain(
                network::list_interfaces()
                    .into_iter()
                    .map(|i| format!("http://{}:{}", i.ip, state.port)),
            )
            .collect(),
        show_file: show_path(state.show.path.as_ref()),
        backup_dir: show_path(state.show.backup_dir().as_ref()),
        settings_file: show_path(state.net.settings_path.as_ref()),
    })
}

fn welcome_msg(state: &AppState) -> ServerMsg {
    let core = state.show.lock();
    ServerMsg::Welcome(WelcomeInfo {
        pending: state.welcome.load(std::sync::atomic::Ordering::SeqCst),
        show_name: core.show.name.clone(),
        fixtures: core.show.patch.fixtures.len(),
        cues: core.show.cues.cues.len(),
        cue: core.show.active_cue.map(|n| n.to_string()),
    })
}

pub(crate) fn save_settings(
    state: &AppState,
    change: impl FnOnce(&mut Settings),
) -> Result<(), String> {
    let saved = {
        let mut s = state
            .net
            .settings
            .lock()
            .map_err(|_| tr("interne fout", "internal error").to_string())?;
        change(&mut s);
        s.clone()
    };
    if let Some(path) = &state.net.settings_path {
        settings::save(path, &saved)
            .map_err(|e| tr!("Instellingen niet bewaard: {e}" => "Settings not saved: {e}"))?;
    }
    Ok(())
}

/// Past de Stream Deck aan, bewaart zo nodig de instellingen en geeft het
/// bericht voor de schermen.
fn deck_change(
    state: &AppState,
    save: bool,
    change: impl FnOnce(&mut crate::deck::DeckInfo) -> Result<(), String>,
) -> Result<ServerMsg, String> {
    let saved = {
        let mut d =
            state.deck.lock().map_err(|_| tr("interne fout", "internal error").to_string())?;
        change(&mut d)?;
        d.settings()
    };
    if save {
        save_settings(state, |s| s.streamdeck = saved)?;
    }
    deck_msg(state)
}

fn deck_msg(state: &AppState) -> Result<ServerMsg, String> {
    crate::deck::info_msg(&state.deck)
        .ok_or_else(|| tr("interne fout", "internal error").to_string())
}

fn surface_msg(state: &AppState) -> ServerMsg {
    ServerMsg::Surface(
        state.surface.lock().map(|i| i.clone()).unwrap_or_else(|_| SurfaceInfo::new()),
    )
}

/// Past nieuwe netwerkinstellingen toe zonder het licht te onderbreken, en
/// bewaart ze voor de volgende keer.
/// Mag dit aantal universes? Lampen mogen er niet buiten vallen.
fn check_universes(state: &AppState, count: u16) -> Result<(), String> {
    let max = MAX_UNIVERSES.max(state.show.universes());
    if count < 1 || count > max {
        return Err(tr!("kies 1 t/m {max} universes" => "choose 1 to {max} universes"));
    }
    let highest = state.show.lock().show.patch.highest_universe();
    if count < highest {
        return Err(tr!(
            "er zitten lampen op universe {highest}; haal die eerst weg of geef ze een ander adres" => "there are fixtures on universe {highest}; remove them or give them another address first"
        ));
    }
    Ok(())
}

fn apply_network(state: &AppState, new: NetworkSettings) -> Result<ServerMsg, String> {
    change_network(state, |_| new)
}

/// Past de netwerkinstellingen toe. `change` krijgt de instellingen van dat
/// moment. Eén tegelijk: opent de telefoon de uitgangen opnieuw terwijl iemand
/// nieuwe nodes kiest, dan mogen de oude nodes niet terugkomen.
fn change_network(
    state: &AppState,
    change: impl FnOnce(NetworkSettings) -> NetworkSettings,
) -> Result<ServerMsg, String> {
    let _one = state.net.changing.lock().unwrap_or_else(|e| e.into_inner());
    let new = change(state.settings().network);
    state.show.set_universes(new.universes);
    let mut plan = network::plan(&new, &network::list_interfaces());
    let priority = state.reserve_settings().sacn_priority();
    let outputs = network::build_outputs(&mut plan, priority);
    replace_outputs(&state.net.outputs, outputs);
    if let Ok(mut w) = state.net.warnings.lock() {
        *w = plan.warnings;
    }
    let saved = {
        let mut s = state
            .net
            .settings
            .lock()
            .map_err(|_| tr("interne fout", "internal error").to_string())?;
        s.network = new;
        s.clone()
    };
    if let Some(path) = &state.net.settings_path {
        if let Err(e) = settings::save(path, &saved) {
            log::warn!("Instellingen niet bewaard: {e}");
            if let Ok(mut w) = state.net.warnings.lock() {
                w.push(tr!("Instellingen konden niet worden bewaard: {e}" => "Settings could not be saved: {e}"));
            }
        }
    }
    Ok(network_msg(state))
}

/// De uitgangen opnieuw openen met dezelfde instellingen.
pub(crate) fn reopen_network(state: &AppState) {
    if let Ok(m) = change_network(state, |now| now) {
        let _ = state.tx.send(to_json(&m));
    }
}

fn osnet_msg(busy: bool, done: bool, error: Option<String>) -> ServerMsg {
    ServerMsg::Osnet { ports: crate::osnet::ports(), busy, done, error }
}

fn wifi_msg() -> ServerMsg {
    ServerMsg::Wifi { info: crate::wifi::info(), busy: None, done: None, error: None }
}

/// Doet iets met de wifi in een eigen thread (het duurt secondes) en meldt de
/// uitslag aan alle schermen.
fn wifi_job(
    state: &AppState,
    what: &'static str,
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<ServerMsg, String> {
    use std::sync::atomic::Ordering::SeqCst;
    if state.wifi_busy.swap(true, SeqCst) {
        return Err(tr("de wifi is al bezig", "the Wi-Fi is already busy").into());
    }
    let state = state.clone();
    std::thread::spawn(move || {
        let error = job().err();
        state.wifi_busy.store(false, SeqCst);
        let info = crate::wifi::info();
        let done = ServerMsg::Wifi { info, busy: None, done: Some(what), error };
        for m in [network_msg(&state), admin_msg(&state), done] {
            let _ = state.tx.send(to_json(&m));
        }
    });
    Ok(ServerMsg::Wifi { info: crate::wifi::info(), busy: Some(what), done: None, error: None })
}

/// Geeft een netwerkpoort een ander adres. Ging de DMX via het oude adres,
/// dan gaat hij daarna via het nieuwe.
fn osnet_set(
    state: &AppState,
    mac: &str,
    fixed: Option<crate::osnet::Fixed>,
) -> Result<(), String> {
    let (old, new) = crate::osnet::apply(mac, fixed)?;
    change_network(state, |mut now| {
        if now.interface.is_some_and(|ip| old.contains(&ip)) {
            now.interface = new;
        }
        now
    })?;
    Ok(())
}

/// De gekozen netwerkkaart kan later pas een adres krijgen (kabel er later
/// in, router start traag). Zodra hij er is, gaat de DMX er weer via.
pub fn watch_interface(state: AppState, mut present: bool) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let Some(settings) = state.net.settings.lock().ok().map(|s| s.network.clone()) else {
            return;
        };
        let now = settings
            .interface
            .is_none_or(|ip| network::list_interfaces().iter().any(|i| i.ip == ip));
        if now && !present {
            log::info!("De gekozen netwerkkaart is er weer");
            if let Ok(m) = change_network(&state, |now| now) {
                let _ = state.tx.send(to_json(&m));
            }
        }
        present = now;
    });
}

/// Voert een bericht van een scherm uit. Geeft de berichten terug die naar
/// alle schermen moeten, of een foutmelding voor alleen dit scherm.
pub fn apply(state: &AppState, msg: ClientMsg) -> Result<Vec<ServerMsg>, String> {
    let dmx = || state.dmx.write().map_err(|_| tr("interne fout", "internal error").to_string());
    let one = match msg {
        ClientMsg::Set { universe, channel, value } => {
            state.show.check_active()?;
            dmx()?.set(universe, channel, value).map_err(|e| e.to_string())?;
            ServerMsg::Set { universe, channel, value }
        }
        ClientMsg::Clear => {
            state.show.check_active()?;
            dmx()?.clear();
            ServerMsg::Clear
        }
        ClientMsg::GetNetwork => network_msg(state),
        ClientMsg::School { cmd } => return crate::school::apply(state, cmd),
        ClientMsg::PhoneLight { on } => crate::phone::set_light(state, on)?,
        ClientMsg::Network { settings } => {
            check_universes(state, settings.universes)?;
            apply_network(state, settings)?
        }
        ClientMsg::Bank { universe, first_channel } => {
            if !panel::set_bank(&state.surface, state.show.universes(), universe, first_channel) {
                return Err(
                    tr!("universe {universe} bestaat niet" => "universe {universe} does not exist"),
                );
            }
            surface_msg(state)
        }
        ClientMsg::Show { cmd } => {
            let changed = state.show.apply(*cmd)?;
            return Ok(show_msgs(&state.show, changed));
        }
        ClientMsg::GetBackups => ServerMsg::Backups { list: state.show.backups() },
        ClientMsg::Panel { mode, sub_page } => {
            panel::set_mode(&state.surface, mode, sub_page);
            surface_msg(state)
        }
        ClientMsg::PanelEncoders { attrs } => {
            panel::set_encoders(&state.surface, attrs);
            surface_msg(state)
        }
        ClientMsg::PanelAssign { mode, element, action, reset } => {
            let custom = panel::assign(
                &state.surface,
                mode,
                element,
                if reset { None } else { Some(action) },
            )?;
            save_settings(state, |s| s.bcf2000 = custom)?;
            surface_msg(state)
        }
        ClientMsg::PanelMidi { midi } => {
            let map = midi.to_map()?;
            if let Some(shared) = &state.bcf_map {
                if let Ok(mut m) = shared.write() {
                    *m = map;
                }
            }
            if let Ok(mut i) = state.surface.lock() {
                i.midi = midi;
                i.foreign = false;
            }
            save_settings(state, |s| s.bcf2000_midi = midi)?;
            surface_msg(state)
        }
        ClientMsg::PanelProgram => {
            let Some(device) = state.bcf_device.clone() else {
                return Err(tr(
                    "De BCF2000 staat uit (--no-bcf2000).",
                    "The BCF2000 is disabled (--no-bcf2000).",
                )
                .into());
            };
            {
                let mut info = state
                    .surface
                    .lock()
                    .map_err(|_| tr("paneel niet bereikbaar", "panel not reachable"))?;
                if info.name.is_none() {
                    return Err(
                        tr("Er is geen BCF2000 aangesloten.", "No BCF2000 is connected.").into()
                    );
                }
                if info.program.as_deref() == Some("busy") {
                    return Err(tr(
                        "De BCF2000 wordt al ingesteld.",
                        "The BCF2000 is already being set up.",
                    )
                    .into());
                }
                info.program = Some("busy".into());
            }
            // Duurt een paar seconden: niet in deze verbinding wachten. De
            // uitkomst komt via de paneelthread terug naar alle schermen.
            let info = state.surface.clone();
            let tx = state.sender();
            std::thread::spawn(move || {
                let result = match device.lock() {
                    Ok(mut d) => match d.as_mut() {
                        Some(dev) => dev.program(),
                        None => Err(std::io::Error::other(tr(
                            "geen BCF2000 aangesloten",
                            "no BCF2000 connected",
                        ))),
                    },
                    Err(_) => Err(std::io::Error::other(tr(
                        "paneel niet bereikbaar",
                        "panel not reachable",
                    ))),
                };
                if let Err(e) = result {
                    log::warn!("BCF2000 instellen mislukt: {e}");
                    if let Ok(mut i) = info.lock() {
                        if i.program.as_deref() == Some("busy") {
                            i.program = Some(e.to_string());
                            let _ = tx.send(to_json(&ServerMsg::Surface(i.clone())));
                        }
                    }
                }
            });
            surface_msg(state)
        }
        ClientMsg::PanelReset => {
            let custom = panel::reset_custom(&state.surface);
            save_settings(state, |s| s.bcf2000 = custom)?;
            surface_msg(state)
        }
        ClientMsg::MidiconAssign { element, action, reset } => {
            let saved = {
                let mut m = state
                    .midicon
                    .lock()
                    .map_err(|_| tr("interne fout", "internal error").to_string())?;
                m.assign(element, if reset { None } else { Some(action) })?;
                m.settings()
            };
            save_settings(state, |s| s.midicon = saved)?;
            crate::midicon::info_msg(&state.midicon)
        }
        ClientMsg::MidiconReset => {
            let saved = {
                let mut m = state
                    .midicon
                    .lock()
                    .map_err(|_| tr("interne fout", "internal error").to_string())?;
                m.custom.clear();
                m.settings()
            };
            save_settings(state, |s| s.midicon = saved)?;
            crate::midicon::info_msg(&state.midicon)
        }
        ClientMsg::MidiconPort { port } => {
            let port: String = port.trim().chars().take(80).collect();
            let wanted = sterklicht_control::midicon::wanted_port;
            let saved = {
                let mut m = state
                    .midicon
                    .lock()
                    .map_err(|_| tr("interne fout", "internal error").to_string())?;
                let old = wanted(&m.port);
                m.port = port.clone();
                if let Some(p) = &state.midicon_port {
                    if let Ok(mut skip) = state.midi_skip.write() {
                        skip.retain(|s| *s != old);
                        skip.push(wanted(&port));
                    }
                    if let Ok(mut p) = p.write() {
                        *p = port;
                    }
                }
                m.settings()
            };
            save_settings(state, |s| s.midicon = saved)?;
            crate::midicon::info_msg(&state.midicon)
        }
        ClientMsg::DeckKey { page, index, key } => {
            deck_change(state, true, |d| d.set_key(page, index, key))?
        }
        ClientMsg::DeckPage { page } => deck_change(state, false, |d| {
            d.show_page(page);
            Ok(())
        })?,
        ClientMsg::DeckAddPage => {
            deck_change(state, true, |d| d.add_page().map(|p| d.show_page(p)))?
        }
        ClientMsg::DeckRemovePage { page } => deck_change(state, true, |d| d.remove_page(page))?,
        ClientMsg::DeckBrightness { value } => deck_change(state, true, |d| {
            d.brightness = value.min(100);
            Ok(())
        })?,
        ClientMsg::DeckReset => deck_change(state, true, |d| {
            d.reset();
            Ok(())
        })?,
        ClientMsg::MidiLearn { action } => return Ok(state.midi.learn(action)),
        ClientMsg::MidiDelete { index } => return state.midi.delete(index),
        ClientMsg::TimeSettings { settings } => {
            let settings = settings.check()?;
            state.time.set(settings.clone());
            save_settings(state, |s| s.time = settings)?;
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::TimeFollow { on } => {
            let settings = state.time.follow(on);
            save_settings(state, |s| s.time = settings)?;
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::TimeRecord { on } => {
            state.time.record(on);
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::TimeInputs => {
            state.time.scan_inputs();
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::MusicSettings { settings } => {
            let settings = settings.check()?;
            state.music.set(settings.clone());
            save_settings(state, |s| s.music = settings)?;
            ServerMsg::Music(state.music.info())
        }
        ClientMsg::MusicListen { on } => {
            let settings = state.music.listen(on);
            save_settings(state, |s| s.music = settings)?;
            ServerMsg::Music(state.music.info())
        }
        ClientMsg::MusicInputs => {
            state.music.scan_inputs();
            ServerMsg::Music(state.music.info())
        }
        ClientMsg::GetAdmin => admin_msg(state),
        ClientMsg::Quit => {
            state.reserve.plan_quit();
            state.quit.notify_one();
            return Ok(Vec::new());
        }
        ClientMsg::GetType { key } => {
            let t = state.show.lock().show.patch.kind(&key).cloned();
            ServerMsg::Fixturetype {
                fixture_type: t
                    .ok_or_else(|| tr!("onbekend type \"{key}\"" => "unknown type \"{key}\""))?,
            }
        }
        ClientMsg::Welcome { choice } => {
            let mut out = match choice.as_str() {
                "continue" => Vec::new(),
                "new" => show_msgs(&state.show, state.show.apply(ShowCmd::NewShow)?),
                _ => return Err(tr!("onbekende keuze: {choice}" => "unknown choice: {choice}")),
            };
            state.welcome.store(false, std::sync::atomic::Ordering::SeqCst);
            out.push(welcome_msg(state));
            return Ok(out);
        }
        ClientMsg::Remote { on } => {
            save_settings(state, |s| s.remote = on)?;
            admin_msg(state)
        }
        ClientMsg::Language { lang } => {
            save_settings(state, |s| s.language = lang)?;
            let warnings = || {
                let settings = state.net.settings.lock().map(|s| s.network.clone());
                let settings = settings.unwrap_or_default();
                network::plan(&settings, &network::list_interfaces()).warnings
            };
            let old = warnings();
            lang.activate();
            // Waarschuwingen die er al stonden, in de nieuwe taal.
            let new = warnings();
            if let Ok(mut w) = state.net.warnings.lock() {
                for x in w.iter_mut() {
                    if let Some(n) = old.iter().position(|o| o == x).and_then(|i| new.get(i)) {
                        *x = n.clone();
                    }
                }
            }
            // De show zelf verandert niet, alleen namen die Sterklicht zelf gaf.
            if let Ok(mut core) = state.show.core.lock() {
                core.show.refresh_default_names();
            }
            ServerMsg::Language { lang }
        }
        ClientMsg::PairApprove { id } => {
            let dev = state.pairing.approve(&id)?;
            log::info!("Tablet gekoppeld: {}", dev.name);
            save_settings(state, |s| s.devices.push(dev))?;
            pairing_msg(state)
        }
        ClientMsg::PairDeny { id } => {
            state.pairing.deny(&id);
            pairing_msg(state)
        }
        ClientMsg::OscPair { id, ok } => {
            let devices = state.time.osc_answer(&id, ok)?;
            save_settings(state, |s| s.osc_devices = devices)?;
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::OscRevoke { ip } => {
            let devices = state.time.osc_revoke(ip);
            save_settings(state, |s| s.osc_devices = devices)?;
            ServerMsg::Time(state.time.info())
        }
        ClientMsg::PairRevoke { id } => {
            save_settings(state, |s| s.devices.retain(|d| d.id != id))?;
            let _ = state.revoked.send(id);
            pairing_msg(state)
        }
        ClientMsg::PairAccess { id, access } => {
            let known = state
                .net
                .settings
                .lock()
                .map(|s| s.devices.iter().any(|d| d.id == id))
                .unwrap_or(false);
            if !known {
                return Err(tr(
                    "deze tablet is niet (meer) gekoppeld",
                    "this tablet is not paired (any more)",
                )
                .into());
            }
            save_settings(state, |s| {
                for d in s.devices.iter_mut().filter(|d| d.id == id) {
                    d.access = access;
                }
            })?;
            // Verbinding opnieuw: de tablet krijgt meteen de nieuwe rechten.
            let _ = state.revoked.send(id);
            pairing_msg(state)
        }
        ClientMsg::LibraryAdd { key } => {
            let fixture_type = state.library.fixture(&key)?;
            let changed = state.show.apply(ShowCmd::AddLibraryType { fixture_type })?;
            return Ok(show_msgs(&state.show, changed));
        }
        ClientMsg::TestShow => {
            let show = crate::testshow::build(&|k| state.library.fixture(k))?;
            let changed = state.show.apply(ShowCmd::OpenShow { text: show.to_json() })?;
            return Ok(show_msgs(&state.show, changed));
        }
        ClientMsg::DemoShow => {
            let show = crate::demoshow::build(&|k| state.library.fixture(k))?;
            let changed = state.show.apply(ShowCmd::OpenShow { text: show.to_json() })?;
            return Ok(show_msgs(&state.show, changed));
        }
        ClientMsg::Preview { cue } => {
            let (levels, pixels) = state.show.screen(&state.show.preview(&cue)?);
            ServerMsg::Preview { cue, levels, pixels }
        }
        ClientMsg::Reserve { order } => {
            // De regelthread voert het uit en stuurt de nieuwe stand rond.
            state.reserve.order(order);
            return Ok(Vec::new());
        }
        ClientMsg::ArtnetDiscover => {
            let targets = discover_targets(state);
            let tx = state.tx.clone();
            std::thread::spawn(move || {
                let msg = match sterklicht_output::nodes::discover(
                    &targets,
                    std::time::Duration::from_millis(2500),
                ) {
                    Ok(nodes) => ServerMsg::ArtnetNodes {
                        searching: false,
                        nodes,
                        error: None,
                        message: None,
                    },
                    Err(e) => ServerMsg::ArtnetNodes {
                        searching: false,
                        nodes: Vec::new(),
                        error: Some(tr!("zoeken lukte niet: {e}" => "search failed: {e}")),
                        message: None,
                    },
                };
                let _ = tx.send(to_json(&msg));
            });
            ServerMsg::ArtnetNodes {
                searching: true,
                nodes: Vec::new(),
                error: None,
                message: None,
            }
        }
        ClientMsg::RdmDiscover => {
            let tx = state.tx.clone();
            let plan = rdm_plan(state);
            ServerMsg::Rdm(state.rdm.discover(plan, move |i| {
                let _ = tx.send(to_json(&ServerMsg::Rdm(i)));
            })?)
        }
        ClientMsg::GetRdm => ServerMsg::Rdm(state.rdm.info()),
        ClientMsg::RdmIdentify { uid, on } => {
            rdm_act(state, uid, crate::rdm::Action::Identify(on))?
        }
        ClientMsg::RdmIdentifyOff => {
            let tx = state.tx.clone();
            state.rdm.identify_off_all(move |i| {
                let _ = tx.send(to_json(&ServerMsg::Rdm(i)));
            });
            ServerMsg::Rdm(state.rdm.info())
        }
        ClientMsg::RdmRefresh { uid } => rdm_act(state, uid, crate::rdm::Action::Refresh)?,
        ClientMsg::RdmSet { uid, change } => {
            if let Some(a) = change.address {
                if !(1..=512).contains(&a) {
                    return Err(tr(
                        "een DMX-adres gaat van 1 tot 512",
                        "a DMX address goes from 1 to 512",
                    )
                    .into());
                }
            }
            rdm_act(state, uid, crate::rdm::Action::Change(change))?
        }
        ClientMsg::ArtnetWeb { ip } => {
            let url = format!("http://{ip}/");
            webbrowser::open(&url).map_err(
                |e| tr!("browser openen lukte niet: {e}" => "could not open the browser: {e}"),
            )?;
            ServerMsg::ArtnetNodes {
                searching: false,
                nodes: Vec::new(),
                error: None,
                message: Some(
                    tr!("Webinterface van {ip} geopend in de browser." => "Web interface of {ip} opened in the browser."),
                ),
            }
        }
        ClientMsg::ArtnetProgram { ip, bind_index, change } => {
            sterklicht_output::nodes::program(ip, bind_index, &change)?;
            // Daarna opnieuw vragen, zodat de lijst de nieuwe stand toont.
            let targets = vec![ip];
            let tx = state.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let nodes = sterklicht_output::nodes::discover(
                    &targets,
                    std::time::Duration::from_millis(1500),
                )
                .unwrap_or_default();
                let msg = ServerMsg::ArtnetNodes {
                    searching: false,
                    nodes,
                    error: None,
                    message: Some(
                        tr!("Instellingen naar {ip} gestuurd." => "Settings sent to {ip}."),
                    ),
                };
                let _ = tx.send(to_json(&msg));
            });
            ServerMsg::ArtnetNodes {
                searching: true,
                nodes: Vec::new(),
                error: None,
                message: None,
            }
        }
        ClientMsg::LibraryUpdate => {
            if !state.library.start() {
                return Err(tr(
                    "de bibliotheek wordt al bijgewerkt",
                    "the library is already being updated",
                )
                .into());
            }
            let (lib, tx) = (state.library.clone(), state.tx.clone());
            std::thread::spawn(move || {
                let result =
                    library::download().and_then(|zip| lib.install_zip(&zip, &library::today()));
                let _ = tx.send(to_json(&ServerMsg::Library(lib.finish(result))));
            });
            ServerMsg::Library(state.library.info())
        }
        ClientMsg::UpdateCheck => {
            if !state.update.start(tr("Zoeken naar updates…", "Checking for updates…")) {
                return Err(
                    tr("er wordt al naar updates gezocht", "already checking for updates").into()
                );
            }
            let (up, tx) = (state.update.clone(), state.tx.clone());
            std::thread::spawn(move || {
                up.check(false);
                let _ = tx.send(to_json(&ServerMsg::Update(up.info())));
            });
            ServerMsg::Update(state.update.info())
        }
        ClientMsg::UpdateInstall => {
            if !state.update.start(tr("Downloaden…", "Downloading…")) {
                return Err(
                    tr("er is al een update bezig", "an update is already in progress").into()
                );
            }
            let (up, tx, quit) = (state.update.clone(), state.tx.clone(), state.quit.clone());
            let reserve = state.reserve.clone();
            std::thread::spawn(move || {
                let send = |i| {
                    let _ = tx.send(to_json(&ServerMsg::Update(i)));
                };
                let must_quit = up.install(&send);
                send(up.info());
                if must_quit {
                    reserve.plan_quit();
                    // Even wachten zodat de schermen de melding nog zien.
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    quit.notify_one();
                }
            });
            ServerMsg::Update(state.update.info())
        }
        ClientMsg::UpdateUsb => {
            if crate::update::os_version().is_none() {
                return Err(tr(
                    "dit kan alleen op Sterklicht OS",
                    "this is only possible on Sterklicht OS",
                )
                .into());
            }
            if !state.update.start(tr("USB-stick zoeken…", "Looking for USB stick…")) {
                return Err(
                    tr("er is al een update bezig", "an update is already in progress").into()
                );
            }
            let (up, tx) = (state.update.clone(), state.tx.clone());
            std::thread::spawn(move || {
                let send = |i| {
                    let _ = tx.send(to_json(&ServerMsg::Update(i)));
                };
                up.install_usb(&send);
                send(up.info());
            });
            ServerMsg::Update(state.update.info())
        }
        ClientMsg::UpdateBack => {
            // Zo loopt er nooit een update op de kopie waar we naar terug gaan.
            if !state
                .update
                .start(tr("Terug naar de vorige versie…", "Going back to the previous version…"))
            {
                return Err(tr(
                    "er is een update bezig; wacht tot die klaar is",
                    "an update is in progress; wait until it has finished",
                )
                .into());
            }
            let result = crate::update::go_back().and_then(|_| {
                state.show.save_now();
                state.reserve.plan_quit();
                crate::update::power(true)
            });
            state.update.stop();
            result?;
            ServerMsg::Update(state.update.info())
        }
        ClientMsg::OsnetGet => {
            let mut out = vec![osnet_msg(false, false, None)];
            // Tijdens zoeken of verbinden komt de stand vanzelf.
            if !state.wifi_busy.load(std::sync::atomic::Ordering::SeqCst) {
                out.push(wifi_msg());
            }
            return Ok(out);
        }
        ClientMsg::WifiScan => wifi_job(state, "scan", crate::wifi::scan)?,
        ClientMsg::WifiJoin { id, password, hidden } => {
            wifi_job(state, "join", move || crate::wifi::join(&id, password, hidden))?
        }
        ClientMsg::WifiForget { id } => {
            wifi_job(state, "forget", move || crate::wifi::forget(&id))?
        }
        ClientMsg::OsnetSet { mac, fixed } => {
            let state = state.clone();
            if state.osnet_busy.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Err(tr(
                    "het netwerk wordt al ingesteld",
                    "the network is already being set up",
                )
                .into());
            }
            std::thread::spawn(move || {
                let error = osnet_set(&state, &mac, fixed).err();
                state.osnet_busy.store(false, std::sync::atomic::Ordering::SeqCst);
                for m in [network_msg(&state), admin_msg(&state), osnet_msg(false, true, error)] {
                    let _ = state.tx.send(to_json(&m));
                }
            });
            osnet_msg(true, false, None)
        }
        ClientMsg::UpdateRestart => {
            state.update.restart()?;
            state.reserve.plan_quit();
            state.quit.notify_one();
            return Ok(Vec::new());
        }
        ClientMsg::Power { reboot } => {
            // Eerst bewaren: het uitzetten stopt Sterklicht van buitenaf.
            state.show.save_now();
            state.reserve.plan_quit();
            crate::update::power(reboot)?;
            return Ok(Vec::new());
        }
    };
    Ok(vec![one])
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    peer: Option<axum::Extension<Peer>>,
) -> impl IntoResponse {
    let device = peer.and_then(|p| p.0.device);
    ws.on_upgrade(move |socket| handle_socket(socket, state, device))
}

/// Mag alleen op de lichttafel zelf, niet vanaf een tablet.
fn console_only(msg: &ClientMsg) -> bool {
    matches!(
        msg,
        ClientMsg::PairApprove { .. }
            | ClientMsg::PairDeny { .. }
            | ClientMsg::PairRevoke { .. }
            | ClientMsg::OscPair { .. }
            | ClientMsg::OscRevoke { .. }
            | ClientMsg::PairAccess { .. }
            | ClientMsg::Remote { .. }
            | ClientMsg::Quit
            | ClientMsg::Language { .. }
            | ClientMsg::LibraryUpdate
            | ClientMsg::UpdateCheck
            | ClientMsg::UpdateInstall
            | ClientMsg::UpdateUsb
            | ClientMsg::UpdateBack
            | ClientMsg::OsnetGet
            | ClientMsg::OsnetSet { .. }
            | ClientMsg::WifiScan
            | ClientMsg::WifiJoin { .. }
            | ClientMsg::WifiForget { .. }
            | ClientMsg::UpdateRestart
            | ClientMsg::Power { .. }
            | ClientMsg::TimeSettings { .. }
            | ClientMsg::TimeInputs
            | ClientMsg::MusicSettings { .. }
            | ClientMsg::MusicInputs
            | ClientMsg::Reserve { .. }
            | ClientMsg::PhoneLight { .. }
            | ClientMsg::School { .. }
            | ClientMsg::ArtnetDiscover
            | ClientMsg::ArtnetProgram { .. }
            | ClientMsg::ArtnetWeb { .. }
            | ClientMsg::RdmDiscover
            | ClientMsg::RdmIdentify { .. }
            | ClientMsg::RdmIdentifyOff
            | ClientMsg::RdmSet { .. }
            | ClientMsg::RdmRefresh { .. }
    )
}

/// Mag een tablet met deze rechten dit doen? (Wat alleen op de lichttafel
/// mag, staat in `console_only`.)
fn tablet_allows(access: pairing::Access, msg: &ClientMsg) -> bool {
    use pairing::Access;
    match access {
        Access::Full => true,
        Access::View => false,
        Access::Scenes => match msg {
            ClientMsg::Show { cmd } => matches!(
                **cmd,
                ShowCmd::SceneTap { .. }
                    | ShowCmd::SceneMode { .. }
                    | ShowCmd::ScenesOff
                    | ShowCmd::Grandmaster { .. }
            ),
            _ => false,
        },
        Access::Play => match msg {
            ClientMsg::Show { cmd } => matches!(
                **cmd,
                ShowCmd::Go
                    | ShowCmd::Back
                    | ShowCmd::Pause
                    | ShowCmd::Goto { .. }
                    | ShowCmd::GoTo { .. }
                    | ShowCmd::SubLevel { .. }
                    | ShowCmd::SubGo { .. }
                    | ShowCmd::SubBack { .. }
                    | ShowCmd::SubGoto { .. }
                    | ShowCmd::SceneTap { .. }
                    | ShowCmd::SceneMode { .. }
                    | ShowCmd::ScenesOff
                    | ShowCmd::Grandmaster { .. }
                    | ShowCmd::Blackout { .. }
                    | ShowCmd::SmokeStop { .. }
                    | ShowCmd::SmokeBurst { .. }
                    | ShowCmd::BeatTap
                    | ShowCmd::MacroRun { .. }
                    | ShowCmd::MacroStop { .. }
            ),
            _ => false,
        },
    }
}

async fn handle_socket(socket: WebSocket, state: AppState, device: Option<pairing::Device>) {
    if let Some(d) = &device {
        state.pairing.connected(&d.id, true);
        let _ = state.tx.send(to_json(&pairing_msg(&state)));
    }
    serve_socket(socket, state.clone(), device.clone()).await;
    if let Some(d) = &device {
        state.pairing.connected(&d.id, false);
        let _ = state.tx.send(to_json(&pairing_msg(&state)));
    }
}

async fn serve_socket(socket: WebSocket, state: AppState, device: Option<pairing::Device>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();
    let mut revoked = state.revoked.subscribe();
    let my_id = device.as_ref().map(|d| d.id.clone());
    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::channel::<String>(16);

    let mut first =
        vec![
            to_json(&hello(&state)),
            to_json(&status_msg(&state)),
            to_json(&network_msg(&state)),
            to_json(&surface_msg(&state)),
            to_json(&deck_msg(&state).unwrap_or_else(|_| {
                ServerMsg::Deck(crate::deck::DeckInfo::new(&Default::default()))
            })),
            to_json(&crate::midicon::info_msg(&state.midicon)),
            to_json(&ServerMsg::ShowData(state.show.data())),
            to_json(&ServerMsg::Programmer(state.show.programmer())),
            to_json(&ServerMsg::Playback(state.show.playback())),
            to_json(&output_msg(&state)),
            to_json(&state.midi.msg()),
            to_json(&ServerMsg::Time(state.time.info())),
            to_json(&ServerMsg::Music(state.music.info())),
            to_json(&ServerMsg::Dmxout { values: state.show.dmx_out() }),
            to_json(&ServerMsg::Masters(state.show.masters())),
            to_json(&ServerMsg::Smoke(state.show.smoke())),
            to_json(&ServerMsg::Macros { running: state.show.macros() }),
            to_json(&welcome_msg(&state)),
            to_json(&ServerMsg::Library(state.library.info())),
            to_json(&ServerMsg::Update(state.update.info())),
            to_json(&osnet_msg(false, false, None)),
            to_json(&wifi_msg()),
            to_json(&ServerMsg::Rdm(state.rdm.info())),
            to_json(&ServerMsg::Reserve(state.reserve.info())),
            to_json(&pairing_msg(&state)),
            to_json(&ServerMsg::You {
                tablet: device.as_ref().map(|d| d.name.clone()),
                access: device.as_ref().map(|d| d.access),
            }),
        ];
    if state.is_phone() {
        first.push(to_json(&ServerMsg::Phone(crate::phone::info(&state))));
    }
    for m in first {
        if sender.send(Message::Text(m.into())).await.is_err() {
            return;
        }
    }

    let mut send_task = tokio::spawn(async move {
        loop {
            let text = tokio::select! {
                m = rx.recv() => match m {
                    Ok(t) => t,
                    // Te ver achter: stuur de volledige stand opnieuw.
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                m = direct_rx.recv() => match m { Some(t) => t, None => break },
                r = revoked.recv() => match r {
                    Ok(id) if Some(&id) == my_id.as_ref() => {
                        let _ = sender.send(Message::Close(None)).await;
                        break;
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
            };
            if sender.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    let recv_state = state.clone();
    let tablet = device.is_some();
    let access = device.as_ref().map_or(pairing::Access::Full, |d| d.access);
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            let Message::Text(text) = msg else { continue };
            let reply = match serde_json::from_str::<ClientMsg>(text.as_str()) {
                Ok(m) if tablet && console_only(&m) => Err(tr(
                    "Dit kan alleen op de lichttafel zelf.",
                    "This can only be done on the desk itself.",
                )
                .to_string()),
                Ok(m) if crate::school::locked(&recv_state) && !crate::school::allows(&m) => {
                    Err(crate::school::refused())
                }
                Ok(m) if !tablet_allows(access, &m) => Err(match access {
                    pairing::Access::View => {
                        tr("Deze tablet mag alleen meekijken.", "This tablet may only view.")
                            .to_string()
                    }
                    pairing::Access::Scenes => tr(
                        "Deze tablet mag alleen de scèneknoppen gebruiken.",
                        "This tablet may only use the scene buttons.",
                    )
                    .to_string(),
                    _ => tr("Deze tablet mag alleen afspelen.", "This tablet may only play back.")
                        .to_string(),
                }),
                Ok(m) => apply(&recv_state, m),
                Err(e) => Err(tr!("onbekend bericht: {e}" => "unknown message: {e}")),
            };
            match reply {
                Ok(out) => {
                    for m in out {
                        // Een preview is alleen voor het scherm dat erom vroeg.
                        if matches!(m, ServerMsg::Preview { .. }) {
                            let _ = direct_tx.send(to_json(&m)).await;
                        } else {
                            let _ = recv_state.tx.send(to_json(&m));
                        }
                    }
                }
                Err(message) => {
                    let _ = direct_tx.send(to_json(&ServerMsg::Error { message })).await;
                }
            }
        }
    });

    tokio::select! {
        _ = &mut send_task => recv_task.abort(),
        _ = &mut recv_task => send_task.abort(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::RwLock;
    use sterklicht_core::DmxState;

    #[test]
    fn tabletrechten() {
        use pairing::Access;
        let m = |t: &str| serde_json::from_str::<ClientMsg>(t).unwrap();
        let go = m(r#"{"type":"show","cmd":{"op":"go"}}"#);
        let fader = m(r#"{"type":"show","cmd":{"op":"sub_level","id":1,"level":100}}"#);
        let prog = m(r#"{"type":"show","cmd":{"op":"command","text":"1 @ vol"}}"#);
        let rec = m(r#"{"type":"show","cmd":{"op":"record","number":null,"mode":"track"}}"#);
        for x in [&go, &fader, &prog, &rec] {
            assert!(tablet_allows(Access::Full, x));
            assert!(!tablet_allows(Access::View, x));
        }
        assert!(tablet_allows(Access::Play, &go) && tablet_allows(Access::Play, &fader));
        assert!(!tablet_allows(Access::Play, &prog) && !tablet_allows(Access::Play, &rec));
        assert!(!tablet_allows(Access::Play, &m(r#"{"type":"clear"}"#)));
        // Alleen scènes: de knoppen wel, een losse fader of GO niet.
        let tap = m(r#"{"type":"show","cmd":{"op":"scene_tap","sub":1}}"#);
        let store = m(r#"{"type":"show","cmd":{"op":"scenes_store","scenes":{"buttons":[]}}}"#);
        assert!(tablet_allows(Access::Scenes, &tap) && tablet_allows(Access::Play, &tap));
        for x in [&go, &fader, &prog, &store] {
            assert!(!tablet_allows(Access::Scenes, x));
        }
        assert!(!tablet_allows(Access::Play, &store));
        // Oude instellingen zonder rechten: alles.
        let d: pairing::Device =
            serde_json::from_str(r#"{"id":"a","name":"T","token":"x","added":""}"#).unwrap();
        assert_eq!(d.access, Access::Full);
        assert!(!serde_json::to_string(&d).unwrap().contains("access"));
    }

    fn state_with_path(path: Option<PathBuf>) -> AppState {
        let net = NetworkControl {
            outputs: Arc::new(Mutex::new(None)),
            settings: Arc::new(Mutex::new(Settings::default())),
            settings_path: path,
            warnings: Arc::new(Mutex::new(vec![])),
            changing: Arc::default(),
        };
        AppState::new(
            Arc::new(RwLock::new(DmxState::new(2))),
            Arc::new(Mutex::new(vec![])),
            net,
            Arc::new(Mutex::new(SurfaceInfo::new())),
            ShowControl::new(sterklicht_show::Show::default(), None, 2),
        )
    }

    fn state() -> AppState {
        state_with_path(None)
    }

    /// De telefoon opent de uitgangen opnieuw terwijl iemand nodes kiest: de
    /// nieuwe keuze blijft staan.
    #[test]
    fn opnieuw_openen_zet_geen_oude_nodes_terug() {
        let s = state();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reopening = {
            let (s, stop) = (s.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    reopen_network(&s);
                }
            })
        };
        let mut lost = 0;
        for i in 0..200u8 {
            let ip = std::net::Ipv4Addr::new(127, 0, 1, i);
            let new = NetworkSettings { interface: Some(ip), ..Default::default() };
            apply_network(&s, new).unwrap();
            std::thread::sleep(std::time::Duration::from_micros(300));
            lost += (s.settings().network.interface != Some(ip)) as u32;
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        reopening.join().unwrap();
        assert_eq!(lost, 0);
    }

    #[tokio::test]
    async fn profiel_en_lichtplan_opslaan() {
        let s = state();
        let plan = || plan_download(State(s.clone()));
        let kind = |key: &str, zip: bool| {
            let q = TypeQuery { key: key.into(), zip };
            gdtf_download(State(s.clone()), axum::extract::Query(q))
        };
        // Zonder lampen valt er niets op te slaan.
        assert_eq!(plan().await.unwrap_err().0, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(
            kind("bestaat/niet", false).await.unwrap_err().0,
            axum::http::StatusCode::NOT_FOUND
        );
        let key = {
            let mut core = s.show.lock();
            core.show = crate::demoshow::build(&|k| {
                sterklicht_show::library::Library::bundled().fixture(k)
            })
            .unwrap();
            core.show.name = "Première 1".into();
            core.show.patch.fixtures[0].type_key.clone()
        };
        let read = |r: axum::response::Response| async {
            let name = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap().to_string();
            (name, axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap())
        };
        let (name, data) = read(plan().await.unwrap()).await;
        assert_eq!(
            name,
            "attachment; filename=\"Premi_re 1.mvr\"; filename*=UTF-8''Premi%C3%A8re%201.mvr"
        );
        sterklicht_show::mvr::parse(&data).unwrap();
        for (zip, end) in [(false, ".gdtf\""), (true, ".zip\"")] {
            let (name, data) = read(kind(&key, zip).await.unwrap()).await;
            assert!(name.contains(end), "{name}");
            sterklicht_show::gdtf::parse(&data).unwrap();
        }
    }

    #[test]
    fn netwerkinstellingen_worden_toegepast_en_bewaard() {
        let dir = std::env::temp_dir().join(format!("sterklicht-web-{}", std::process::id()));
        let path = dir.join("instellingen.json");
        let s = state_with_path(Some(path.clone()));
        let msg: ClientMsg = serde_json::from_str(
            r#"{"type":"network","settings":{"interface":null,"artnet":true,"artnet_nodes":[{"ip":"127.0.0.1"},{"ip":"127.0.0.2","universes":[2]}],"sacn":false,"sacn_target":null}}"#,
        )
        .unwrap();
        let reply = to_json(&apply(&s, msg).unwrap()[0]);
        assert!(reply.contains(r#"{"ip":"127.0.0.2","universes":[2]}"#), "{reply}");
        let pending = s.net.outputs.lock().unwrap().take().expect("nieuwe uitgangen klaargezet");
        assert_eq!(pending.len(), 2);
        assert_eq!(pending[0].name(), "Art-Net naar 127.0.0.1");
        assert_eq!(pending[1].name(), "Art-Net naar 127.0.0.2");
        assert_eq!(settings::load(&path).network.artnet_nodes.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn berichten_worden_gelezen() {
        let m: ClientMsg =
            serde_json::from_str(r#"{"type":"set","universe":1,"channel":5,"value":200}"#).unwrap();
        assert_eq!(m, ClientMsg::Set { universe: 1, channel: 5, value: 200 });
        let m: ClientMsg = serde_json::from_str(r#"{"type":"clear"}"#).unwrap();
        assert_eq!(m, ClientMsg::Clear);
        assert!(serde_json::from_str::<ClientMsg>(
            r#"{"type":"set","universe":1,"channel":5,"value":300}"#
        )
        .is_err());
    }

    #[test]
    fn set_en_clear_wijzigen_de_dmx() {
        let s = state();
        apply(&s, ClientMsg::Set { universe: 2, channel: 10, value: 77 }).unwrap();
        assert_eq!(s.dmx.read().unwrap().universe(2).unwrap().get(10), Ok(77));
        apply(&s, ClientMsg::Clear).unwrap();
        assert_eq!(s.dmx.read().unwrap().universe(2).unwrap().get(10), Ok(0));
    }

    #[test]
    fn ongeldige_invoer_geeft_een_nette_fout() {
        let s = state();
        let e = apply(&s, ClientMsg::Set { universe: 3, channel: 1, value: 1 }).unwrap_err();
        assert_eq!(e, "universe 3 bestaat niet");
        let e = apply(&s, ClientMsg::Set { universe: 1, channel: 0, value: 1 }).unwrap_err();
        assert_eq!(e, "kanaal 0 bestaat niet (1 t/m 512)");
    }

    #[test]
    fn bank_verplaatsen_vanaf_het_scherm() {
        let s = state();
        let m: ClientMsg =
            serde_json::from_str(r#"{"type":"bank","universe":2,"first_channel":12}"#).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&to_json(&apply(&s, m).unwrap()[0])).unwrap();
        assert_eq!(v["type"], "surface");
        assert_eq!(v["universe"], 2);
        assert_eq!(v["first_channel"], 9);
        assert_eq!(v["name"], serde_json::Value::Null);
        let e = apply(&s, ClientMsg::Bank { universe: 5, first_channel: 1 }).unwrap_err();
        assert_eq!(e, "universe 5 bestaat niet");
    }

    #[test]
    fn showcommando_via_de_websocket() {
        let s = state();
        let m: ClientMsg = serde_json::from_str(
            r#"{"type":"show","cmd":{"op":"patch_add","count":2,"fixture":{"number":1,"type_key":"sterklicht/rgb","mode":"3-kanaals","universe":1,"address":1}}}"#,
        )
        .unwrap();
        let out: Vec<String> = apply(&s, m).unwrap().iter().map(to_json).collect();
        assert!(out[0].starts_with(r#"{"type":"showdata""#), "{}", out[0]);
        assert!(out[0].contains(r#""type_name":"LED RGB""#));
        let m: ClientMsg =
            serde_json::from_str(r#"{"type":"show","cmd":{"op":"command","text":"1 @ 5"}}"#)
                .unwrap();
        let out: Vec<String> = apply(&s, m).unwrap().iter().map(to_json).collect();
        assert_eq!(out.len(), 1);
        assert!(out[0].contains(r#""message":"1 op 5%""#), "{}", out[0]);
        let m: ClientMsg = serde_json::from_str(r#"{"type":"show","cmd":{"op":"go"}}"#).unwrap();
        assert_eq!(apply(&s, m).unwrap_err(), "de cuelijst is nog leeg");
    }

    #[test]
    fn profiel_uit_de_bibliotheek_toevoegen() {
        let st = state();
        let key = "uking/b117-par-can-4in1-rgbw-18-leds";
        let m: ClientMsg =
            serde_json::from_str(&format!(r#"{{"type":"library_add","key":"{key}"}}"#)).unwrap();
        apply(&st, m).unwrap();
        let t = st.show.lock().show.patch.kind(key).cloned().unwrap();
        assert_eq!(t.manufacturer, "U`King");
        assert_eq!(t.modes.iter().map(|m| m.footprint()).collect::<Vec<_>>(), [8, 4]);
        let bad: ClientMsg = serde_json::from_str(r#"{"type":"library_add","key":"x/y"}"#).unwrap();
        assert!(apply(&st, bad).unwrap_err().contains("niet in de bibliotheek"));
        // Een scherm kan geen kant-en-klaar profiel als showcommando sturen.
        let sneaky = r#"{"type":"show","cmd":{"op":"add_library_type","fixture_type":{}}}"#;
        assert!(serde_json::from_str::<ClientMsg>(sneaky).is_err());
    }

    #[test]
    fn telefoon_stuurt_pas_als_je_dat_aanzet() {
        use sterklicht_core::Sending;
        let msg = |on| ClientMsg::PhoneLight { on };
        assert!(apply(&state(), msg(true)).is_err(), "een gewone lichttafel heeft dit niet");
        let s = state().with_phone();
        let ServerMsg::Phone(i) = apply(&s, msg(false)).unwrap().remove(0) else { panic!() };
        assert!(!i.sending && i.pc.is_none());
        assert_eq!(s.reserve().gate().get(), Sending::Nothing);
        apply(&s, msg(true)).unwrap();
        assert_eq!(s.reserve().gate().get(), Sending::All);
        assert!(console_only(&msg(true)), "een tablet mag dit niet");
    }

    #[test]
    fn schoolstand_met_pincode() {
        use crate::school::{allows, locked, resume};
        use sterklicht_core::Sending;
        let m = |t: &str| serde_json::from_str::<ClientMsg>(t).unwrap();
        let school = |t: &str| m(&format!(r#"{{"type":"school","cmd":{t}}}"#));
        let dir = std::env::temp_dir().join(format!("sterklicht-school-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("instellingen.json");
        let file = dir.join("schoolstand.json");
        let on = || school(r#"{"op":"on","pin":"2468"}"#);
        assert!(apply(&state(), on()).is_err(), "een gewone lichttafel heeft dit niet");
        let s = state_with_path(Some(path.clone())).with_phone();
        assert!(apply(&s, on()).unwrap_err().contains("scèneknoppen"));
        {
            let mut core = s.show.lock();
            core.show = crate::demoshow::build(&|k| {
                sterklicht_show::library::Library::bundled().fixture(k)
            })
            .unwrap();
        }
        let sub = s.show.lock().show.submasters.list.iter().find(|x| x.group.is_none()).unwrap().id;
        let store = format!(
            r#"{{"type":"show","cmd":{{"op":"scenes_store","scenes":{{"buttons":[{{"sub":{sub}}}]}}}}}}"#
        );
        apply(&s, m(&store)).unwrap();
        assert!(apply(&s, school(r#"{"op":"on","pin":"12a4"}"#)).is_err());
        assert!(!locked(&s) && !file.exists());
        let out = apply(&s, on()).unwrap();
        assert!(!to_json(out.last().unwrap()).contains("2468"), "de pincode gaat niet mee");
        assert!(file.exists() && !locked(&s));
        apply(&s, school(r#"{"op":"home","on":true}"#)).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains(r#""home":true"#));

        // Naar de knoppen: op slot, en het licht gaat vanzelf aan.
        apply(&s, school(r#"{"op":"lock"}"#)).unwrap();
        assert!(locked(&s));
        assert_eq!(s.reserve().gate().get(), Sending::All);
        let tap = m(&format!(r#"{{"type":"show","cmd":{{"op":"scene_tap","sub":{sub}}}}}"#));
        assert!(allows(&tap));
        for no in [
            r#"{"type":"show","cmd":{"op":"new_show"}}"#,
            r#"{"type":"phone_light","on":false}"#,
            r#"{"type":"school","cmd":{"op":"off"}}"#,
            r#"{"type":"school","cmd":{"op":"on","pin":"1111"}}"#,
        ] {
            assert!(!allows(&m(no)), "{no}");
        }
        apply(&s, tap).unwrap();

        // Vijf keer mis: ook de goede code moet dan even wachten.
        for _ in 0..5 {
            assert!(apply(&s, school(r#"{"op":"unlock","pin":"0000"}"#)).is_err());
        }
        let right = || school(r#"{"op":"unlock","pin":"2468"}"#);
        assert!(apply(&s, right()).unwrap_err().contains("seconden"));

        // Koppelen met een pc wist de schoolstand niet, en een herstart ook niet.
        assert_eq!(settings::load(&path).phone.school.unwrap().pin, "2468");
        std::fs::write(
            &file,
            format!(r#"{{"scenes":{{"single":true,"on":[{sub}],"grandmaster":40000}}}}"#),
        )
        .unwrap();
        let again = state_with_path(Some(path.clone())).with_phone();
        *again.net.settings.lock().unwrap() = settings::load(&path);
        again.show.lock().show = s.show.lock().show.clone();
        resume(&again.show, Some(&path));
        assert!(locked(&again), "na een herstart op slot");
        assert_eq!(again.show.scene_memory().on, [sub]);
        assert_eq!(again.show.scene_memory().grandmaster, 40000);
        std::fs::write(&file, "kapot").unwrap();
        resume(&again.show, Some(&path));

        apply(&again, right()).unwrap();
        assert!(!locked(&again));
        apply(&again, school(r#"{"op":"off"}"#)).unwrap();
        assert!(!file.exists() && settings::load(&path).phone.school.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn welkomstscherm_sluit_na_een_keuze() {
        let s = state().with_welcome();
        let ServerMsg::Welcome(w) = welcome_msg(&s) else { panic!() };
        assert!(w.pending);
        assert!(apply(&s, ClientMsg::Welcome { choice: "iets".into() }).is_err());
        let out = apply(&s, ClientMsg::Welcome { choice: "new".into() }).unwrap();
        assert!(matches!(out.last(), Some(ServerMsg::Welcome(w)) if !w.pending));
        assert!(matches!(out.first(), Some(ServerMsg::ShowData(_))));
    }

    #[test]
    fn aantal_universes_instellen() {
        let dmx = Arc::new(RwLock::new(DmxState::new(2)));
        let mut s = state();
        s.dmx = dmx.clone();
        s.show = s.show.clone().with_dmx(dmx.clone());
        let set = |n: u16| {
            let settings = NetworkSettings { universes: n, ..Default::default() };
            apply(&s, ClientMsg::Network { settings })
        };
        assert!(to_json(&set(16).unwrap()[0]).contains(r#""universes":16"#));
        assert_eq!(dmx.read().unwrap().len(), 16);
        assert!(set(17).is_err() && set(0).is_err());
        // Een show met lampen op universe 5 past altijd; minder kan dan niet.
        assert!(set(2).is_ok());
        let mut show = sterklicht_show::Show::default();
        let lamp = r#"{"number":1,"type_key":"generic/dimmer","mode":"1-kanaals","universe":5,"address":1}"#;
        show.patch.fixtures.push(serde_json::from_str(lamp).unwrap());
        s.show.apply(ShowCmd::OpenShow { text: show.to_json() }).unwrap();
        assert_eq!((s.show.universes(), dmx.read().unwrap().len()), (5, 5));
        assert!(set(4).unwrap_err().contains("universe 5"));
        assert!(set(6).is_ok());
        s.show.apply(ShowCmd::NewShow).unwrap();
        assert!(set(2).is_ok());
    }

    #[test]
    fn hello_bevat_alle_universes() {
        let s = state();
        let json = to_json(&hello(&s));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["type"], "hello");
        assert_eq!(v["universes"], 2);
        assert_eq!(v["values"].as_array().unwrap().len(), 2);
        assert_eq!(v["values"][0].as_array().unwrap().len(), 512);
    }
}
