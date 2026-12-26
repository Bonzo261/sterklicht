//! Welke USB-apparaten er zijn. Android geeft een programma die lijst niet;
//! daar zijn er dus geen USB-DMX-adapters.

use nusb::DeviceInfo;

#[cfg(not(target_os = "android"))]
pub fn devices() -> Result<impl Iterator<Item = DeviceInfo>, nusb::Error> {
    use nusb::MaybeFuture;
    nusb::list_devices().wait()
}

#[cfg(target_os = "android")]
pub fn devices() -> Result<impl Iterator<Item = DeviceInfo>, nusb::Error> {
    Ok(std::iter::empty())
}

/// Waar een apparaat zit: hetzelfde kastje geeft steeds dezelfde tekst.
#[cfg(not(target_os = "android"))]
pub fn place(info: &DeviceInfo) -> String {
    format!("{}-{:?}", info.bus_id(), info.port_chain())
}

#[cfg(target_os = "android")]
pub fn place(info: &DeviceInfo) -> String {
    format!("{:?}", info.id())
}
