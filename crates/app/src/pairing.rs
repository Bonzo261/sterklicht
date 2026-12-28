//! Tablets koppelen.
//!
//! Een apparaat dat niet deze computer zelf is, krijgt pas toegang als iemand
//! het op de lichttafel heeft goedgekeurd. Zo gaat het:
//!
//! 1. De tablet opent het adres en krijgt de pagina "Koppelen" met een code
//!    van vier cijfers.
//! 2. Op de lichttafel verschijnt "Tablet wil koppelen", met dezelfde code.
//!    Klopt de code, dan druk je op Toestaan.
//! 3. De tablet krijgt een geheime sleutel als cookie en kan voortaan meteen
//!    bedienen. In Beheer kun je de koppeling weer intrekken.
//!
//! De sleutels staan in het instellingenbestand.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

/// Naam van de cookie met de sleutel.
pub const COOKIE: &str = "sterklicht-tablet";
/// Zoveel verzoeken mogen tegelijk wachten.
const MAX_PENDING: usize = 4;
/// Zolang blijft een verzoek staan.
const PENDING_TTL: Duration = Duration::from_secs(5 * 60);

/// Een goedgekeurde tablet (bewaard in de instellingen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Kort, openbaar kenmerk (voor intrekken).
    pub id: String,
    pub name: String,
    /// Geheime sleutel; staat in de cookie van de tablet.
    pub token: String,
    /// Wanneer gekoppeld, bijv. "2026-12-07_18-05-09".
    pub added: String,
    /// Wat deze tablet mag.
    #[serde(default, skip_serializing_if = "Access::is_full")]
    pub access: Access,
}

/// Rechten van een tablet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Alles wat de tabletschermen kunnen: toetsen, stellen, cues.
    #[default]
    Full,
    /// Alleen afspelen: GO, Back, Pause, naar een cue, faders, grandmaster,
    /// blackout en de rook-noodstop.
    Play,
    /// Alleen de scèneknoppen: aan, uit, wisselen en de felheid.
    Scenes,
    /// Alleen meekijken.
    View,
}

impl Access {
    pub fn is_full(&self) -> bool {
        *self == Access::Full
    }
}

/// Voor de schermen: zonder de geheime sleutel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub added: String,
    /// Nu verbonden?
    pub online: bool,
    pub access: Access,
}

/// Een tablet die wacht op goedkeuring.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub id: String,
    pub name: String,
    pub code: String,
    pub ip: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    /// Goedgekeurd: de sleutel gaat één keer naar de tablet.
    Approved(String),
    Denied,
    /// Onbekend of verlopen.
    Gone,
}

struct Pending {
    req: Request,
    created: Instant,
    state: State,
}

#[derive(Clone, Default)]
pub struct Pairing {
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    /// Hoeveel verbindingen elke tablet nu open heeft.
    online: Arc<Mutex<HashMap<String, usize>>>,
}

/// `n` willekeurige bytes als hex.
pub fn random_hex(n: usize) -> String {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).expect("toevalsgenerator van het systeem");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_code() -> String {
    let n = u32::from_str_radix(&random_hex(4), 16).unwrap_or(0) % 10_000;
    format!("{n:04}")
}

/// Is dit de computer zelf?
pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback(),
        IpAddr::V6(v) => v.is_loopback() || v.to_ipv4_mapped().is_some_and(|v| v.is_loopback()),
    }
}

/// Een nette, korte naam van wat de tablet zelf opgeeft.
pub fn clean_name(name: &str) -> String {
    let n: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let n = n.trim();
    if n.is_empty() {
        "Tablet".into()
    } else {
        n.to_string()
    }
}

impl Pairing {
    fn prune(map: &mut HashMap<String, Pending>) {
        map.retain(|_, p| p.created.elapsed() < PENDING_TTL);
    }

    /// Een tablet vraagt om te koppelen.
    pub fn request(&self, name: &str, ip: IpAddr) -> Result<Request, String> {
        let mut map = self.pending.lock().map_err(|_| tr("interne fout", "internal error"))?;
        Self::prune(&mut map);
        // Dezelfde tablet die opnieuw laadt: vervang zijn oude verzoek.
        let ip = ip.to_string();
        map.retain(|_, p| !(p.req.ip == ip && p.state == State::Waiting));
        if map.values().filter(|p| p.state == State::Waiting).count() >= MAX_PENDING {
            return Err(tr(
                "er wachten al te veel tablets op goedkeuring",
                "too many tablets are already waiting for approval",
            )
            .into());
        }
        let req = Request { id: random_hex(12), name: clean_name(name), code: random_code(), ip };
        map.insert(
            req.id.clone(),
            Pending { req: req.clone(), created: Instant::now(), state: State::Waiting },
        );
        Ok(req)
    }

    /// Hoe staat dit verzoek ervoor? Een goedgekeurd verzoek geeft de
    /// sleutel één keer en is daarna weg.
    pub fn poll(&self, id: &str) -> State {
        let Ok(mut map) = self.pending.lock() else { return State::Gone };
        Self::prune(&mut map);
        match map.get(id).map(|p| p.state.clone()) {
            None => State::Gone,
            Some(State::Waiting) => State::Waiting,
            Some(other) => {
                map.remove(id);
                other
            }
        }
    }

    /// Verzoeken die op de lichttafel moeten verschijnen.
    pub fn waiting(&self) -> Vec<Request> {
        let Ok(mut map) = self.pending.lock() else { return Vec::new() };
        Self::prune(&mut map);
        let mut list: Vec<_> = map
            .values()
            .filter(|p| p.state == State::Waiting)
            .map(|p| (p.created, p.req.clone()))
            .collect();
        list.sort_by_key(|(t, _)| *t);
        list.into_iter().map(|(_, r)| r).collect()
    }

    /// Toestaan: geeft het nieuwe apparaat terug (om te bewaren).
    pub fn approve(&self, id: &str) -> Result<Device, String> {
        let mut map = self.pending.lock().map_err(|_| tr("interne fout", "internal error"))?;
        let p = map.get_mut(id).filter(|p| p.state == State::Waiting).ok_or(tr(
            "dit verzoek is verlopen; laat de tablet het opnieuw proberen",
            "this request has expired; let the tablet try again",
        ))?;
        let dev = Device {
            id: random_hex(4),
            name: p.req.name.clone(),
            token: random_hex(24),
            added: crate::show::timestamp(std::time::SystemTime::now()),
            access: Access::Full,
        };
        p.state = State::Approved(dev.token.clone());
        Ok(dev)
    }

    pub fn deny(&self, id: &str) {
        if let Ok(mut map) = self.pending.lock() {
            if let Some(p) = map.get_mut(id) {
                p.state = State::Denied;
            }
        }
    }

    /// Een verbinding van deze tablet gaat open (`true`) of dicht.
    pub fn connected(&self, device: &str, open: bool) {
        if let Ok(mut m) = self.online.lock() {
            let n = m.entry(device.to_string()).or_default();
            if open {
                *n += 1;
            } else {
                *n = n.saturating_sub(1);
            }
        }
    }

    pub fn infos(&self, devices: &[Device]) -> Vec<DeviceInfo> {
        let online = self.online.lock().map(|m| m.clone()).unwrap_or_default();
        devices
            .iter()
            .map(|d| DeviceInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                added: d.added.clone(),
                online: online.get(&d.id).copied().unwrap_or(0) > 0,
                access: d.access,
            })
            .collect()
    }
}

/// De sleutel uit de Cookie-header.
pub fn token_from_cookie(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

/// Welk gekoppeld apparaat hoort bij deze sleutel?
pub fn find<'a>(devices: &'a [Device], token: &str) -> Option<&'a Device> {
    // Vergelijk zonder vroeg te stoppen, zodat de tijd niets verraadt.
    devices.iter().find(|d| {
        d.token.len() == token.len()
            && d.token.bytes().zip(token.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn koppelen_goedkeuren_en_sleutel_een_keer() {
        let p = Pairing::default();
        let r = p.request("iPad van Sanne", ip("192.168.1.20")).unwrap();
        assert_eq!(r.code.len(), 4);
        assert_eq!(p.waiting(), vec![r.clone()]);
        assert_eq!(p.poll(&r.id), State::Waiting);
        let dev = p.approve(&r.id).unwrap();
        assert_eq!(dev.name, "iPad van Sanne");
        assert_eq!(dev.token.len(), 48);
        assert!(p.waiting().is_empty());
        assert_eq!(p.poll(&r.id), State::Approved(dev.token.clone()));
        assert_eq!(p.poll(&r.id), State::Gone, "de sleutel gaat maar één keer mee");
        assert!(p.approve(&r.id).is_err());
    }

    #[test]
    fn weigeren_opnieuw_en_te_veel() {
        let p = Pairing::default();
        let a = p.request("", ip("10.0.0.1")).unwrap();
        assert_eq!(a.name, "Tablet");
        // Zelfde tablet opnieuw: het oude verzoek vervalt.
        let a2 = p.request("A", ip("10.0.0.1")).unwrap();
        assert_eq!(p.poll(&a.id), State::Gone);
        p.deny(&a2.id);
        assert_eq!(p.poll(&a2.id), State::Denied);
        for i in 0..MAX_PENDING {
            p.request("x", ip(&format!("10.0.0.{}", 10 + i))).unwrap();
        }
        assert!(p.request("x", ip("10.0.0.99")).is_err());
    }

    #[test]
    fn cookie_en_lokaal() {
        assert_eq!(token_from_cookie("a=1; sterklicht-tablet=abc ; b=2"), Some("abc"));
        assert_eq!(token_from_cookie("sterklicht-tablet="), None);
        assert_eq!(token_from_cookie("x=y"), None);
        let devs = vec![Device {
            id: "1".into(),
            name: "T".into(),
            token: "abc".into(),
            added: String::new(),
            access: Access::Full,
        }];
        assert!(find(&devs, "abc").is_some());
        assert!(find(&devs, "abd").is_none() && find(&devs, "ab").is_none());
        assert!(
            is_local(ip("127.0.0.1")) && is_local(ip("::1")) && is_local(ip("::ffff:127.0.0.1"))
        );
        assert!(!is_local(ip("192.168.1.5")));
        assert_eq!(clean_name("  iPad\n\u{7}  "), "iPad");
    }

    #[test]
    fn online_telt_verbindingen() {
        let p = Pairing::default();
        let devs = vec![Device {
            id: "d".into(),
            name: "T".into(),
            token: "t".into(),
            added: String::new(),
            access: Access::Full,
        }];
        p.connected("d", true);
        p.connected("d", true);
        p.connected("d", false);
        assert!(p.infos(&devs)[0].online);
        p.connected("d", false);
        assert!(!p.infos(&devs)[0].online);
    }
}
