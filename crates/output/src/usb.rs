//! DMX rechtstreeks uit de computer via een USB-DMX-adapter, zonder node.
//!
//! Drie soorten adapters:
//!
//! - **uDMX** (Anyma en de vele klonen, USB 16c0:05dc): de adapter krijgt de
//!   waarden via een USB-"control transfer" en maakt zelf het DMX-signaal.
//!   Er is geen COM-poort; op Windows moet de WinUSB-driver erop staan
//!   (eenmalig met Zadig), op Linux een udev-regel voor toegang.
//! - **Enttec DMX USB Pro en compatibel** (DMXking ultraDMX Pro/Micro, Eurolite
//!   USB-DMX512 Pro, …): seriële poort; Sterklicht stuurt nieuwe waarden in een
//!   klein pakket (label 6), de adapter maakt het signaal.
//! - **Open DMX / FTDI** (Enttec Open DMX USB en goedkope "USB naar DMX"-kabels
//!   met een FTDI-chip): seriële poort, kale RS-485-omzetter. Sterklicht maakt
//!   het signaal zelf: break, mark-after-break en 513 bytes op 250 000 baud,
//!   8N2, zo'n 40 keer per seconde.
//!
//! Elke adapter heeft een eigen thread, zodat een trage of losgetrokken adapter
//! de uitvoerlus (en dus Art-Net en sACN) nooit ophoudt. Valt de adapter weg,
//! dan probeert die thread hem elke twee seconden opnieuw te openen.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use nusb::MaybeFuture;
use serde::{Deserialize, Serialize};
use serialport::{SerialPort, SerialPortType};
use sterklicht_core::{DmxOutput, CHANNELS};

/// Soort USB-DMX-adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsbKind {
    /// uDMX (Anyma) en klonen.
    Udmx,
    /// Enttec DMX USB Pro en compatibele adapters.
    Pro,
    /// Enttec Open DMX USB en kale FTDI-kabels.
    Open,
}

impl UsbKind {
    pub fn label(self) -> &'static str {
        match self {
            UsbKind::Udmx => "uDMX",
            UsbKind::Pro => "DMX USB Pro",
            UsbKind::Open => "Open DMX",
        }
    }
}

/// Een gevonden USB-DMX-adapter (of seriële USB-poort die er een kan zijn).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsbPort {
    /// Waarmee de adapter wordt geopend: `COM3` of `/dev/ttyUSB0` voor een
    /// seriële adapter; voor een uDMX `udmx` of `udmx:<serienummer>`.
    pub port: String,
    /// Wat de adapter over zichzelf zegt, bijv. "ENTTEC · DMX USB PRO".
    pub description: String,
    pub vid: u16,
    pub pid: u16,
    pub serial: Option<String>,
    /// Vermoedelijke soort, als die te zien is.
    pub guess: Option<UsbKind>,
    /// Waarom de adapter (nog) niet bruikbaar is, bijv. verkeerde driver.
    pub problem: Option<String>,
}

/// FTDI, de chip in vrijwel alle seriële USB-DMX-adapters.
const FTDI_VID: u16 = 0x0403;
/// uDMX gebruikt het gedeelde V-USB-nummer van Objective Development.
pub const UDMX_VID: u16 = 0x16c0;
pub const UDMX_PID: u16 = 0x05dc;

/// Raadt de soort van een seriële adapter aan zijn naam. Bij twijfel `None`:
/// dan kiest de gebruiker zelf.
pub fn guess_kind(vid: u16, manufacturer: &str, product: &str) -> Option<UsbKind> {
    let text = format!("{manufacturer} {product}").to_lowercase();
    if text.contains("pro") || text.contains("ultradmx") {
        Some(UsbKind::Pro)
    } else if text.contains("open dmx")
        || text.contains("opendmx")
        || (vid == FTDI_VID && text.contains("dmx"))
    {
        Some(UsbKind::Open)
    } else {
        None
    }
}

/// Alle uDMX'en en seriële USB-poorten, uDMX eerst, daarna op poortnaam.
pub fn list_ports() -> Vec<UsbPort> {
    let mut list = list_udmx();
    list.extend(list_serial());
    list
}

fn list_serial() -> Vec<UsbPort> {
    let mut list: Vec<UsbPort> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| match p.port_type {
            SerialPortType::UsbPort(u) => {
                let manufacturer = u.manufacturer.clone().unwrap_or_default();
                let product = u.product.clone().unwrap_or_default();
                Some(UsbPort {
                    port: p.port_name,
                    guess: guess_kind(u.vid, &manufacturer, &product),
                    description: describe(&manufacturer, &product, u.vid, u.pid),
                    vid: u.vid,
                    pid: u.pid,
                    serial: u.serial_number,
                    problem: None,
                })
            }
            _ => None,
        })
        // macOS kent per apparaat een tty.* en een cu.*; cu.* is de juiste.
        .filter(|p| !p.port.contains("/tty."))
        .collect();
    list.sort_by_key(|p| natural(&p.port));
    list.dedup_by(|a, b| a.port == b.port);
    list
}

fn describe(manufacturer: &str, product: &str, vid: u16, pid: u16) -> String {
    let parts: Vec<&str> = [manufacturer, product].into_iter().filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        format!("USB {vid:04x}:{pid:04x}")
    } else {
        parts.join(" · ")
    }
}

/// Is dit apparaat een uDMX? 16c0:05dc wordt ook door andere V-USB-apparaten
/// gebruikt; die heten dan anders.
fn is_udmx(vid: u16, pid: u16, product: Option<&str>) -> bool {
    vid == UDMX_VID && pid == UDMX_PID && product.is_none_or(|p| p.to_lowercase().contains("udmx"))
}

fn list_udmx() -> Vec<UsbPort> {
    let Ok(devices) = nusb::list_devices().wait() else { return Vec::new() };
    let found: Vec<nusb::DeviceInfo> =
        devices.filter(|d| is_udmx(d.vendor_id(), d.product_id(), d.product_string())).collect();
    let many = found.len() > 1;
    found
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let serial = d.serial_number().map(str::to_string);
            let port = match (&serial, many) {
                (Some(s), _) => format!("udmx:{s}"),
                (None, true) => format!("udmx#{}", i + 1),
                (None, false) => "udmx".to_string(),
            };
            UsbPort {
                port,
                description: describe(
                    d.manufacturer_string().unwrap_or(""),
                    d.product_string().unwrap_or("uDMX"),
                    d.vendor_id(),
                    d.product_id(),
                ),
                vid: d.vendor_id(),
                pid: d.product_id(),
                serial,
                guess: Some(UsbKind::Udmx),
                problem: driver_problem(d),
            }
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn driver_problem(d: &nusb::DeviceInfo) -> Option<String> {
    match d.driver() {
        Some(drv) if drv.eq_ignore_ascii_case("winusb") => None,
        Some(drv) => Some(format!(
            "Windows gebruikt nu de driver \"{drv}\". Zet er met Zadig de WinUSB-driver op (zie de uitleg hieronder)."
        )),
        None => Some(
            "Er staat nog geen driver op. Zet er met Zadig de WinUSB-driver op (zie de uitleg hieronder).".into(),
        ),
    }
}

#[cfg(not(target_os = "windows"))]
fn driver_problem(_d: &nusb::DeviceInfo) -> Option<String> {
    None
}

/// Sorteersleutel zodat COM10 na COM9 komt.
fn natural(name: &str) -> (String, u32) {
    let digits = name.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    let (head, tail) = name.split_at(name.len() - digits);
    (head.to_string(), tail.parse().unwrap_or(0))
}

// --- Pakketten -------------------------------------------------------------------

/// Label van "Output Only Send DMX Packet Request" in het Enttec-Pro-protocol.
const PRO_SEND_DMX: u8 = 6;
const PRO_START: u8 = 0x7e;
const PRO_END: u8 = 0xe7;
/// Lengte van een Pro-pakket met startcode en 512 kanalen.
pub const PRO_PACKET_LEN: usize = 5 + 1 + CHANNELS;

/// Bouwt een Enttec-Pro-pakket: 0x7E, label, lengte (LSB, MSB), startcode 0,
/// 512 kanalen, 0xE7.
pub fn build_pro_packet(data: &[u8; CHANNELS]) -> [u8; PRO_PACKET_LEN] {
    let mut p = [0u8; PRO_PACKET_LEN];
    let len = (CHANNELS + 1) as u16;
    p[0] = PRO_START;
    p[1] = PRO_SEND_DMX;
    p[2..4].copy_from_slice(&len.to_le_bytes());
    p[4] = 0; // startcode
    p[5..5 + CHANNELS].copy_from_slice(data);
    p[PRO_PACKET_LEN - 1] = PRO_END;
    p
}

/// Een Open-DMX-frame: startcode 0 en 512 kanalen.
pub fn build_open_frame(data: &[u8; CHANNELS]) -> [u8; CHANNELS + 1] {
    let mut f = [0u8; CHANNELS + 1];
    f[1..].copy_from_slice(data);
    f
}

/// uDMX-opdracht "Set Channel Range": wValue = aantal kanalen, wIndex =
/// eerste kanaal (vanaf 0), data = de waarden.
pub const UDMX_SET_CHANNEL_RANGE: u8 = 2;

// --- Verbindingen ----------------------------------------------------------------

/// Een geopende adapter.
trait Link: Send {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String>;
}

struct ProLink(Box<dyn SerialPort>);

impl Link for ProLink {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        self.0.write_all(&build_pro_packet(data)).map_err(|e| e.to_string())?;
        // De Pro stuurt soms berichten terug (bijv. bij een DMX-ingang); weggooien.
        if let Ok(n) = self.0.bytes_to_read() {
            if n > 0 {
                let mut buf = vec![0u8; n as usize];
                let _ = self.0.read(&mut buf);
            }
        }
        Ok(())
    }
}

struct OpenLink(Box<dyn SerialPort>);

impl Link for OpenLink {
    /// Eén frame: break (≥ 88 µs), mark-after-break (≥ 8 µs), dan de data.
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        let p = &mut self.0;
        p.set_break().map_err(|e| e.to_string())?;
        spin(Duration::from_micros(150));
        p.clear_break().map_err(|e| e.to_string())?;
        spin(Duration::from_micros(20));
        p.write_all(&build_open_frame(data)).map_err(|e| e.to_string())?;
        // Wachten tot alles verstuurd is, anders breekt de volgende break de data af.
        p.flush().map_err(|e| e.to_string())
    }
}

struct UdmxLink(nusb::Interface);

impl Link for UdmxLink {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        self.0
            .control_out(
                nusb::transfer::ControlOut {
                    control_type: nusb::transfer::ControlType::Vendor,
                    recipient: nusb::transfer::Recipient::Device,
                    request: UDMX_SET_CHANNEL_RANGE,
                    value: CHANNELS as u16,
                    index: 0,
                    data,
                },
                Duration::from_millis(500),
            )
            .wait()
            .map_err(|e| match e {
                nusb::transfer::TransferError::Disconnected => "adapter losgekoppeld".to_string(),
                e => e.to_string(),
            })
    }
}

/// Korte, nauwkeurige pauze (thread::sleep is op Windows vaak 1-15 ms).
fn spin(d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end {
        std::hint::spin_loop();
    }
}

fn open_serial(port: &str, kind: UsbKind) -> Result<Box<dyn Link>, String> {
    let builder = match kind {
        UsbKind::Open => serialport::new(port, 250_000)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::Two)
            .parity(serialport::Parity::None),
        // De baudrate maakt voor de Pro niet uit (USB), maar moet wel geldig zijn.
        _ => serialport::new(port, 115_200),
    };
    let mut p = builder
        .flow_control(serialport::FlowControl::None)
        .timeout(Duration::from_millis(500))
        .open()
        .map_err(|e| {
            let hint = match e.kind() {
                serialport::ErrorKind::NoDevice
                | serialport::ErrorKind::Io(io::ErrorKind::NotFound) => {
                    " Is de adapter aangesloten?"
                }
                serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied)
                    if cfg!(target_os = "linux") =>
                {
                    " Geen toegang: zet je gebruiker in de groep dialout (sudo usermod -aG dialout $USER) en log opnieuw in."
                }
                serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied) => {
                    " De poort is in gebruik door een ander programma."
                }
                _ => "",
            };
            format!("{e}.{hint}")
        })?;
    // Bij Enttec Open DMX zet RTS laag de RS-485-zender aan; andere kabels negeren het.
    let _ = p.write_request_to_send(false);
    let _ = p.write_data_terminal_ready(false);
    Ok(match kind {
        UsbKind::Open => Box::new(OpenLink(p)),
        _ => Box::new(ProLink(p)),
    })
}

fn open_udmx(port: &str) -> Result<Box<dyn Link>, String> {
    let devices =
        nusb::list_devices().wait().map_err(|e| format!("USB-apparaten niet te lezen ({e})"))?;
    let found: Vec<nusb::DeviceInfo> =
        devices.filter(|d| is_udmx(d.vendor_id(), d.product_id(), d.product_string())).collect();
    let info = if let Some(serial) = port.strip_prefix("udmx:") {
        found.iter().find(|d| d.serial_number() == Some(serial))
    } else if let Some(n) = port.strip_prefix("udmx#") {
        n.parse::<usize>().ok().and_then(|n| found.get(n.saturating_sub(1)))
    } else {
        found.first()
    };
    let info = info.ok_or_else(|| "geen uDMX gevonden. Is de adapter aangesloten?".to_string())?;
    if let Some(problem) = driver_problem(info) {
        return Err(problem);
    }
    let explain = |e: nusb::Error| {
        let hint = match e.kind() {
            nusb::ErrorKind::PermissionDenied if cfg!(target_os = "linux") => {
                " Geen toegang: zet de udev-regel voor de uDMX erop (zie Beheer > Netwerk) en steek de adapter opnieuw in."
            }
            nusb::ErrorKind::Busy => " Is hij in gebruik door een ander programma (bijv. QLC+)?",
            nusb::ErrorKind::Unsupported if cfg!(target_os = "windows") => {
                " Zet er met Zadig de WinUSB-driver op."
            }
            _ => "",
        };
        format!("{e}.{hint}")
    };
    let dev = info.open().wait().map_err(explain)?;
    let iface = dev.claim_interface(0).wait().map_err(explain)?;
    Ok(Box::new(UdmxLink(iface)))
}

fn open(port: &str, kind: UsbKind) -> Result<Box<dyn Link>, String> {
    match kind {
        UsbKind::Udmx => open_udmx(port),
        _ => open_serial(port, kind),
    }
}

// --- Uitgang ---------------------------------------------------------------------

struct Shared {
    frame: Mutex<Frame>,
    wake: Condvar,
    running: AtomicBool,
    error: Mutex<Option<String>>,
}

struct Frame {
    data: [u8; CHANNELS],
    fresh: bool,
}

/// Uitgang naar één USB-DMX-adapter, voor één universe.
pub struct UsbDmxOutput {
    port: String,
    kind: UsbKind,
    universe: u16,
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl UsbDmxOutput {
    /// Start de uitgang. De adapter hoeft er nog niet te zijn: de thread
    /// probeert hem te openen zodra hij wordt aangesloten.
    pub fn new(port: &str, kind: UsbKind, universe: u16) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            frame: Mutex::new(Frame { data: [0; CHANNELS], fresh: true }),
            wake: Condvar::new(),
            running: AtomicBool::new(true),
            error: Mutex::new(None),
        });
        let handle = {
            let shared = shared.clone();
            let name = port.to_string();
            thread::Builder::new()
                .name(format!("usb-dmx {port}"))
                .spawn(move || worker(&name, kind, &shared))?
        };
        Ok(Self { port: port.to_string(), kind, universe, shared, handle: Some(handle) })
    }

    fn stop(&mut self) {
        self.shared.running.store(false, Ordering::SeqCst);
        self.shared.wake.notify_all();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for UsbDmxOutput {
    fn drop(&mut self) {
        self.stop();
    }
}

impl DmxOutput for UsbDmxOutput {
    fn name(&self) -> String {
        let port =
            if self.kind == UsbKind::Udmx && self.port == "udmx" { "USB" } else { &self.port };
        format!("{} op {port}, universe {}", self.kind.label(), self.universe)
    }

    fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
        if universe != self.universe {
            return Ok(());
        }
        if let Ok(mut f) = self.shared.frame.lock() {
            if f.data != *data {
                f.data = *data;
                f.fresh = true;
                self.shared.wake.notify_all();
            }
        }
        match self.shared.error.lock().ok().and_then(|e| e.clone()) {
            Some(e) => Err(io::Error::other(e)),
            None => Ok(()),
        }
    }
}

/// Hoe vaak een Open-DMX-frame wordt verstuurd (circa 40 Hz).
const OPEN_PERIOD: Duration = Duration::from_millis(25);
/// Een Pro en een uDMX herhalen zelf het laatste frame. Toch af en toe opnieuw
/// sturen, zodat een herstarte adapter vanzelf weer de goede waarden heeft.
const REFRESH: Duration = Duration::from_secs(1);
const RETRY: Duration = Duration::from_secs(2);
/// Net na het starten sneller opnieuw proberen, zonder melding: bij het wijzigen
/// van de instellingen laat de vorige uitgang de adapter pas even later los.
const STARTUP: Duration = Duration::from_millis(1500);
const STARTUP_RETRY: Duration = Duration::from_millis(100);

fn set_error(shared: &Shared, port: &str, kind: UsbKind, e: Option<String>) {
    let e = e.map(|msg| match port {
        "udmx" => format!("{}: {msg}", kind.label()),
        _ => format!("{} op {port}: {msg}", kind.label()),
    });
    if let Ok(mut slot) = shared.error.lock() {
        if *slot != e {
            match &e {
                Some(msg) => log::warn!("{msg}"),
                None => log::info!("{} op {port} verbonden", kind.label()),
            }
            *slot = e;
        }
    }
}

fn worker(port: &str, kind: UsbKind, shared: &Shared) {
    let mut link: Option<Box<dyn Link>> = None;
    let mut last_try: Option<Instant> = None;
    let mut last_sent = Instant::now();
    let mut next_frame = Instant::now();
    let started = Instant::now();

    while shared.running.load(Ordering::SeqCst) {
        let Some(l) = link.as_mut() else {
            let starting = started.elapsed() < STARTUP;
            let retry = match last_try {
                Some(t) if t.duration_since(started) < STARTUP => STARTUP_RETRY,
                _ => RETRY,
            };
            if let Some(t) = last_try.filter(|t| t.elapsed() < retry) {
                wait(shared, retry.saturating_sub(t.elapsed()));
                continue;
            }
            last_try = Some(Instant::now());
            match open(port, kind) {
                Ok(l) => {
                    link = Some(l);
                    set_error(shared, port, kind, None);
                    if let Ok(mut f) = shared.frame.lock() {
                        f.fresh = true;
                    }
                }
                Err(e) if !starting => set_error(shared, port, kind, Some(e)),
                Err(_) => {}
            }
            continue;
        };

        let data = if kind == UsbKind::Open {
            // Vast ritme: elk frame opnieuw, ook als er niets verandert.
            let now = Instant::now();
            if now < next_frame {
                thread::sleep(next_frame - now);
            }
            next_frame = Instant::now() + OPEN_PERIOD;
            let Ok(mut f) = shared.frame.lock() else { break };
            f.fresh = false;
            f.data
        } else {
            // Alleen bij een wijziging (en eens per seconde ter verversing).
            let Ok(mut f) = shared.frame.lock() else { break };
            if !f.fresh && last_sent.elapsed() < REFRESH {
                let rest = REFRESH - last_sent.elapsed();
                drop(shared.wake.wait_timeout(f, rest));
                continue;
            }
            f.fresh = false;
            f.data
        };
        last_sent = Instant::now();
        if let Err(e) = l.write_frame(&data) {
            set_error(shared, port, kind, Some(e));
            link = None;
            last_try = Some(Instant::now());
        }
    }
}

fn wait(shared: &Shared, d: Duration) {
    if let Ok(f) = shared.frame.lock() {
        drop(shared.wake.wait_timeout(f, d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pro_pakket_klopt() {
        let mut data = [0u8; CHANNELS];
        data[0] = 255;
        data[511] = 9;
        let p = build_pro_packet(&data);
        assert_eq!(p.len(), 518);
        assert_eq!(p[0], 0x7e);
        assert_eq!(p[1], 6);
        assert_eq!(&p[2..4], &[0x01, 0x02], "513 = 0x0201, LSB eerst");
        assert_eq!(p[4], 0, "startcode");
        assert_eq!(p[5], 255);
        assert_eq!(p[516], 9);
        assert_eq!(p[517], 0xe7);
    }

    #[test]
    fn open_frame_begint_met_startcode() {
        let mut data = [0u8; CHANNELS];
        data[0] = 1;
        let f = build_open_frame(&data);
        assert_eq!(f.len(), 513);
        assert_eq!(f[0], 0);
        assert_eq!(f[1], 1);
    }

    #[test]
    fn soort_raden() {
        assert_eq!(guess_kind(0x0403, "ENTTEC", "DMX USB PRO"), Some(UsbKind::Pro));
        assert_eq!(guess_kind(0x0403, "DMXking.com", "ultraDMX Micro"), Some(UsbKind::Pro));
        assert_eq!(guess_kind(0x0403, "ENTTEC", "Open DMX USB"), Some(UsbKind::Open));
        assert_eq!(guess_kind(0x0403, "FTDI", "FT232R USB UART"), None);
        assert_eq!(guess_kind(0x2341, "Arduino", "Uno"), None);
    }

    #[test]
    fn udmx_herkennen() {
        assert!(is_udmx(0x16c0, 0x05dc, Some("uDMX")));
        assert!(is_udmx(0x16c0, 0x05dc, None), "zonder naam (Windows zonder driver) toch tonen");
        assert!(!is_udmx(0x16c0, 0x05dc, Some("USBasp")), "ander V-USB-apparaat");
        assert!(!is_udmx(0x0403, 0x6001, Some("uDMX")));
    }

    #[test]
    fn poorten_natuurlijk_sorteren() {
        assert!(natural("COM9") < natural("COM10"));
        assert!(natural("/dev/ttyUSB1") < natural("/dev/ttyUSB10"));
    }

    fn first_error(out: &mut UsbDmxOutput) -> io::Error {
        let data = [0u8; CHANNELS];
        for _ in 0..300 {
            if let Err(e) = out.send(1, &data) {
                return e;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("melding verwacht");
    }

    #[test]
    fn ontbrekende_adapter_geeft_melding_en_geen_hapering() {
        let mut out = UsbDmxOutput::new("/dev/bestaat-niet-sterklicht", UsbKind::Pro, 1).unwrap();
        let err = first_error(&mut out);
        assert!(err.to_string().contains("bestaat-niet-sterklicht"), "{err}");
        // Andere universes gaan nooit fout.
        assert!(out.send(2, &[0; CHANNELS]).is_ok());
        let t = Instant::now();
        drop(out);
        assert!(t.elapsed() < Duration::from_millis(500), "stoppen mag niet blijven hangen");
    }

    #[test]
    fn ontbrekende_udmx_geeft_melding() {
        let mut out = UsbDmxOutput::new("udmx:bestaat-niet", UsbKind::Udmx, 1).unwrap();
        let err = first_error(&mut out);
        assert!(err.to_string().contains("uDMX"), "{err}");
        assert_eq!(out.name(), "uDMX op udmx:bestaat-niet, universe 1");
    }

    #[test]
    fn adapters_opzoeken_werkt() {
        // Op elke machine zonder fout.
        let _ = list_ports();
    }
}
