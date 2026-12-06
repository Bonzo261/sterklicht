//! Sterklicht: lichttafel voor kleinschalig theater.
//!
//! Fase 1: stuurt DMX via Art-Net en/of sACN en toont een testpagina met
//! faders in de browser.

mod web;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};

use clap::Parser;
use sterklicht_core::{DmxOutput, DmxState, OutputEngine, DEFAULT_FPS};
use sterklicht_output::{ArtNetOutput, SacnOutput};

/// Sterklicht lichttafel (fase 1: DMX-uitvoer en testfaders)
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Aantal DMX-universes
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u16).range(1..=64))]
    universes: u16,

    /// Art-Net naar dit adres: het IP van je node, of een broadcast-adres
    #[arg(long, default_value = "255.255.255.255")]
    artnet: Ipv4Addr,

    /// Geen Art-Net versturen
    #[arg(long)]
    no_artnet: bool,

    /// Ook sACN (E1.31) versturen, via multicast
    #[arg(long)]
    sacn: bool,

    /// sACN direct naar één node sturen in plaats van multicast
    #[arg(long, value_name = "IP")]
    sacn_unicast: Option<Ipv4Addr>,

    /// IP-adres van de netwerkkaart die naar de nodes gaat (standaard: automatisch)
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
}

fn build_outputs(args: &Args) -> Vec<Box<dyn DmxOutput>> {
    let mut outputs: Vec<Box<dyn DmxOutput>> = Vec::new();
    if !args.no_artnet {
        match ArtNetOutput::new(args.artnet, args.interface) {
            Ok(o) => outputs.push(Box::new(o)),
            Err(e) => log::error!("Art-Net kan niet starten: {e}"),
        }
    }
    if args.sacn || args.sacn_unicast.is_some() {
        match SacnOutput::new(args.sacn_unicast, args.interface, 100) {
            Ok(o) => outputs.push(Box::new(o)),
            Err(e) => log::error!("sACN kan niet starten: {e}"),
        }
    }
    outputs
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    let state = Arc::new(RwLock::new(DmxState::new(args.universes)));
    let outputs = build_outputs(&args);
    if outputs.is_empty() {
        log::warn!("Er is geen uitgang actief: er gaat geen DMX naar buiten.");
    }
    for o in &outputs {
        log::info!("Uitgang: {}", o.name());
    }
    let mut engine = OutputEngine::start(state.clone(), outputs, args.fps);
    log::info!(
        "{} universe(s), {} frames per seconde",
        args.universes,
        args.fps.clamp(1, 60)
    );

    let host = if args.network {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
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
    if args.network {
        log::info!(
            "Ook bereikbaar via het IP-adres van deze computer, poort {}",
            args.port
        );
    }
    if !args.no_browser {
        if let Err(e) = webbrowser::open(&url) {
            log::warn!("Kon de browser niet openen ({e}); open zelf {url}");
        }
    }

    let app = web::router(web::AppState::new(
        state,
        engine.status_handle(),
        args.universes,
    ));
    let server = axum::serve(listener, app).with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
        log::info!("Stoppen...");
    });
    if let Err(e) = server.await {
        log::error!("Webserver gestopt: {e}");
    }
    engine.stop();
}
