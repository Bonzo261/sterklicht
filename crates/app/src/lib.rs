//! Sterklicht: lichttafel voor kleinschalig theater.
//!
//! Stuurt DMX via Art-Net en/of sACN, toont de bedienpagina (patch,
//! programmer, cuelijst en losse kanalen) en koppelt een Behringer BCF2000.
//!
//! Twee manieren om te starten: `sterklicht` (de bedienpagina in de browser,
//! ook voor zonder scherm) en `sterklicht-desktop` (een eigen programmavenster).
//! Beide gebruiken [`start`].

mod actions;
mod deck;
mod demoshow;
mod library;
pub mod macros;
mod mdns;
mod midi;
mod midicon;
mod music;
mod network;
mod oscapp;
mod osnet;
mod pairing;
mod phone;
mod rdm;
mod reserve;
mod school;
mod settings;
mod show;
mod smoke;
mod surface;
mod testshow;
mod timecode;
#[cfg(test)]
mod translations;
pub mod update;
mod web;
mod wifi;

#[cfg(test)]
mod soak;

pub use settings::{choose_language, load_language};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use sterklicht_lang::tr;

use clap::Parser;
use settings::NetworkSettings;
use sterklicht_core::{DmxState, OutputEngine, DEFAULT_FPS};

/// Sterklicht lichttafel
///
/// De netwerkinstellingen kies je op de bedienpagina onder "Netwerk"; ze
/// worden bewaard. De opties hieronder gelden alleen voor deze keer.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Args {
    /// Aantal DMX-universes (anders de instelling in Beheer)
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=64))]
    pub universes: Option<u16>,

    /// Art-Net naar dit adres: het IP van je node, of een broadcast-adres
    /// (meerdere nodes: met komma's ertussen)
    #[arg(long, value_name = "IP", value_delimiter = ',')]
    pub artnet: Vec<Ipv4Addr>,

    /// Geen Art-Net versturen
    #[arg(long)]
    pub no_artnet: bool,

    /// Ook sACN (E1.31) versturen, via multicast
    #[arg(long)]
    pub sacn: bool,

    /// sACN direct naar één node sturen in plaats van multicast
    #[arg(long, value_name = "IP")]
    pub sacn_unicast: Option<Ipv4Addr>,

    /// IP-adres van de netwerkkaart die naar de nodes gaat
    #[arg(long, value_name = "IP")]
    pub interface: Option<Ipv4Addr>,

    /// Verversingen per seconde
    #[arg(long, default_value_t = DEFAULT_FPS)]
    pub fps: u32,

    /// Poort van de bedienpagina
    #[arg(long, default_value_t = 8080)]
    pub port: u16,

    /// Poort voor de verbinding tussen hoofdcomputer en reservecomputer (op beide gelijk)
    #[arg(long, default_value_t = 8088)]
    pub reserve_port: u16,

    /// Bedienpagina ook bereikbaar maken voor andere apparaten in het netwerk
    #[arg(long)]
    pub network: bool,

    /// Browser niet automatisch openen
    #[arg(long)]
    pub no_browser: bool,

    /// Niet zoeken naar een BCF2000
    #[arg(long)]
    pub no_bcf2000: bool,

    /// Niet zoeken naar een Stream Deck
    #[arg(long)]
    pub no_streamdeck: bool,

    /// Niet zoeken naar een Elation MIDIcon
    #[arg(long)]
    pub no_midicon: bool,

    /// Als telefoon-app: alleen afspelen, en pas licht sturen als je dat
    /// aanzet. De Android-app gebruikt dit; hier om te kunnen proberen.
    #[arg(long, hide = true)]
    pub phone: bool,
}

impl Args {
    /// Opties van de opdrachtregel gaan voor de bewaarde instellingen.
    fn apply_to(&self, s: &mut NetworkSettings) {
        if let Some(n) = self.universes {
            s.universes = n;
        }
        if let Some(ip) = self.interface {
            s.interface = Some(ip);
        }
        if !self.artnet.is_empty() {
            s.artnet = true;
            s.artnet_nodes = self.artnet.iter().map(|ip| (*ip).into()).collect();
        }
        if self.no_artnet {
            s.artnet = false;
        }
        if self.sacn {
            s.sacn = true;
        }
        if let Some(ip) = self.sacn_unicast {
            s.sacn = true;
            s.sacn_target = Some(ip);
        }
    }
}

/// Draait er al een Sterklicht op deze poort?
pub fn sterklicht_running(port: u16) -> bool {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    if s.write_all(b"GET /sterklicht HTTP/1.0\r\nHost: localhost\r\n\r\n").is_err() {
        return false;
    }
    let mut text = String::new();
    let _ = s.take(4096).read_to_string(&mut text);
    text.contains(web::ALIVE)
}

/// Wacht tot Sterklicht moet stoppen: Ctrl+C, het venster sluiten, Windows
/// afsluiten/afmelden, of de knop "Sterklicht afsluiten".
pub async fn stop_signal(quit: Arc<tokio::sync::Notify>) {
    #[cfg(windows)]
    {
        use tokio::signal::windows;
        let mut close = windows::ctrl_close().ok();
        let mut shutdown = windows::ctrl_shutdown().ok();
        let mut logoff = windows::ctrl_logoff().ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = quit.notified() => {}
            _ = async { match close.as_mut() { Some(s) => { s.recv().await; } None => std::future::pending::<()>().await } } => {}
            _ = async { match shutdown.as_mut() { Some(s) => { s.recv().await; } None => std::future::pending::<()>().await } } => {}
            _ = async { match logoff.as_mut() { Some(s) => { s.recv().await; } None => std::future::pending::<()>().await } } => {}
        }
    }
    #[cfg(not(windows))]
    {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = quit.notified() => {}
        }
    }
}

/// Een draaiende Sterklicht: DMX, show, bediening en webserver.
pub struct Running {
    /// Adres van de bedienpagina op deze computer.
    pub url: String,
    quit: Arc<tokio::sync::Notify>,
    bye: tokio::sync::broadcast::Sender<String>,
    show_control: show::ShowControl,
    engine: OutputEngine,
    reserve: reserve::ReserveCtl,
    server: tokio::task::JoinHandle<()>,
    state: web::AppState,
    mdns: Option<mdns::Announcer>,
}

impl Running {
    /// Wordt gewekt bij de knop "Sterklicht afsluiten" (Beheer).
    pub fn quit_handle(&self) -> Arc<tokio::sync::Notify> {
        self.quit.clone()
    }

    /// De telefoon zit op een ander netwerk: de uitgangen opnieuw openen.
    pub fn network_changed(&self) {
        web::reopen_network(&self.state);
    }

    /// Netjes stoppen: schermen laten weten dat Sterklicht stopt, show
    /// bewaren, DMX stoppen. Wacht niet op open browserverbindingen.
    pub async fn shutdown(mut self) {
        log::info!("Stoppen...");
        let _ = self.bye.send(web::to_json(&web::ServerMsg::Bye));
        tokio::time::sleep(Duration::from_millis(200)).await;
        // Eerst de andere computer: heeft die het gehoord, dan pas stoppen.
        self.reserve.quit();
        self.show_control.save_now();
        self.engine.stop();
        self.server.abort();
        if let Some(m) = self.mdns.take() {
            m.stop();
        }
    }
}

/// Start alles. Moet binnen een Tokio-runtime draaien. Geeft een melding
/// voor de gebruiker als het niet lukt (bijv. de poort is bezet).
pub async fn start(args: &Args) -> Result<Running, String> {
    let settings_path0 = settings::default_path();
    let early = settings_path0.as_deref().map(settings::load).unwrap_or_default();
    early.language.activate();
    let remote = !args.phone && (args.network || early.remote);
    let host = if remote { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    // Eerst de poort, pas daarna DMX: zo stuurt een mislukte start nooit licht.
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((host, args.port)))
        .await
        .map_err(|e| {
            tr!(
                "Poort {} is bezet door een ander programma ({e}). Sluit dat programma, of start Sterklicht met bijv. --port 8090." => "Port {} is in use by another program ({e}). Close that program, or start Sterklicht with e.g. --port 8090.",
                args.port
            )
        })?;

    let settings_path = settings_path0;
    let mut saved = settings_path.as_deref().map(settings::load).unwrap_or_default();
    if let Some(p) = &settings_path {
        log::info!("Instellingen: {}", p.display());
        if let Some(dir) = p.parent() {
            sterklicht_output::umx2::set_firmware_dir(dir.join("firmware"));
        }
    }
    args.apply_to(&mut saved.network);
    let mut plan = network::plan(&saved.network, &network::list_interfaces());
    let state = Arc::new(RwLock::new(DmxState::new(saved.network.universes)));
    let (saved_interface, plan_bind) = (saved.network.interface, plan.bind);
    let outputs = network::build_outputs(&mut plan, saved.reserve.sacn_priority());
    // Met een reservecomputer pas sturen als duidelijk is wie het licht heeft.
    let (reserve, reserve_events) = reserve::ReserveCtl::new(&saved.reserve);
    if args.phone {
        // De pc stuurt misschien ook nog: wachten tot iemand het licht aanzet.
        reserve.gate().set(sterklicht_core::Sending::Nothing);
    }
    for o in &outputs {
        log::info!("Uitgang: {}", o.name());
    }
    let show_path = show::default_path();
    let (loaded, show_warning) = show::load(show_path.as_ref());
    if let Some(p) = &show_path {
        log::info!("Show: {} ({})", loaded.name, p.display());
    }
    if let Some(w) = &show_warning {
        log::warn!("{w}");
    }
    let show_control =
        show::ShowControl::new(loaded, show_path, saved.network.universes).with_dmx(state.clone());
    {
        let core = show_control.lock();
        show_control.backup(&core.show, "bij-start");
    }
    if args.phone && saved.phone.school.is_some() {
        // Op een school moet het licht vanzelf terugkomen, ook na stroomuitval.
        school::resume(&show_control, settings_path.as_deref());
        reserve.gate().set(sterklicht_core::Sending::All);
    }
    let renderer: Arc<dyn sterklicht_core::Renderer> = Arc::new(show_control.renderer());
    let engine =
        OutputEngine::start_gated(state.clone(), outputs, args.fps, Some(renderer), reserve.gate());
    log::info!(
        "{} universe(s), {} frames per seconde",
        show_control.universes(),
        args.fps.clamp(1, 60)
    );

    if remote && !args.network {
        log::info!("Tablet-toegang staat aan (Beheer)");
    }
    let url = format!("http://localhost:{}", args.port);
    log::info!("Bedienpagina: {url}");
    if remote {
        log::info!("Ook bereikbaar via het IP-adres van deze computer, poort {}", args.port);
    }
    let mdns = if remote {
        match mdns::Announcer::start(args.port) {
            Ok(a) => {
                log::info!("Tablet: {}", mdns::url(args.port));
                Some(a)
            }
            Err(e) => {
                log::warn!("{e}; de tablet kan wel via het IP-adres");
                None
            }
        }
    } else {
        None
    };

    let deck_info = Arc::new(std::sync::Mutex::new(deck::DeckInfo::new(&saved.streamdeck)));
    let mc_state = Arc::new(std::sync::Mutex::new(midicon::McState::new(&saved.midicon)));
    let mc_port: sterklicht_control::SharedPort = Arc::new(RwLock::new(saved.midicon.port.clone()));
    let saved_midi = saved.bcf2000_midi;
    let surface_info = Arc::new(std::sync::Mutex::new(surface::SurfaceInfo {
        custom: saved.bcf2000.clone(),
        midi: saved.bcf2000_midi,
        ..surface::SurfaceInfo::new()
    }));
    let mut app_state = web::AppState::new(
        state.clone(),
        engine.status_handle(),
        web::NetworkControl {
            outputs: engine.outputs_handle(),
            settings: Arc::new(std::sync::Mutex::new(saved)),
            settings_path,
            warnings: Arc::new(std::sync::Mutex::new(
                plan.warnings.into_iter().chain(show_warning).collect(),
            )),
            changing: Default::default(),
        },
        surface_info.clone(),
        show_control.clone(),
    )
    .with_server(args.port, remote)
    .with_deck(deck_info.clone())
    .with_midicon(mc_state.clone(), mc_port.clone())
    .with_reserve(reserve.clone());
    app_state = if args.phone { app_state.with_phone() } else { app_state.with_welcome() };
    // Vóór de panelen en triggers: loopt deze computer mee, dan doen die niets.
    if args.phone {
        school::watch(app_state.clone());
    } else {
        reserve::spawn(app_state.clone(), reserve_events, args.reserve_port);
    }
    if args.no_bcf2000 || args.phone {
        log::info!("BCF2000 uitgeschakeld (--no-bcf2000)");
    } else {
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let map = saved_midi.to_map().unwrap_or_else(|e| {
            log::warn!("BCF2000-indeling klopt niet ({e}); fabrieksindeling gebruikt");
            Default::default()
        });
        let map = std::sync::Arc::new(std::sync::RwLock::new(map));
        let device = sterklicht_control::start_bcf2000(map.clone(), events_tx);
        app_state = app_state.with_bcf2000(device.clone(), map);
        let link = surface::Link::new(state.clone(), surface_info, show_control.clone());
        surface::spawn(link, events_rx, device, app_state.sender());
        log::info!("Zoeken naar een BCF2000 (USB-MIDI)...");
    }
    if args.no_streamdeck || args.phone {
        log::info!("Stream Deck uitgeschakeld (--no-streamdeck)");
    } else {
        let (deck_tx, deck_rx) = std::sync::mpsc::channel();
        let cmds = sterklicht_control::start_streamdeck(deck_tx);
        deck::spawn(show_control.clone(), deck_info, deck_rx, cmds, app_state.sender());
        log::info!("Zoeken naar een Stream Deck (USB)...");
    }
    if args.no_midicon || args.phone {
        log::info!("MIDIcon uitgeschakeld (--no-midicon)");
    } else {
        let (mc_tx, mc_rx) = std::sync::mpsc::channel();
        let device = sterklicht_control::start_midicon(mc_port.clone(), mc_tx);
        let link = midicon::McLink::new(show_control.clone(), mc_state);
        midicon::spawn(link, mc_rx, device, app_state.sender());
        log::info!("Zoeken naar een MIDIcon (USB-MIDI)...");
    }
    let (midi_tx, midi_rx) = std::sync::mpsc::channel();
    // De BCF2000 en de MIDIcon hebben hun eigen driver.
    let skip = app_state.midi_skip();
    if let Ok(mut s) = skip.write() {
        if !args.no_bcf2000 {
            s.push("BCF2000".to_string());
        }
        if !args.no_midicon {
            s.push(sterklicht_control::midicon::wanted_port(
                &mc_port.read().map(|p| p.clone()).unwrap_or_default(),
            ));
        }
    }
    if !args.phone {
        sterklicht_control::start_midi_inputs(skip, midi_tx);
    }
    midi::spawn(app_state.midi(), app_state.time(), midi_rx, app_state.sender());
    timecode::spawn(app_state.time(), app_state.sender());
    music::spawn(app_state.music(), app_state.time(), app_state.sender());
    let quit = app_state.quit_handle();
    // Linux: uitzetten of een update stopt Sterklicht met SIGTERM; dan net
    // zo netjes afsluiten als met de knop (show bewaren).
    #[cfg(unix)]
    {
        let quit = quit.clone();
        let reserve = reserve.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            if let Ok(mut term) = signal(SignalKind::terminate()) {
                term.recv().await;
                log::info!("Gevraagd om te stoppen (SIGTERM)");
                reserve.terminate();
                quit.notify_one();
            }
        });
    }
    let present = saved_interface.is_none() || plan_bind.is_some();
    web::watch_interface(app_state.clone(), present);
    let bye = app_state.sender();
    let app = web::router(app_state.clone());
    let server = tokio::spawn(async move {
        if let Err(e) =
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await
        {
            log::error!("Webserver gestopt: {e}");
        }
    });
    Ok(Running { url, quit, bye, show_control, engine, reserve, server, state: app_state, mdns })
}
