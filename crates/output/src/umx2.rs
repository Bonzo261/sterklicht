//! SandBox UMX2 (Sand Network Systems, USB 0547:535a): twee DMX-aansluitingen.
//!
//! In het kastje zit een Cypress EZ-USB FX: een 8051 met USB, zonder eigen
//! programma. Na het insteken doet het dus niets. Bij het openen laadt
//! Sterklicht de firmware van Sand (`sbumx2.bix`, uit de SandNet-installatie)
//! in het werkgeheugen. Dat bestand is van Sand en zit niet in Sterklicht; de
//! gebruiker kiest het één keer en Sterklicht bewaart het in [`set_firmware_dir`].
//!
//! De firmware luistert op bulk-endpoint 0x02 naar pakketjes van maximaal 64
//! bytes; de onderste 4 bits van byte 0 zijn het commando:
//!
//! - **3, poort instellen**: `[3, 0, poort, aan, uitgang, opties, timing, 0]`,
//!   met `poort` 0 of 1 en `uitgang` 1 = DMX uit.
//! - **6, kanalen schrijven**: `[6, (n+3) | vlaggen, poort, vanaf (LSB, MSB), n waarden]`.
//!   Vlag 0x40 = in de achterste buffer, 0x80 = daarna de buffers omwisselen
//!   bij het begin van het volgende DMX-frame.
//!
//! Het kastje herhaalt zelf steeds het laatste frame. In Sterklicht heet een
//! aansluiting `umx2:1` of `umx2:2`. Het protocol komt uit sterklicht-node.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;
use sterklicht_lang::tr;

use nusb::transfer::{Bulk, ControlOut, ControlType, Out, Recipient, TransferError};
use nusb::MaybeFuture;
use sterklicht_core::CHANNELS;

use crate::usb::{box_port_name, driver_problem, parse_box_port, Link, UsbKind, UsbPort};

pub const UMX2_VID: u16 = 0x0547;
pub const UMX2_PID: u16 = 0x535a;
pub const FIRMWARE_NAME: &str = "sbumx2.bix";
/// Voorvoegsel van de poortnaam.
pub(crate) const PREFIX: &str = "umx2";

/// EZ-USB: vendor request om het geheugen te schrijven, en het register
/// waarmee de 8051 stil wordt gezet.
const EZUSB_LOAD: u8 = 0xa0;
const EZUSB_CPUCS: u16 = 0x7f92;
/// Intern geheugen van de chip; de rest van het bestand is niet nodig.
const MEMORY: usize = 0x2000;
const LOAD_CHUNK: usize = 512;
/// Een echt firmwarebestand is niet groter dan het adresbereik van de 8051.
pub const MAX_FIRMWARE: usize = 0x10000;

const EP_OUT: u8 = 0x02;
const HEADER: usize = 5;
const PER_PACKET: usize = 64 - HEADER;

fn missing() -> String {
    tr("De UMX2 heeft het bestand sbumx2.bix nodig, uit de SandNet-installatie. Kies het met de knop Firmware voor UMX2 kiezen (Beheer > Netwerk > Uitgangen instellen).", "The UMX2 needs the file sbumx2.bix from the SandNet installation. Choose it with the Choose firmware for UMX2 button (Settings > Network > Set up outputs).").into()
}

// --- Firmwarebestand -------------------------------------------------------------

static FIRMWARE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// De map waarin Sterklicht `sbumx2.bix` bewaart.
pub fn set_firmware_dir(dir: PathBuf) {
    if let Ok(mut d) = FIRMWARE_DIR.lock() {
        *d = Some(dir);
    }
}

fn firmware_path() -> Option<PathBuf> {
    FIRMWARE_DIR.lock().ok()?.as_ref().map(|d| d.join(FIRMWARE_NAME))
}

/// Lijkt dit op de firmware? Een 8051-programma begint met een sprong (0x02).
fn check_firmware(data: &[u8]) -> Result<(), String> {
    if data.len() < 0x100 || data.len() > MAX_FIRMWARE || data[0] != 0x02 {
        return Err(
            tr!("dit lijkt niet op {FIRMWARE_NAME} uit de SandNet-installatie" => "this does not look like {FIRMWARE_NAME} from the SandNet installation"),
        );
    }
    Ok(())
}

/// Controleert en bewaart de firmware die de gebruiker koos.
pub fn install_firmware(data: &[u8]) -> Result<(), String> {
    check_firmware(data)?;
    let path = firmware_path().ok_or(tr(
        "er is geen map om de firmware in te bewaren",
        "there is no folder to save the firmware in",
    ))?;
    save_firmware(&path, data)
        .map_err(|e| tr!("{} niet te schrijven ({e})" => "cannot write {} ({e})", path.display()))
}

fn save_firmware(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Eerst ernaast schrijven: de adapterthread kan het bestand net lezen.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

fn read_firmware(path: &Path) -> Result<Vec<u8>, String> {
    let mut data = std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => missing(),
        _ => tr!("{} niet te lezen ({e})" => "cannot read {} ({e})", path.display()),
    })?;
    check_firmware(&data).map_err(|e| format!("{}: {e}", path.display()))?;
    data.truncate(MEMORY);
    Ok(data)
}

fn load_firmware() -> Result<Vec<u8>, String> {
    read_firmware(&firmware_path().ok_or_else(missing)?)
}

// --- Pakketten -------------------------------------------------------------------

/// Aansluiting (0 of 1) als DMX-uitgang aanzetten, met standaardtiming.
pub fn build_enable(connector: u8) -> [u8; 8] {
    [3, 0, connector, 1, 1, 0, 0, 0]
}

/// Eén frame: alles in de achterste buffer, het laatste pakket wisselt om.
pub fn build_frame(connector: u8, data: &[u8; CHANNELS]) -> Vec<Vec<u8>> {
    let last = CHANNELS.div_ceil(PER_PACKET) - 1;
    data.chunks(PER_PACKET)
        .enumerate()
        .map(|(i, values)| {
            let flags = if i == last { 0xc0 } else { 0x40 };
            let mut p = Vec::with_capacity(HEADER + values.len());
            p.extend_from_slice(&[6, (values.len() as u8 + 3) | flags, connector]);
            p.extend_from_slice(&((i * PER_PACKET) as u16).to_le_bytes());
            p.extend_from_slice(values);
            p
        })
        .collect()
}

// --- Zoeken en openen ------------------------------------------------------------

fn find() -> Result<Vec<nusb::DeviceInfo>, nusb::Error> {
    Ok(nusb::list_devices()
        .wait()?
        .filter(|d| d.vendor_id() == UMX2_VID && d.product_id() == UMX2_PID)
        .collect())
}

/// Elk kastje geeft twee regels: aansluiting 1 en 2.
pub(crate) fn list() -> Vec<UsbPort> {
    let found = find().unwrap_or_default();
    if found.is_empty() {
        return Vec::new();
    }
    let no_firmware = load_firmware().err();
    let mut list = Vec::new();
    for (i, d) in found.iter().enumerate() {
        for connector in 1..=2 {
            list.push(UsbPort {
                port: box_port_name(PREFIX, i, connector),
                // Vaste naam: zonder firmware vertelt de chip zelf niet wat hij is.
                description: format!("UMX2 · DMX {connector}"),
                vid: UMX2_VID,
                pid: UMX2_PID,
                serial: d.serial_number().map(str::to_string),
                guess: Some(UsbKind::Umx2),
                problem: driver_problem(d).or_else(|| no_firmware.clone()),
            });
        }
    }
    list
}

/// Een geopend kastje; de twee aansluitingen delen het endpoint.
struct Device {
    _iface: nusb::Interface,
    ep: Mutex<nusb::Endpoint<Bulk, Out>>,
}

impl Device {
    /// Verstuurt een reeks pakketten zonder dat de andere aansluiting ertussen komt.
    fn send(&self, packets: impl IntoIterator<Item = Vec<u8>>) -> Result<(), String> {
        let mut ep =
            self.ep.lock().map_err(|_| tr("intern probleem", "internal problem").to_string())?;
        for p in packets {
            let done = ep.transfer_blocking(p.into(), Duration::from_millis(500));
            if let Err(e) = done.status {
                let _ = ep.clear_halt().wait();
                return Err(match e {
                    TransferError::Disconnected => {
                        tr("adapter losgekoppeld", "adapter unplugged").to_string()
                    }
                    e => e.to_string(),
                });
            }
        }
        Ok(())
    }
}

static OPEN: Mutex<Vec<(String, Weak<Device>)>> = Mutex::new(Vec::new());

fn write_memory(i: &nusb::Interface, address: u16, data: &[u8]) -> Result<(), String> {
    i.control_out(
        ControlOut {
            control_type: ControlType::Vendor,
            recipient: Recipient::Device,
            request: EZUSB_LOAD,
            value: address,
            index: 0,
            data,
        },
        Duration::from_secs(1),
    )
    .wait()
    .map_err(|e| tr!("firmware laden mislukt bij 0x{address:04x} ({e})" => "loading the firmware failed at 0x{address:04x} ({e})"))
}

fn start_firmware(i: &nusb::Interface, firmware: &[u8]) -> Result<(), String> {
    write_memory(i, EZUSB_CPUCS, &[1])?;
    for (n, chunk) in firmware.chunks(LOAD_CHUNK).enumerate() {
        write_memory(i, (n * LOAD_CHUNK) as u16, chunk)?;
    }
    write_memory(i, EZUSB_CPUCS, &[0])?;
    thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// De alternate setting waarin endpoint 0x02 een bulk-uitgang is.
fn bulk_setting(i: &nusb::Interface) -> Option<u8> {
    i.descriptors().find_map(|d| {
        d.endpoints()
            .any(|e| {
                e.address() == EP_OUT && e.transfer_type() == nusb::descriptors::TransferType::Bulk
            })
            .then(|| d.alternate_setting())
    })
}

fn open_device(info: &nusb::DeviceInfo) -> Result<Device, String> {
    let firmware = load_firmware()?;
    let explain = |e: nusb::Error| {
        let hint = match e.kind() {
            nusb::ErrorKind::PermissionDenied if cfg!(target_os = "linux") => {
                tr(" Geen toegang: zet de udev-regel voor de UMX2 erop (zie Beheer > Netwerk) en steek het kastje opnieuw in.", " No access: install the udev rule for the UMX2 (see Settings > Network) and replug the box.")
            }
            nusb::ErrorKind::Busy => tr(" Is het in gebruik door een ander programma?", " Is another program using it?"),
            _ => "",
        };
        format!("{e}.{hint}")
    };
    let dev = info.open().wait().map_err(explain)?;
    let iface = dev.detach_and_claim_interface(0).wait().map_err(explain)?;
    start_firmware(&iface, &firmware)?;
    let alt = bulk_setting(&iface)
        .ok_or(tr("geen bulk-endpoint 0x02 gevonden", "no bulk endpoint 0x02 found"))?;
    if iface.get_alt_setting() != alt {
        iface.set_alt_setting(alt).wait().map_err(|e| format!("alt setting {alt}: {e}"))?;
    }
    let ep = iface.endpoint::<Bulk, Out>(EP_OUT).map_err(
        |e| tr!("endpoint 0x02 niet te openen ({e})" => "cannot open endpoint 0x02 ({e})"),
    )?;
    log::info!("UMX2: firmware geladen, alt setting {alt}");
    Ok(Device { _iface: iface, ep: Mutex::new(ep) })
}

struct Umx2Link {
    device: Arc<Device>,
    /// 0 of 1.
    connector: u8,
}

impl Link for Umx2Link {
    fn write_frame(&mut self, data: &[u8; CHANNELS]) -> Result<(), String> {
        self.device.send(build_frame(self.connector, data))
    }
}

pub(crate) fn open(port: &str) -> Result<Box<dyn Link>, String> {
    let (index, connector) = parse_box_port(PREFIX, port).ok_or_else(
        || tr!("onbekende UMX2-aansluiting \"{port}\"" => "unknown UMX2 connector \"{port}\""),
    )?;
    let found = find()
        .map_err(|e| tr!("USB-apparaten niet te lezen ({e})" => "cannot read USB devices ({e})"))?;
    let info = found.get(index).ok_or_else(|| {
        tr("geen UMX2 gevonden. Is het kastje aangesloten?", "no UMX2 found. Is the box connected?")
            .to_string()
    })?;
    if let Some(problem) = driver_problem(info) {
        return Err(problem);
    }
    let key = format!("{}-{:?}", info.bus_id(), info.port_chain());
    let device = {
        let mut open =
            OPEN.lock().map_err(|_| tr("intern probleem", "internal problem").to_string())?;
        open.retain(|(_, w)| w.strong_count() > 0);
        match open.iter().find(|(k, _)| *k == key).and_then(|(_, w)| w.upgrade()) {
            Some(d) => d,
            None => {
                let d = Arc::new(open_device(info)?);
                open.push((key, Arc::downgrade(&d)));
                d
            }
        }
    };
    let connector = connector - 1;
    device
        .send([build_enable(connector).to_vec()])
        .map_err(|e| tr!("aansluiting {} niet aan te zetten ({e})" => "cannot enable connector {} ({e})", connector + 1))?;
    Ok(Box::new(Umx2Link { device, connector }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_in_pakketten() {
        let mut data = [0u8; CHANNELS];
        data[0] = 255;
        data[59] = 7;
        data[511] = 9;
        let p = build_frame(1, &data);
        assert_eq!(p.len(), 9, "8 x 59 + 40");
        assert_eq!(p[0][..6], [6, 0x40 | 62, 1, 0, 0, 255]);
        assert_eq!(p[0].len(), 64);
        assert_eq!(p[1][..6], [6, 0x40 | 62, 1, 59, 0, 7]);
        assert_eq!(p[8].len(), 45);
        assert_eq!(p[8][..5], [6, 0xc0 | 43, 1, 0xd8, 1], "laatste pakket: vanaf 472, omwisselen");
        assert_eq!(p[8].last(), Some(&9));
        assert_eq!(build_enable(0), [3, 0, 0, 1, 1, 0, 0, 0]);
    }

    #[test]
    fn firmware_bewaren_en_lezen() {
        let dir = std::env::temp_dir().join(format!("sterklicht-umx2-{}", std::process::id()));
        let path = dir.join("firmware").join(FIRMWARE_NAME);
        assert_eq!(read_firmware(&path).unwrap_err(), missing());
        let mut fw = vec![0u8; MEMORY + 10];
        fw[0] = 0x02;
        save_firmware(&path, &fw).unwrap();
        assert_eq!(read_firmware(&path).unwrap().len(), MEMORY, "alleen het interne geheugen");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn verkeerd_bestand_weigeren() {
        assert!(check_firmware(b"PK\x03\x04").is_err());
        assert!(check_firmware(&[0x4d; 0x1000]).is_err(), "een exe of zip");
        assert!(check_firmware(&vec![0x02; MAX_FIRMWARE + 1]).is_err(), "te groot");
        assert!(check_firmware(&[0x02; 0x1000]).is_ok());
    }
}
