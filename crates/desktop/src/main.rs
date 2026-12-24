//! Sterklicht in een eigen programmavenster (Tauri), zonder consolevenster.
//!
//! Start dezelfde kern als `sterklicht` en toont de bedienpagina in een
//! venster. Extra schermen worden eigen vensters; hun plek en volledig-scherm
//! worden onthouden. Een tablet blijft gewoon de browser gebruiken.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sterklicht_lang::tr;

use clap::Parser;
use sterklicht::{start, sterklicht_running, Args, Running};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// Logboek naar een bestand (er is geen consolevenster), en ook naar stderr.
fn init_log() {
    let mut b = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    if let Some(dir) = dirs::data_local_dir().map(|d| d.join("Sterklicht")) {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("logboek.txt");
        let _ = std::fs::rename(&path, dir.join("logboek-vorige.txt"));
        if let Ok(f) = std::fs::File::create(&path) {
            b.target(env_logger::Target::Pipe(Box::new(Tee(f))));
        }
    }
    b.init();
}

struct Tee(std::fs::File);
impl std::io::Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

fn error_box(app: &tauri::AppHandle, text: &str) {
    log::error!("{text}");
    app.dialog().message(text).title("Sterklicht").kind(MessageDialogKind::Error).blocking_show();
}

/// Op Linux blijft het venster bij sommige videokaarten/stuurprogramma's
/// leeg (wit/grijs) door de DMA-BUF-weergave van WebKitGTK. Die zetten we
/// standaard uit; wie hem toch wil, zet de variabele zelf (bijv. op 0).
#[cfg(target_os = "linux")]
fn linux_webview_fix() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // Gebeurt als allereerste, voordat er threads zijn.
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

/// Laadt de pagina na een tijdje nog steeds niet (bijv. een kapot
/// WebKitGTK op Linux), dan aanbieden om in de browser verder te werken.
/// Het programma blijft dan draaien zonder venster; afsluiten gaat via
/// Beheer › Sterklicht afsluiten.
fn watch_load(app: tauri::AppHandle, loaded: Arc<AtomicBool>, url: String) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(LOAD_TIMEOUT_SECS)).await;
        if loaded.load(Ordering::SeqCst) {
            return;
        }
        log::warn!("Venster laadt de pagina niet na {LOAD_TIMEOUT_SECS} s");
        let a = app.clone();
        app.dialog()
            .message(tr!(
                "Het venster laat de bedienpagina niet zien. Op Linux ligt dat meestal aan het systeemonderdeel WebKitGTK.\n\nSterklicht zelf draait wel. Wil je in de browser verder ({url})? Afsluiten gaat dan via Beheer › Sterklicht afsluiten." => "The window does not show the control page. On Linux this is usually caused by the system component WebKitGTK.\n\nSterklicht itself is running. Do you want to continue in the browser ({url})? You then quit via Settings › Program › Quit Sterklicht."
            ))
            .title("Sterklicht")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                tr("Open in de browser", "Open in the browser").into(),
                tr("Wachten", "Wait").into(),
            ))
            .show(move |yes| {
                if !yes {
                    return;
                }
                if let Err(e) = webbrowser::open(&url) {
                    log::error!("Browser openen lukt niet: {e}");
                    return;
                }
                if let Some(w) = a.get_webview_window("main") {
                    let _ = w.hide();
                }
            });
    });
}

const LOAD_TIMEOUT_SECS: u64 = 10;

fn main() {
    #[cfg(target_os = "linux")]
    linux_webview_fix();
    init_log();
    let mut args = Args::parse();
    args.no_browser = true;

    // Eén runtime voor de kern en voor Tauri.
    let rt = tokio::runtime::Runtime::new().expect("Tokio-runtime");
    tauri::async_runtime::set(rt.handle().clone());

    let running: Arc<Mutex<Option<Running>>> = Arc::default();
    let running_setup = running.clone();
    let app = tauri::Builder::default()
        // Nog een keer gestart? Dan het bestaande venster naar voren halen.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            // Ook een melding vóór het starten al in de gekozen taal.
            sterklicht::load_language();
            if sterklicht_running(args.port) {
                error_box(
                    &handle,
                    &tr!(
                        "Sterklicht draait al op deze computer (poort {}), misschien de browserversie. Sluit die eerst via Beheer › Sterklicht afsluiten." => "Sterklicht is already running on this computer (port {}), possibly the browser version. Close it first via Settings › Program › Quit Sterklicht.",
                        args.port
                    ),
                );
                std::process::exit(1);
            }
            let r = match tauri::async_runtime::block_on(start(&args)) {
                Ok(r) => r,
                Err(e) => {
                    error_box(&handle, &e);
                    std::process::exit(1);
                }
            };
            // De knop "Sterklicht afsluiten" (Beheer) sluit ook het programma.
            let quit = r.quit_handle();
            let h = handle.clone();
            tauri::async_runtime::spawn(async move {
                quit.notified().await;
                h.exit(0);
            });
            let url = format!("http://127.0.0.1:{}/", args.port);
            *running_setup.lock().unwrap() = Some(r);
            let loaded = Arc::new(AtomicBool::new(false));
            let loaded_cb = loaded.clone();
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse()?))
                // Met versienummer: zo zie je meteen welke versie er draait.
                .title(concat!("Sterklicht ", env!("CARGO_PKG_VERSION")))
                .inner_size(1600.0, 900.0)
                .min_inner_size(1024.0, 600.0)
                .maximized(true)
                // Donker zoals de bediening, niet eerst een wit vlak.
                .background_color(tauri::window::Color(14, 15, 17, 255))
                // Voor het logboek: laadt de pagina in het venster echt?
                .on_page_load(move |w, p| {
                    log::info!("Venster {}: pagina {:?} {}", w.label(), p.event(), p.url());
                    if p.event() == PageLoadEvent::Finished {
                        loaded_cb.store(true, Ordering::SeqCst);
                    }
                })
                // Een bestand opslaan: het venster toont dat zelf nergens, dus melden
                // we waar het staat (de map Downloads).
                .on_download(|w, e| {
                    if let DownloadEvent::Finished { path, success, .. } = e {
                        let path = path.filter(|_| success).map(|p| p.display().to_string());
                        log::info!("Venster: bestand opgeslagen: {path:?}");
                        let path = serde_json::to_string(&path).unwrap_or_default();
                        let _ = w.eval(format!("savedFile({path})"));
                    }
                    true
                })
                // Een link naar buiten (de website, GitHub) hoort in de gewone
                // browser. Op Sterklicht OS is die er niet.
                .on_new_window(|url, _| {
                    let own = matches!(url.host_str(), Some("127.0.0.1" | "localhost"));
                    if own || !matches!(url.scheme(), "http" | "https") {
                        return NewWindowResponse::Allow;
                    }
                    if sterklicht::update::os_version().is_none() {
                        if let Err(e) = webbrowser::open(url.as_str()) {
                            log::error!("Browser openen lukt niet: {e}");
                        }
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            // Hulp bij problemen: STERKLICHT_DEVTOOLS=1 opent de webinspecteur.
            if std::env::var_os("STERKLICHT_DEVTOOLS").is_some() {
                w.open_devtools();
            }
            // Op Sterklicht OS is er geen browser om naar uit te wijken.
            if sterklicht::update::os_version().is_none() {
                watch_load(handle, loaded, url);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Het hoofdvenster sluiten = Sterklicht afsluiten: eerst vragen.
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let app = window.app_handle().clone();
                window
                    .dialog()
                    .message(tr("De show wordt bewaard. Alle schermen en tablets verliezen de verbinding. DMX-nodes houden meestal het laatste beeld vast.", "The show is saved. All screens and tablets lose their connection. DMX nodes usually hold the last look."))
                    .title(tr("Sterklicht afsluiten?", "Quit Sterklicht?"))
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        tr("Afsluiten", "Quit").into(),
                        tr("Annuleren", "Cancel").into(),
                    ))
                    .show(move |yes| {
                        if yes {
                            app.exit(0);
                        }
                    });
            }
        })
        .build(tauri::generate_context!())
        .expect("Tauri starten");

    app.run(move |_app, event| {
        if let RunEvent::Exit = event {
            if let Some(r) = running.lock().unwrap().take() {
                rt.block_on(r.shutdown());
            }
        }
    });
}
