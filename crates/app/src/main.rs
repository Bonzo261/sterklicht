//! Sterklicht: lichttafel voor kleinschalig theater.
//!
//! Stuurt DMX via Art-Net en/of sACN, toont de bedienpagina in de browser
//! (patch, programmer, cuelijst en losse kanalen) en koppelt een Behringer
//! BCF2000.

mod actions;
mod midi;
mod network;
mod settings;
mod show;
mod surface;
mod web;

#[cfg(test)]
mod soak;

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use clap::Parser;
use settings::NetworkSettings;
use sterklicht_core::{DmxState, OutputEngine, DEFAULT_FPS};

/// Sterklicht lichttafel
///
/// De netwerkinstellingen kies je op de bedienpagina onder "Netwerk"; ze
/// worden bewaard. De opties hieronder gelden alleen voor deze keer.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Aantal DMX-universes
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u16).range(1..=64))]
    universes: u16,

    /// Art-Net naar dit adres: het IP van je node, of een broadcast-adres
    #[arg(long, value_name = "IP")]
    artnet: Option<Ipv4Addr>,

    /// Geen Art-Net versturen
    #[arg(long)]
    no_artnet: bool,

    /// Ook sACN (E1.31) versturen, via multicast
    #[arg(long)]
    sacn: bool,

    /// sACN direct naar één node sturen in plaats van multicast
    #[arg(long, value_name = "IP")]
    sacn_unicast: Option<Ipv4Addr>,

    /// IP-adres van de netwerkkaart die naar de nodes gaat
    #[arg(long, value_name = "IP")]
    interface: Option<Ipv4Addr>,

    /// Verversingen per seconde
    #[arg(long, default_value_t = DEFAULT_FPS)]
    fps: u32,

    /// Poort van de bedienpagina
    #[arg(long, default_value_t = 8080)]
    port: u16,

    /// Bedienpagina ook bereikbaar maken voor andere apparaten in het netwerk
    #[arg(long)]
    network: bool,

    /// Browser niet automatisch openen
    #[arg(long)]
    no_browser: bool,

    /// Niet zoeken naar een BCF2000
    #[arg(long)]
    no_bcf2000: bool,
}

impl Args {
    /// Opties van de opdrachtregel gaan voor de bewaarde instellingen.
    fn apply_to(&self, s: &mut NetworkSettings) {
        if let Some(ip) = self.interface {
            s.interface = Some(ip);
        }
        if let Some(ip) = self.artnet {
            s.artnet = true;
            s.artnet_target = Some(ip);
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
fn sterklicht_running(port: u16) -> bool {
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

/// Bij een fout: het venster open houden, zodat je de melding kunt lezen
/// (op Windows sluit het consolevenster anders meteen).
fn fail(msg: &str) -> ! {
    log::error!("{msg}");
    eprintln!("Druk op Enter om te sluiten.");
    let _ = std::io::stdin().read_line(&mut String::new());
    std::process::exit(1);
}

fn open_browser(url: &str) {
    if let Err(e) = webbrowser::open(url) {
        log::warn!("Kon de browser niet openen ({e}); open zelf {url}");
    }
}

/// Wacht tot Sterklicht moet stoppen: Ctrl+C, het venster sluiten, Windows
/// afsluiten/afmelden, of de knop "Sterklicht afsluiten".
async fn stop_signal(quit: Arc<tokio::sync::Notify>) {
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

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    // Draait Sterklicht al (bijv. omdat alleen de browser dicht is gegaan)? Dan
    // die openen, in plaats van een tweede die met de eerste gaat vechten.
    if sterklicht_running(args.port) {
        let url = format!("http://localhost:{}", args.port);
        log::info!("Sterklicht draait al; de bedienpagina wordt geopend ({url})");
        if !args.no_browser {
            open_browser(&url);
        }
        std::thread::sleep(Duration::from_secs(2));
        return;
    }
    let settings_path0 = settings::default_path();
    let remote = args.network
        || settings_path0.as_deref().map(settings::load).map(|s| s.remote).unwrap_or(false);
    let host = if remote { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    // Eerst de poort, pas daarna DMX: zo stuurt een mislukte start nooit licht.
    let listener = match tokio::net::TcpListener::bind(SocketAddr::from((host, args.port))).await
    {
        Ok(l) => l,
        Err(e) => fail(&format!(
            "Poort {} is bezet door een ander programma ({e}). Sluit dat programma, of start Sterklicht met bijv. --port 8090.",
            args.port
        )),
    };

    let state = Arc::new(RwLock::new(DmxState::new(args.universes)));
    let settings_path = settings_path0;
    let mut saved = settings_path.as_deref().map(settings::load).unwrap_or_default();
    if let Some(p) = &settings_path {
        log::info!("Instellingen: {}", p.display());
    }
    args.apply_to(&mut saved.network);
    let mut plan = network::plan(&saved.network, &network::list_interfaces());
    let outputs = network::build_outputs(&mut plan);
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
    let show_control = show::ShowControl::new(loaded, show_path, args.universes);
    {
        let core = show_control.lock();
        show_control.backup(&core.show, "bij-start");
    }
    let renderer: Arc<dyn sterklicht_core::Renderer> = Arc::new(show_control.renderer());
    let mut engine = OutputEngine::start_with(state.clone(), outputs, args.fps, Some(renderer));
    log::info!("{} universe(s), {} frames per seconde", args.universes, args.fps.clamp(1, 60));

    if remote && !args.network {
        log::info!("Tablet-toegang staat aan (Beheer)");
    }
    let url = format!("http://localhost:{}", args.port);
    log::info!("Bedienpagina: {url}");
    if remote {
        log::info!("Ook bereikbaar via het IP-adres van deze computer, poort {}", args.port);
    }
    if !args.no_browser {
        open_browser(&url);
    }

    let surface_info = Arc::new(std::sync::Mutex::new(surface::SurfaceInfo::new()));
    let app_state = web::AppState::new(
        state.clone(),
        engine.status_handle(),
        args.universes,
        web::NetworkControl {
            outputs: engine.outputs_handle(),
            settings: Arc::new(std::sync::Mutex::new(saved)),
            settings_path,
            warnings: Arc::new(std::sync::Mutex::new(
                plan.warnings.into_iter().chain(show_warning).collect(),
            )),
        },
        surface_info.clone(),
        show_control.clone(),
    )
    .with_server(args.port, remote)
    .with_welcome();
    if args.no_bcf2000 {
        log::info!("BCF2000 uitgeschakeld (--no-bcf2000)");
    } else {
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let device = sterklicht_control::start_bcf2000(Default::default(), events_tx);
        let link =
            surface::Link::new(state.clone(), surface_info, show_control.clone(), args.universes);
        surface::spawn(link, events_rx, device, app_state.sender());
        log::info!("Zoeken naar een BCF2000 (USB-MIDI)...");
    }
    let (midi_tx, midi_rx) = std::sync::mpsc::channel();
    let skip = if args.no_bcf2000 { vec![] } else { vec!["BCF2000".to_string()] };
    sterklicht_control::start_midi_inputs(skip, midi_tx);
    midi::spawn(app_state.midi(), midi_rx, app_state.sender());
    let quit = app_state.quit_handle();
    let bye = app_state.sender();
    let app = web::router(app_state);
    let server = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("Webserver gestopt: {e}");
        }
    });
    log::info!("Afsluiten: Beheer › Sterklicht afsluiten, Ctrl+C, of dit venster sluiten");
    stop_signal(quit).await;
    log::info!("Stoppen...");
    // Schermen laten weten dat Sterklicht stopt, show bewaren, DMX netjes stoppen.
    let _ = bye.send(web::to_json(&web::ServerMsg::Bye));
    tokio::time::sleep(Duration::from_millis(200)).await;
    show_control.save_now();
    engine.stop();
    server.abort();
    // Niet wachten op open browserverbindingen: die houden het programma anders in leven.
    std::process::exit(0);
}
