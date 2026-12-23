//! Sterklicht op het netwerk aankondigen als `sterklicht.local` (mDNS), zodat
//! een tablet geen IP-adres hoeft te weten: `http://sterklicht.local:8080`.
//!
//! Alleen als tablet-toegang aan staat. Lukt het niet (bijv. poort 5353 bezet
//! of geblokkeerd), dan werkt Sterklicht gewoon verder via het IP-adres.

use mdns_sd::{ServiceDaemon, ServiceInfo};
use sterklicht_lang::tr;

/// De naam waaronder Sterklicht te vinden is.
pub const HOST: &str = "sterklicht.local";

/// Houdt de aankondiging in de lucht; stopt bij [`Announcer::stop`].
pub struct Announcer {
    daemon: ServiceDaemon,
}

impl Announcer {
    pub fn start(port: u16) -> Result<Announcer, String> {
        let daemon =
            ServiceDaemon::new().map_err(|e| tr!("mDNS starten: {e}" => "starting mDNS: {e}"))?;
        // Alleen IPv4: de webserver luistert op IPv4.
        let _ = daemon.disable_interface(mdns_sd::IfKind::IPv6);
        let info = ServiceInfo::new(
            "_http._tcp.local.",
            "Sterklicht",
            &format!("{HOST}."),
            "",
            port,
            &[("path", "/")][..],
        )
        .map_err(|e| format!("mDNS: {e}"))?
        .enable_addr_auto();
        daemon
            .register(info)
            .map_err(|e| tr!("mDNS aankondigen: {e}" => "announcing mDNS: {e}"))?;
        Ok(Announcer { daemon })
    }

    pub fn stop(self) {
        let _ = self.daemon.shutdown();
    }
}

/// Adres voor de tablet, bijv. `http://sterklicht.local:8080`.
pub fn url(port: u16) -> String {
    format!("http://{HOST}:{port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Netwerktest (multicast); draai met `cargo test -- --ignored mdns`.
    #[test]
    #[ignore]
    fn mdns_naam_is_te_vinden() {
        let a = Announcer::start(8123).unwrap();
        let client = ServiceDaemon::new().unwrap();
        let rx = client.resolve_hostname(&format!("{HOST}."), Some(3000)).unwrap();
        let mut found = false;
        while let Ok(ev) = rx.recv() {
            match ev {
                mdns_sd::HostnameResolutionEvent::AddressesFound(_, addrs) => {
                    eprintln!("gevonden: {addrs:?}");
                    found = true;
                    break;
                }
                mdns_sd::HostnameResolutionEvent::SearchTimeout(_) => break,
                _ => {}
            }
        }
        let _ = client.shutdown();
        a.stop();
        assert!(found, "sterklicht.local niet gevonden");
    }
}
