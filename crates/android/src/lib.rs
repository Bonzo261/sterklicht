//! De kern van Sterklicht voor de Android-app (map `android/`).
//!
//! De app start deze bibliotheek in een eigen service en toont daarna de
//! pagina `/telefoon` in een WebView. Zie `crates/app/src/phone.rs`.
#![cfg(target_os = "android")]

use std::sync::Mutex;

use clap::Parser;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring};
use jni::JNIEnv;
use sterklicht::{Args, Running};

/// Wat er nu draait: de kern en de threads eronder.
static CORE: Mutex<Option<(tokio::runtime::Runtime, Running)>> = Mutex::new(None);

fn start(dir: &str, port: &str, english: bool) -> Result<(), String> {
    let mut core = CORE.lock().map_err(|_| "interne fout")?;
    if core.is_some() {
        return Ok(());
    }
    // Shows en instellingen komen in de eigen map van de app.
    std::env::set_var("XDG_CONFIG_HOME", dir);
    std::env::set_var("HOME", dir);
    sterklicht::choose_language(english);
    let args = Args::try_parse_from(["sterklicht", "--phone", "--no-browser", "--port", port])
        .map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let running = runtime.block_on(sterklicht::start(&args))?;
    *core = Some((runtime, running));
    Ok(())
}

/// Start de kern. Geeft `null` als het gelukt is, anders de foutmelding.
#[no_mangle]
pub extern "system" fn Java_nl_sterklicht_telefoon_Core_start(
    mut env: JNIEnv,
    _class: JClass,
    dir: JString,
    port: JString,
    english: jboolean,
) -> jstring {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Sterklicht")
            .with_max_level(log::LevelFilter::Info),
    );
    let mut read = |s: &JString| env.get_string(s).map(String::from).map_err(|e| e.to_string());
    let result = read(&dir)
        .and_then(|d| Ok((d, read(&port)?)))
        .and_then(|(dir, port)| start(&dir, &port, english != 0));
    match result {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => {
            log::error!("Starten mislukt: {e}");
            env.new_string(e).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
        }
    }
}

/// De telefoon zit op een ander netwerk: de uitgangen opnieuw openen.
#[no_mangle]
pub extern "system" fn Java_nl_sterklicht_telefoon_Core_networkChanged(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Ok(core) = CORE.lock() {
        if let Some((_, running)) = core.as_ref() {
            running.network_changed();
        }
    }
}

/// Stopt de kern: show bewaren en geen DMX meer sturen.
#[no_mangle]
pub extern "system" fn Java_nl_sterklicht_telefoon_Core_stop(_env: JNIEnv, _class: JClass) {
    let core = CORE.lock().ok().and_then(|mut c| c.take());
    if let Some((runtime, running)) = core {
        runtime.block_on(running.shutdown());
        runtime.shutdown_background();
    }
}
