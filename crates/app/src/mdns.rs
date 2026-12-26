//! Sterklicht op het netwerk aankondigen als `sterklicht.local` (mDNS), zodat
//! een tablet geen IP-adres hoeft te weten: `http://sterklicht.local:8080`.
//!
//! Alleen als tablet-toegang aan staat. Lukt het niet (bijv. poort 5353 bezet
//! of geblokkeerd), dan werkt Sterklicht gewoon verder via het IP-adres.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use sterklicht_lang::tr;

/// De naam waaronder Sterklicht te vinden is.
pub const HOST: &str = "sterklicht.local";
const SERVICE: &str = "_http._tcp.local.";
const NAME: &str = "Sterklicht";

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
        let info =
            ServiceInfo::new(SERVICE, NAME, &format!("{HOST}."), "", port, &[("path", "/")][..])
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

/// Zoekt lichttafels die zich hier aankondigen: hun adressen, bijv. `10.0.0.5:8080`.
pub fn find(wait: Duration) -> Result<Vec<String>, String> {
    let daemon =
        ServiceDaemon::new().map_err(|e| tr!("mDNS starten: {e}" => "starting mDNS: {e}"))?;
    let _ = daemon.disable_interface(mdns_sd::IfKind::IPv6);
    let events = daemon.browse(SERVICE).map_err(|e| format!("mDNS: {e}"))?;
    let end = Instant::now() + wait;
    let mut found = BTreeSet::new();
    while let Ok(event) = events.recv_deadline(end) {
        if let ServiceEvent::ServiceResolved(s) = event {
            // Zijn er twee, dan heet de tweede "Sterklicht (2)".
            if s.get_fullname().starts_with(NAME) {
                found.extend(
                    s.get_addresses_v4()
                        .into_iter()
                        .filter(|ip| !ip.is_loopback())
                        .map(|ip| format!("{ip}:{}", s.get_port())),
                );
            }
        }
    }
    let _ = daemon.shutdown();
    Ok(found.into_iter().collect())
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
