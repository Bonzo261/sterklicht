//! DMX rechtstreeks uit de computer via een USB-DMX-adapter, zonder node.
//!
//! Vijf soorten adapters:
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
//! - **Obsidian NX-DMX en Martin M-DMX** (USB 11be:e1aa en 11be:f0aa): twee
//!   DMX-aansluitingen in één kastje, via WinUSB (de driver uit de Onyx-
//!   installatie werkt). Na een opstartreeks van vendor requests krijgt elke
//!   aansluiting doorlopend blokken van 576 bytes via een bulk-endpoint: negen
//!   pakketjes van 64 bytes, elk met het eerste kanaal (2 bytes, LSB eerst) en
//!   62 kanalen. Aansluiting 1 is endpoint 0x04, aansluiting 2 is 0x02. In
//!   Sterklicht heet een aansluiting `mdmx:1` of `mdmx:2`.
//!
//! - **SandBox UMX2** (USB 0547:535a): ook twee aansluitingen, zie
//!   [`crate::umx2`].
//!
//! Elke adapter heeft een eigen thread, zodat een trage of losgetrokken adapter
//! de uitvoerlus (en dus Art-Net en sACN) nooit ophoudt. Valt de adapter weg,
//! dan probeert die thread hem elke twee seconden opnieuw te openen.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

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
    /// Obsidian NX-DMX en Martin M-DMX: twee aansluitingen per kastje.
    Mdmx,
    /// SandBox UMX2: twee aansluitingen per kastje, firmware nodig.
    Umx2,
}

impl UsbKind {
    pub fn label(self) -> &'static str {
        match self {
            UsbKind::Udmx => "uDMX",
            UsbKind::Pro => "DMX USB Pro",
            UsbKind::Open => "Open DMX",
            UsbKind::Mdmx => "NX-DMX",
            UsbKind::Umx2 => "UMX2",
        }
    }

    /// Moet elk frame opnieuw krijgen, ook zonder wijziging.
    fn continuous(self) -> bool {
        matches!(self, UsbKind::Open | UsbKind::Mdmx)
    }
}

/// Een gevonden USB-DMX-adapter (of seriële USB-poort die er een kan zijn).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsbPort {
    /// Waarmee de adapter wordt geopend: `COM3` of `/dev/ttyUSB0` voor een
    /// seriële adapter; voor een uDMX `udmx` of `udmx:<serienummer>`; voor
    /// een aansluiting van een NX-DMX `mdmx:1` of `mdmx:2` (bij meer kastjes
    /// `mdmx#2:1` enz.) en net zo `umx2:1` of `umx2:2` voor een UMX2.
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
/// Martin/Obsidian: M-DMX (f0aa) en NX-DMX (e1aa, "NX DMX2").
pub const MDMX_VID: u16 = 0x11be;
pub const MDMX_PIDS: [u16; 2] = [0xf0aa, 0xe1aa];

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
    list.extend(list_mdmx());
    list.extend(crate::umx2::list());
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

fn is_mdmx(vid: u16, pid: u16) -> bool {
    vid == MDMX_VID && MDMX_PIDS.contains(&pid)
}

/// Elk NX-DMX-kastje geeft twee regels: aansluiting 1 en 2.
fn list_mdmx() -> Vec<UsbPort> {
    let Ok(devices) = nusb::list_devices().wait() else { return Vec::new() };
    let found: Vec<nusb::DeviceInfo> =
        devices.filter(|d| is_mdmx(d.vendor_id(), d.product_id())).collect();
    let mut list = Vec::new();
    for (i, d) in found.iter().enumerate() {
        let product = d.product_string().unwrap_or("NX-DMX");
        for connector in 1..=2 {
            list.push(UsbPort {
                port: box_port_name(MDMX_PREFIX, i, connector),
                description: format!("{} · DMX {connector}", describe(d.manufacturer_string().unwrap_or(""), product, d.vendor_id(), d.product_id())),
                vid: d.vendor_id(),
                pid: d.product_id(),
                serial: d.serial_number().map(str::to_string),
                guess: Some(UsbKind::Mdmx),
                problem: driver_problem(d).map(|_| {
                    tr("Windows heeft nog geen bruikbare driver. Installeer Onyx (met de NX-DMX-driver) of zet er met Zadig de WinUSB-driver op.", "Windows has no usable driver yet. Install Onyx (with the NX-DMX driver) or use Zadig to install the WinUSB driver.").to_string()
                }),
            });
        }
    }
    list
}

const MDMX_PREFIX: &str = "mdmx";

/// Naam van een aansluiting van een kastje met twee aansluitingen:
/// `mdmx:1` voor het eerste kastje, `mdmx#2:1` voor het tweede.
pub(crate) fn box_port_name(prefix: &str, index: usize, connector: u8) -> String {
    if index == 0 {
        format!("{prefix}:{connector}")
    } else {
        format!("{prefix}#{}:{connector}", index + 1)
    }
}

/// Uit `mdmx:2` of `mdmx#3:1`: (kastje vanaf 0, aansluiting 1 of 2).
pub(crate) fn parse_box_port(prefix: &str, port: &str) -> Option<(usize, u8)> {
    let rest = port.strip_prefix(prefix)?;
    let (index, connector) = match rest.strip_prefix('#') {
        Some(r) => {
            let (n, c) = r.split_once(':')?;
            (n.parse::<usize>().ok()?.checked_sub(1)?, c)
        }
        None => (0, rest.strip_prefix(':').unwrap_or("1")),
    };
    match connector {
        "1" => Some((index, 1)),
        "2" => Some((index, 2)),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn driver_problem(d: &nusb::DeviceInfo) -> Option<String> {
    match d.driver() {
        Some(drv) if drv.eq_ignore_ascii_case("winusb") => None,
        Some(drv) => Some(tr!(
            "Windows gebruikt nu de driver \"{drv}\". Zet er met Zadig de WinUSB-driver op (zie de uitleg hieronder)." => "Windows is now using the driver \"{drv}\". Use Zadig to install the WinUSB driver (see the explanation below)."
        )),
        None => Some(
            tr("Er staat nog geen driver op. Zet er met Zadig de WinUSB-driver op (zie de uitleg hieronder).", "No driver is installed yet. Use Zadig to install the WinUSB driver (see the explanation below).").into(),
        ),
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn driver_problem(_d: &nusb::DeviceInfo) -> Option<String> {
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

const MDMX_PACKET: usize = 64;
const MDMX_PER_PACKET: usize = 62;
pub const MDMX_FRAME_LEN: usize = 9 * MDMX_PACKET;

/// Een NX-DMX-blok: negen pakketjes van 64 bytes, elk met het eerste kanaal
/// (vanaf 0, LSB eerst) en 62 kanalen.
pub fn build_mdmx_frame(data: &[u8; CHANNELS]) -> [u8; MDMX_FRAME_LEN] {
    let mut f = [0u8; MDMX_FRAME_LEN];
    for (i, packet) in f.chunks_mut(MDMX_PACKET).enumerate() {
        let first = i * MDMX_PER_PACKET;
        packet[..2].copy_from_slice(&(first as u16).to_le_bytes());
        let end = (first + MDMX_PER_PACKET).min(CHANNELS);
        if first < end {
            packet[2..2 + end - first].copy_from_slice(&data[first..end]);
        }
    }
    f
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
pub(crate) trait Link: Send {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String>;

    /// Een RDM-vraag over deze adapter. Alleen de Enttec RDM USB Pro (en
    /// adapters die hetzelfde protocol spreken) kunnen dat.
    fn rdm(&mut self, _job: &RdmJob) -> Result<Option<Vec<u8>>, String> {
        Err(no_rdm().into())
    }

    /// Serienummer van de adapter, als hij dat vertelt.
    fn serial(&mut self) -> Option<u32> {
        None
    }
}

fn no_rdm() -> &'static str {
    tr("deze adapter kan alleen DMX zenden, geen RDM", "this adapter can only send DMX, not RDM")
}

// Labels van het Enttec-Pro-protocol voor RDM.
const PRO_RECEIVED: u8 = 5;
const PRO_SEND_RDM: u8 = 7;
const PRO_SERIAL: u8 = 10;
const PRO_SEND_DISCOVERY: u8 = 11;
const PRO_RDM_TIMEOUT: u8 = 12;

/// Een los bericht in het Enttec-Pro-protocol: 0x7E, label, lengte, data, 0xE7.
pub fn build_pro_message(label: u8, data: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(data.len() + 5);
    p.push(PRO_START);
    p.push(label);
    p.extend_from_slice(&(data.len() as u16).to_le_bytes());
    p.extend_from_slice(data);
    p.push(PRO_END);
    p
}

/// Haalt het eerste volledige bericht uit `buf` (en gooit rommel ervoor weg).
pub fn take_pro_message(buf: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    loop {
        let start = buf.iter().position(|b| *b == PRO_START)?;
        buf.drain(..start);
        if buf.len() < 4 {
            return None;
        }
        let len = u16::from_le_bytes([buf[2], buf[3]]) as usize;
        if len > 600 {
            // Geen echt begin van een bericht: verder zoeken.
            buf.drain(..1);
            continue;
        }
        if buf.len() < len + 5 {
            return None;
        }
        if buf[4 + len] != PRO_END {
            buf.drain(..1);
            continue;
        }
        let label = buf[1];
        let data = buf[4..4 + len].to_vec();
        buf.drain(..len + 5);
        return Some((label, data));
    }
}

struct ProLink {
    port: Box<dyn SerialPort>,
    buf: Vec<u8>,
}

impl ProLink {
    /// Leest het volgende bericht, hoogstens tot `deadline`.
    fn read_message(&mut self, deadline: Instant) -> Result<Option<(u8, Vec<u8>)>, String> {
        loop {
            if let Some(m) = take_pro_message(&mut self.buf) {
                return Ok(Some(m));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            let n = self.port.bytes_to_read().map_err(|e| e.to_string())? as usize;
            if n == 0 {
                thread::sleep(Duration::from_millis(2));
                continue;
            }
            let mut chunk = vec![0u8; n];
            let got = self.port.read(&mut chunk).map_err(|e| e.to_string())?;
            self.buf.extend_from_slice(&chunk[..got]);
        }
    }
}

impl Link for ProLink {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        self.port.write_all(&build_pro_packet(data)).map_err(|e| e.to_string())?;
        // De Pro stuurt soms berichten terug (bijv. bij een DMX-ingang); weggooien.
        if let Ok(n) = self.port.bytes_to_read() {
            if n > 0 {
                let mut buf = vec![0u8; n as usize];
                let _ = self.port.read(&mut buf);
            }
        }
        self.buf.clear();
        Ok(())
    }

    fn rdm(&mut self, job: &RdmJob) -> Result<Option<Vec<u8>>, String> {
        self.buf.clear();
        let label = if job.discovery { PRO_SEND_DISCOVERY } else { PRO_SEND_RDM };
        self.port.write_all(&build_pro_message(label, &job.packet)).map_err(|e| e.to_string())?;
        let deadline =
            Instant::now() + Duration::from_millis(if job.broadcast { 250 } else { 800 });
        let mut answer = None;
        while let Some((label, data)) = self.read_message(deadline)? {
            match label {
                // Eerste byte = status (0 = goed), dan wat er terugkwam.
                PRO_RECEIVED if data.first() == Some(&0) && data.len() > 1 => {
                    let body = data[1..].to_vec();
                    let is_rdm = body.first() == Some(&crate::rdm::START_CODE);
                    if job.discovery || is_rdm {
                        answer = Some(body);
                        if !job.discovery {
                            break;
                        }
                        // Na een zoekantwoord komt (bij oudere firmware) nog een
                        // time-out-bericht; heel even daarop wachten.
                        let short = Instant::now() + Duration::from_millis(40);
                        let _ = self.read_message(short)?;
                        break;
                    }
                }
                PRO_RDM_TIMEOUT => break,
                _ => {}
            }
        }
        Ok(answer)
    }

    fn serial(&mut self) -> Option<u32> {
        self.port.write_all(&build_pro_message(PRO_SERIAL, &[])).ok()?;
        let deadline = Instant::now() + Duration::from_millis(300);
        while let Ok(Some((label, data))) = self.read_message(deadline) {
            if label == PRO_SERIAL && data.len() >= 4 {
                return Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]));
            }
        }
        None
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
                nusb::transfer::TransferError::Disconnected => {
                    tr("adapter losgekoppeld", "adapter unplugged").to_string()
                }
                e => e.to_string(),
            })
    }
}

struct MdmxLink {
    _iface: Arc<nusb::Interface>,
    ep: nusb::Endpoint<nusb::transfer::Bulk, nusb::transfer::Out>,
}

impl Link for MdmxLink {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        let done = self
            .ep
            .transfer_blocking(build_mdmx_frame(data).to_vec().into(), Duration::from_secs(1));
        done.status.map_err(|e| {
            let _ = self.ep.clear_halt().wait();
            match e {
                nusb::transfer::TransferError::Disconnected => {
                    tr("adapter losgekoppeld", "adapter unplugged").to_string()
                }
                e => e.to_string(),
            }
        })
    }
}

/// Geopende NX-DMX-kastjes: de twee aansluitingen delen één interface.
static MDMX_OPEN: Mutex<Vec<(String, Weak<nusb::Interface>)>> = Mutex::new(Vec::new());

/// Opstartreeks zoals Onyx die stuurt; zonder deze reeks geeft een vers
/// aangesloten NX-DMX geen DMX. Fouten zijn niet erg.
fn mdmx_init(i: &nusb::Interface) {
    use nusb::transfer::{ControlIn, ControlOut, ControlType, Recipient};
    let t = Duration::from_millis(500);
    let read = |request: u8, index: u16, length: u16| {
        let _ = i
            .control_in(
                ControlIn {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Device,
                    request,
                    value: 0,
                    index,
                    length,
                },
                t,
            )
            .wait();
    };
    let write = |request: u8, value: u16, index: u16| {
        let _ = i
            .control_out(
                ControlOut {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Device,
                    request,
                    value,
                    index,
                    data: &[],
                },
                t,
            )
            .wait();
        thread::sleep(Duration::from_millis(15));
    };
    let enable = || {
        write(28, 1, 0);
        write(28, 1, 1);
        write(28, 0, 0);
        write(28, 0, 1);
    };
    read(1, 0, 16);
    read(0, 0, 16);
    read(19, 0, 1);
    read(19, 1, 1);
    enable();
    write(23, 0, 0x2000);
    write(23, 0, 0x2001);
    enable();
}

fn open_mdmx(port: &str) -> Result<Box<dyn Link>, String> {
    let (index, connector) = parse_box_port(MDMX_PREFIX, port).ok_or_else(
        || tr!("onbekende NX-DMX-aansluiting \"{port}\"" => "unknown NX-DMX connector \"{port}\""),
    )?;
    let devices = nusb::list_devices()
        .wait()
        .map_err(|e| tr!("USB-apparaten niet te lezen ({e})" => "cannot read USB devices ({e})"))?;
    let found: Vec<nusb::DeviceInfo> =
        devices.filter(|d| is_mdmx(d.vendor_id(), d.product_id())).collect();
    let info = found.get(index).ok_or_else(|| {
        tr(
            "geen NX-DMX gevonden. Is het kastje aangesloten?",
            "no NX-DMX found. Is the box connected?",
        )
        .to_string()
    })?;
    if driver_problem(info).is_some() {
        return Err(tr("Windows heeft nog geen bruikbare driver. Installeer Onyx (met de NX-DMX-driver) of zet er met Zadig de WinUSB-driver op.", "Windows has no usable driver yet. Install Onyx (with the NX-DMX driver) or use Zadig to install the WinUSB driver.").into());
    }
    let key = format!("{}-{:?}", info.bus_id(), info.port_chain());
    let iface = {
        let mut open =
            MDMX_OPEN.lock().map_err(|_| tr("intern probleem", "internal problem").to_string())?;
        open.retain(|(_, w)| w.strong_count() > 0);
        match open.iter().find(|(k, _)| *k == key).and_then(|(_, w)| w.upgrade()) {
            Some(i) => i,
            None => {
                let explain = |e: nusb::Error| {
                    let hint = match e.kind() {
                        nusb::ErrorKind::PermissionDenied if cfg!(target_os = "linux") => {
                            tr(" Geen toegang: zet de udev-regel voor de NX-DMX erop en steek het kastje opnieuw in.", " No access: install the udev rule for the NX-DMX and replug the box.")
                        }
                        nusb::ErrorKind::Busy => tr(" Is het in gebruik door een ander programma (bijv. Onyx)?", " Is another program using it (e.g. Onyx)?"),
                        _ => "",
                    };
                    format!("{e}.{hint}")
                };
                let dev = info.open().wait().map_err(explain)?;
                let iface = dev.detach_and_claim_interface(0).wait().map_err(explain)?;
                let _ = iface.set_alt_setting(0).wait();
                mdmx_init(&iface);
                let iface = Arc::new(iface);
                open.push((key, Arc::downgrade(&iface)));
                iface
            }
        }
    };
    let address = if connector == 1 { 0x04 } else { 0x02 };
    let ep = iface
        .endpoint::<nusb::transfer::Bulk, nusb::transfer::Out>(address)
        .map_err(|e| tr!("aansluiting {connector} niet te openen ({e})" => "cannot open connector {connector} ({e})"))?;
    Ok(Box::new(MdmxLink { _iface: iface, ep }))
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
                    tr(" Is de adapter aangesloten?", " Is the adapter connected?")
                }
                serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied)
                    if cfg!(target_os = "linux") =>
                {
                    tr(" Geen toegang: zet je gebruiker in de groep dialout (sudo usermod -aG dialout $USER) en log opnieuw in.", " No access: add your user to the dialout group (sudo usermod -aG dialout $USER) and log in again.")
                }
                serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied) => {
                    tr(" De poort is in gebruik door een ander programma.", " The port is in use by another program.")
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
        _ => Box::new(ProLink { port: p, buf: Vec::new() }),
    })
}

fn open_udmx(port: &str) -> Result<Box<dyn Link>, String> {
    let devices = nusb::list_devices()
        .wait()
        .map_err(|e| tr!("USB-apparaten niet te lezen ({e})" => "cannot read USB devices ({e})"))?;
    let found: Vec<nusb::DeviceInfo> =
        devices.filter(|d| is_udmx(d.vendor_id(), d.product_id(), d.product_string())).collect();
    let info = if let Some(serial) = port.strip_prefix("udmx:") {
        found.iter().find(|d| d.serial_number() == Some(serial))
    } else if let Some(n) = port.strip_prefix("udmx#") {
        n.parse::<usize>().ok().and_then(|n| found.get(n.saturating_sub(1)))
    } else {
        found.first()
    };
    let info = info.ok_or_else(|| {
        tr(
            "geen uDMX gevonden. Is de adapter aangesloten?",
            "no uDMX found. Is the adapter connected?",
        )
        .to_string()
    })?;
    if let Some(problem) = driver_problem(info) {
        return Err(problem);
    }
    let explain = |e: nusb::Error| {
        let hint = match e.kind() {
            nusb::ErrorKind::PermissionDenied if cfg!(target_os = "linux") => {
                tr(" Geen toegang: zet de udev-regel voor de uDMX erop (zie Beheer > Netwerk) en steek de adapter opnieuw in.", " No access: install the udev rule for the uDMX (see Settings > Network) and replug the adapter.")
            }
            nusb::ErrorKind::Busy => tr(" Is hij in gebruik door een ander programma (bijv. QLC+)?", " Is another program using it (e.g. QLC+)?"),
            nusb::ErrorKind::Unsupported if cfg!(target_os = "windows") => {
                tr(" Zet er met Zadig de WinUSB-driver op.", " Use Zadig to install the WinUSB driver.")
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
        UsbKind::Mdmx => open_mdmx(port),
        UsbKind::Umx2 => crate::umx2::open(port),
        _ => open_serial(port, kind),
    }
}

// --- Uitgang ---------------------------------------------------------------------

struct Shared {
    frame: Mutex<Frame>,
    wake: Condvar,
    running: AtomicBool,
    error: Mutex<Option<String>>,
    /// Wachtende RDM-vragen; de thread van de adapter voert ze uit tussen
    /// de DMX-frames door.
    jobs: Mutex<VecDeque<RdmJob>>,
    /// Serienummer van de adapter (Enttec), voor de RDM-UID.
    serial: Mutex<Option<u32>>,
}

/// Een RDM-vraag voor de thread van een adapter.
pub struct RdmJob {
    /// RDM-pakket met startcode.
    packet: Vec<u8>,
    /// DISC_UNIQUE_BRANCH (ander soort antwoord).
    discovery: bool,
    /// Broadcast: er komt geen antwoord.
    broadcast: bool,
    reply: mpsc::Sender<Result<Option<Vec<u8>>, String>>,
}

/// Alle draaiende USB-uitgangen, zodat RDM ze kan vinden.
type Registered = (String, UsbKind, u16, Weak<Shared>);
static REGISTRY: Mutex<Vec<Registered>> = Mutex::new(Vec::new());

fn alive(w: &Weak<Shared>) -> bool {
    w.upgrade().is_some_and(|s| s.running.load(Ordering::SeqCst))
}

/// Een USB-uitgang waarover RDM kan (of misschien kan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsbRdmLine {
    pub port: String,
    pub kind: UsbKind,
    pub universe: u16,
}

/// De draaiende USB-uitgangen.
pub fn rdm_lines() -> Vec<UsbRdmLine> {
    let Ok(mut reg) = REGISTRY.lock() else { return Vec::new() };
    reg.retain(|(_, _, _, w)| alive(w));
    reg.iter()
        .map(|(port, kind, universe, _)| UsbRdmLine {
            port: port.clone(),
            kind: *kind,
            universe: *universe,
        })
        .collect()
}

/// RDM via de draaiende uitgang op `port`, als [`crate::rdm::Transport`].
pub fn rdm_link(port: &str) -> Result<UsbRdmLink, String> {
    let reg = REGISTRY.lock().map_err(|_| tr("intern probleem", "internal problem").to_string())?;
    let (_, kind, _, w) = reg.iter().find(|(p, _, _, w)| p == port && alive(w)).ok_or_else(
        || tr!("USB-uitgang {port} staat niet aan" => "USB output {port} is not enabled"),
    )?;
    if *kind != UsbKind::Pro {
        return Err(format!("{}: {}", kind.label(), no_rdm()));
    }
    let shared = w.upgrade().ok_or_else(
        || tr!("USB-uitgang {port} staat niet aan" => "USB output {port} is not enabled"),
    )?;
    Ok(UsbRdmLink { shared })
}

/// RDM via een USB-adapter. De vraag gaat naar de thread van de adapter, die
/// hem tussen de DMX-frames door verstuurt.
pub struct UsbRdmLink {
    shared: Arc<Shared>,
}

impl UsbRdmLink {
    fn run(
        &self,
        packet: &[u8],
        discovery: bool,
        broadcast: bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let (tx, rx) = mpsc::channel();
        let job = RdmJob { packet: packet.to_vec(), discovery, broadcast, reply: tx };
        self.shared
            .jobs
            .lock()
            .map_err(|_| tr("intern probleem", "internal problem").to_string())?
            .push_back(job);
        // Onder het slot van het frame waarschuwen, anders kan de thread het missen.
        drop(self.shared.frame.lock());
        self.shared.wake.notify_all();
        rx.recv_timeout(Duration::from_secs(5)).map_err(|_| {
            tr("de USB-adapter reageert niet", "the USB adapter does not respond").to_string()
        })?
    }

    /// UID waarmee Sterklicht zich via deze adapter meldt: de Enttec-code met
    /// het serienummer van de adapter, zoals andere lichtsoftware ook doet.
    pub fn controller_uid(&self) -> crate::rdm::Uid {
        match self.shared.serial.lock().ok().and_then(|s| *s) {
            Some(serial) => crate::rdm::Uid::new(0x454e, serial),
            None => crate::rdm::controller_uid(),
        }
    }
}

impl crate::rdm::Transport for UsbRdmLink {
    fn request(
        &mut self,
        packet: &[u8],
        accept: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let broadcast = crate::rdm::parse_request(packet).is_some_and(|r| !r.wants_response());
        Ok(self.run(packet, false, broadcast)?.filter(|r| accept(r)))
    }

    fn discovery(&mut self, packet: &[u8]) -> Result<Vec<u8>, String> {
        Ok(self.run(packet, true, false)?.unwrap_or_default())
    }

    fn broadcast(&mut self, packet: &[u8]) -> Result<(), String> {
        self.run(packet, false, true).map(|_| ())
    }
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
            jobs: Mutex::new(VecDeque::new()),
            serial: Mutex::new(None),
        });
        if let Ok(mut reg) = REGISTRY.lock() {
            reg.retain(|(_, _, _, w)| w.strong_count() > 0);
            reg.push((port.to_string(), kind, universe, Arc::downgrade(&shared)));
        }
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
        tr!("{} op {port}, universe {}" => "{} on {port}, universe {}", self.kind.label(), self.universe)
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

    fn is_own(&self) -> bool {
        true
    }

    /// De adapter herhaalt zelf het laatste frame: zet hem dus op nul.
    fn standby(&mut self, _universes: &[u16]) {
        let _ = self.send(self.universe, &[0; CHANNELS]);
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
        _ => tr!("{} op {port}: {msg}" => "{} on {port}: {msg}", kind.label()),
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
        run_jobs(shared, link.as_deref_mut());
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
                Ok(mut l) => {
                    if let Ok(mut s) = shared.serial.lock() {
                        *s = l.serial();
                    }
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

        let data = if kind.continuous() {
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
            let jobs_waiting = shared.jobs.lock().is_ok_and(|j| !j.is_empty());
            if jobs_waiting {
                continue;
            }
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

/// Voert wachtende RDM-vragen uit. Zonder verbinding krijgen ze een melding.
fn run_jobs(shared: &Shared, mut link: Option<&mut (dyn Link + 'static)>) {
    loop {
        let Some(job) = shared.jobs.lock().ok().and_then(|mut j| j.pop_front()) else { return };
        let result = match link.as_deref_mut() {
            Some(l) => l.rdm(&job),
            None => {
                Err(tr("de USB-adapter is niet verbonden", "the USB adapter is not connected")
                    .into())
            }
        };
        let _ = job.reply.send(result);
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
    fn nx_dmx_blok() {
        let mut data = [0u8; CHANNELS];
        data[0] = 255;
        data[62] = 9;
        data[511] = 7;
        let f = build_mdmx_frame(&data);
        assert_eq!(f.len(), 576);
        assert_eq!(&f[..3], &[0, 0, 255]);
        assert_eq!(&f[64..67], &[62, 0, 9], "tweede pakket begint bij kanaal 63");
        assert_eq!(&f[512..514], &[0xf0, 0x01], "laatste pakket: 496");
        assert_eq!(f[512 + 2 + 15], 7);
        assert!(f[512 + 2 + 16..].iter().all(|&b| b == 0));
    }

    #[test]
    fn nx_dmx_aansluitingen() {
        assert_eq!(parse_box_port("mdmx", "mdmx:1"), Some((0, 1)));
        assert_eq!(parse_box_port("mdmx", "mdmx:2"), Some((0, 2)));
        assert_eq!(parse_box_port("mdmx", "mdmx"), Some((0, 1)));
        assert_eq!(parse_box_port("mdmx", "mdmx#2:2"), Some((1, 2)));
        assert_eq!(parse_box_port("mdmx", "mdmx:3"), None);
        assert_eq!(parse_box_port("mdmx", "udmx"), None);
        assert_eq!(box_port_name("mdmx", 0, 2), "mdmx:2");
        assert_eq!(box_port_name("mdmx", 1, 1), "mdmx#2:1");
        assert!(is_mdmx(0x11be, 0xe1aa));
        assert!(is_mdmx(0x11be, 0xf0aa));
        assert!(!is_mdmx(0x11be, 0x0001));
    }

    #[test]
    fn ontbrekende_nx_dmx_geeft_melding() {
        let mut out = UsbDmxOutput::new("mdmx#9:1", UsbKind::Mdmx, 1).unwrap();
        let err = first_error(&mut out);
        assert!(err.to_string().contains("NX-DMX"), "{err}");
    }

    #[test]
    fn ontbrekende_umx2_geeft_melding() {
        assert_eq!(parse_box_port("umx2", "umx2#2:1"), Some((1, 1)));
        let mut out = UsbDmxOutput::new("umx2#9:2", UsbKind::Umx2, 1).unwrap();
        let err = first_error(&mut out);
        assert!(err.to_string().contains("UMX2 op umx2#9:2"), "{err}");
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
    fn pro_berichten_lezen() {
        let mut buf = vec![0x00, 0x13];
        buf.extend(build_pro_message(PRO_RDM_TIMEOUT, &[]));
        buf.extend(build_pro_message(PRO_RECEIVED, &[0, 0xcc, 1, 2]));
        let half = build_pro_message(PRO_SERIAL, &[1, 2, 3, 4]);
        buf.extend_from_slice(&half[..5]);
        assert_eq!(take_pro_message(&mut buf), Some((PRO_RDM_TIMEOUT, vec![])));
        assert_eq!(take_pro_message(&mut buf), Some((PRO_RECEIVED, vec![0, 0xcc, 1, 2])));
        assert_eq!(take_pro_message(&mut buf), None, "nog niet compleet");
        buf.extend_from_slice(&half[5..]);
        assert_eq!(take_pro_message(&mut buf), Some((PRO_SERIAL, vec![1, 2, 3, 4])));
        assert!(buf.is_empty());
    }

    #[test]
    fn rdm_via_usb_zonder_adapter() {
        let out = UsbDmxOutput::new("/dev/bestaat-niet-rdm", UsbKind::Pro, 3).unwrap();
        assert!(rdm_lines().iter().any(|l| l.port == "/dev/bestaat-niet-rdm" && l.universe == 3));
        let mut link = rdm_link("/dev/bestaat-niet-rdm").unwrap();
        use crate::rdm::Transport;
        let err = link.discovery(&[0xcc]).unwrap_err();
        assert!(err.contains("niet verbonden"), "{err}");
        drop(out);
        drop(link);
        assert!(rdm_link("/dev/bestaat-niet-rdm").is_err(), "uitgang is weg");
        let _udmx = UsbDmxOutput::new("udmx:rdm-test", UsbKind::Udmx, 1).unwrap();
        assert!(rdm_link("udmx:rdm-test").err().unwrap().contains("alleen DMX"));
    }

    #[test]
    fn adapters_opzoeken_werkt() {
        // Op elke machine zonder fout.
        let _ = list_ports();
    }
}
