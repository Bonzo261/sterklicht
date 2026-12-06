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

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};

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

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    let state = Arc::new(RwLock::new(DmxState::new(args.universes)));
    let settings_path = settings::default_path();
    let mut saved = settings_path.as_deref().map(settings::load).unwrap_or_default();
    if let Some(p) = &settings_path {
        log::info!("Instellingen: {}", p.display());
    }
    args.apply_to(&mut saved.network);
    let saved_remote = saved.remote;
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
    let renderer: Arc<dyn sterklicht_core::Renderer> =
        Arc::new(show::ShowRenderer(show_control.core.clone()));
    let mut engine = OutputEngine::start_with(state.clone(), outputs, args.fps, Some(renderer));
    log::info!("{} universe(s), {} frames per seconde", args.universes, args.fps.clamp(1, 60));

    let remote = args.network || saved_remote;
    if remote && !args.network {
        log::info!("Tablet-toegang staat aan (Beheer)");
    }
    let host = if remote { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    let addr = SocketAddr::from((host, args.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            log::error!(
                "Poort {} is niet beschikbaar ({e}). Kies een andere met --port.",
                args.port
            );
            engine.stop();
            std::process::exit(1);
        }
    };
    let url = format!("http://localhost:{}", args.port);
    log::info!("Bedienpagina: {url}");
    if remote {
        log::info!("Ook bereikbaar via het IP-adres van deze computer, poort {}", args.port);
    }
    if !args.no_browser {
        if let Err(e) = webbrowser::open(&url) {
            log::warn!("Kon de browser niet openen ({e}); open zelf {url}");
        }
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
    .with_server(args.port, remote);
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
    let app = web::router(app_state);
    let server = axum::serve(listener, app).with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
        log::info!("Stoppen...");
    });
    if let Err(e) = server.await {
        log::error!("Webserver gestopt: {e}");
    }
    engine.stop();
}
