//! `sterklicht`: Sterklicht met de bedienpagina in de browser. Handig zonder
//! eigen scherm (bijv. een Raspberry Pi) of om met `--no-browser` te testen.
//! Het programmavenster is `sterklicht-desktop`.

use std::time::Duration;

use clap::Parser;
use sterklicht::{start, sterklicht_running, stop_signal, Args};
use sterklicht_lang::tr;

/// Bij een fout: het venster open houden, zodat je de melding kunt lezen
/// (op Windows sluit het consolevenster anders meteen).
fn fail(msg: &str) -> ! {
    log::error!("{msg}");
    eprintln!("{}", tr("Druk op Enter om te sluiten.", "Press Enter to close."));
    let _ = std::io::stdin().read_line(&mut String::new());
    std::process::exit(1);
}

fn open_browser(url: &str) {
    if let Err(e) = webbrowser::open(url) {
        log::warn!("Kon de browser niet openen ({e}); open zelf {url}");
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
    let running = match start(&args).await {
        Ok(r) => r,
        Err(e) => fail(&e),
    };
    if !args.no_browser {
        open_browser(&running.url);
    }
    log::info!("Afsluiten: Beheer › Sterklicht afsluiten, Ctrl+C, of dit venster sluiten");
    stop_signal(running.quit_handle()).await;
    running.shutdown().await;
    // Niet wachten op open browserverbindingen: die houden het programma anders in leven.
    std::process::exit(0);
}
