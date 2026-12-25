//! Sterklicht OS: het IP-adres van de lichttafel zelf (Beheer › Netwerk).
//!
//! Sterklicht draait als gewone gebruiker en mag het netwerk niet zelf
//! veranderen. Het schrijft de vaste adressen in een klein bestand; een
//! systeemdienst (`sterklicht-netwerk.service`, zie `os/`) controleert dat en
//! geeft het door aan systemd-networkd. Zonder vast adres: automatisch (DHCP,
//! of 169.254.x.x zonder router).

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

const FILE: &str = "/var/lib/sterklicht-os/netwerk/poorten";
const UNIT: &str = "sterklicht-netwerk.service";

/// Een vast adres, zoals ingevuld in Beheer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixed {
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
    #[serde(default)]
    pub gateway: Option<Ipv4Addr>,
    #[serde(default)]
    pub dns: Option<Ipv4Addr>,
}

/// Een netwerkpoort van de lichttafel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Port {
    pub name: String,
    pub mac: String,
    /// Kabel erin en de andere kant staat aan.
    pub link: bool,
    /// Adressen die de poort nu heeft.
    pub addresses: Vec<Ipv4Addr>,
    /// Subnetmasker van het adres van de router: een goed begin voor een vast adres.
    pub mask: Option<Ipv4Addr>,
    /// Vast adres; `None` = automatisch.
    pub fixed: Option<Fixed>,
}

type Config = BTreeMap<String, Fixed>;

/// Aantal bits van een netmasker; `None` als het geen geldig masker is.
fn bits(mask: Ipv4Addr) -> Option<u32> {
    let m = u32::from(mask);
    (m.leading_ones() == m.count_ones()).then(|| m.count_ones())
}

fn mask(bits: u32) -> Option<Ipv4Addr> {
    (1..=32).contains(&bits).then(|| Ipv4Addr::from(u32::MAX << (32 - bits)))
}

fn same_net(a: Ipv4Addr, b: Ipv4Addr, mask: Ipv4Addr) -> bool {
    u32::from(a) & u32::from(mask) == u32::from(b) & u32::from(mask)
}

impl Fixed {
    /// Ligt dit adres in het netwerk van deze poort?
    pub fn covers(&self, ip: Ipv4Addr) -> bool {
        same_net(self.ip, ip, self.mask)
    }

    /// Klopt dit adres? Anders een melding voor op het scherm.
    pub fn check(&self) -> Result<(), String> {
        let Some(b) = bits(self.mask).filter(|b| (1..=30).contains(b)) else {
            return Err(
                tr!("{} is geen geldig subnetmasker" => "{} is not a valid subnet mask", self.mask),
            );
        };
        let ip = self.ip;
        if ip.is_loopback() || ip.is_multicast() || ip.octets()[0] == 0 || ip.octets()[0] >= 240 {
            return Err(
                tr!("{ip} kan geen adres van een computer zijn" => "{ip} cannot be the address of a computer"),
            );
        }
        let host = u32::from(ip) & !u32::from(self.mask);
        if host == 0 || host == !u32::from(self.mask) {
            return Err(
                tr!("{ip} is bij dit subnetmasker geen adres voor een computer" => "with this subnet mask, {ip} is not an address for a computer"),
            );
        }
        if let Some(g) = self.gateway {
            if g == ip {
                return Err(tr(
                    "de router kan niet hetzelfde adres hebben als de lichttafel",
                    "the router cannot have the same address as the desk",
                )
                .into());
            }
            if !same_net(g, ip, self.mask) {
                return Err(
                    tr!("router {g} ligt niet in hetzelfde netwerk als {ip}/{b}" => "router {g} is not on the same network as {ip}/{b}"),
                );
            }
        }
        if self.dns.is_some_and(|d| d.is_unspecified() || d.is_multicast() || d.is_broadcast()) {
            return Err(tr("het DNS-adres klopt niet", "the DNS address is not valid").into());
        }
        Ok(())
    }
}

fn parse(text: &str) -> Config {
    let line = |l: &str| {
        let mut p = l.split(' ');
        let mac = p.next()?.to_string();
        let (ip, b) = p.next()?.split_once('/')?;
        let opt = |s: &str| s.parse().ok();
        let fixed = Fixed {
            ip: ip.parse().ok()?,
            mask: mask(b.parse().ok()?)?,
            gateway: opt(p.next()?),
            dns: opt(p.next()?),
        };
        Some((mac, fixed))
    };
    text.lines().filter_map(line).collect()
}

fn format(config: &Config) -> String {
    let opt = |a: Option<Ipv4Addr>| a.map_or("-".to_string(), |a| a.to_string());
    config
        .iter()
        .map(|(mac, f)| {
            let b = bits(f.mask).unwrap_or(24);
            format!("{mac} {}/{b} {} {}\n", f.ip, opt(f.gateway), opt(f.dns))
        })
        .collect()
}

/// Nieuwe indeling met de wijziging erin; controleert ook de andere poorten.
fn change(mut config: Config, mac: &str, fixed: Option<Fixed>) -> Result<Config, String> {
    config.remove(mac);
    if let Some(f) = fixed {
        f.check()?;
        let overlap = |o: &Fixed| same_net(o.ip, f.ip, o.mask) || same_net(o.ip, f.ip, f.mask);
        if let Some(o) = config.values().find(|o| overlap(o)) {
            return Err(tr!(
                "een andere netwerkpoort zit al in dit netwerk ({}); geef elke poort een eigen netwerk" => "another network port is already on this network ({}); give each port its own network",
                o.ip
            ));
        }
        config.insert(mac.to_string(), f);
    }
    Ok(config)
}

fn load() -> Config {
    std::fs::read_to_string(FILE).map(|t| parse(&t)).unwrap_or_default()
}

/// Het subnetmasker dat een poort nu heeft; niet dat van 169.254.x.x, want dat
/// zegt niets over het netwerk waar de lichttafel in hoort.
fn current_mask(name: &str) -> Option<Ipv4Addr> {
    if_addrs::get_if_addrs().ok()?.into_iter().filter(|i| i.name == name).find_map(|i| {
        match i.addr {
            if_addrs::IfAddr::V4(v4) if !v4.ip.is_link_local() => Some(v4.netmask),
            _ => None,
        }
    })
}

/// De bedrade netwerkpoorten van deze computer (alleen op Sterklicht OS).
pub fn ports() -> Vec<Port> {
    if crate::update::os_version().is_none() {
        return Vec::new();
    }
    let config = load();
    let all = crate::network::list_interfaces();
    let read = |p: &Path, f: &str| {
        std::fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default()
    };
    let Ok(dir) = std::fs::read_dir("/sys/class/net") else { return Vec::new() };
    let mut list: Vec<Port> = dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            // Alleen echte netwerkkaarten met kabel (type 1 = Ethernet).
            if !p.join("device").exists() || p.join("wireless").exists() || read(&p, "type") != "1"
            {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let mac = read(&p, "address");
            Some(Port {
                link: read(&p, "carrier") == "1",
                mask: current_mask(&name),
                addresses: all.iter().filter(|i| i.name == name).map(|i| i.ip).collect(),
                fixed: config.get(&mac).cloned(),
                name,
                mac,
            })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// Zet een poort op een vast adres of terug op automatisch, en wacht tot het
/// nieuwe adres er is (blokkeert: roep aan vanuit een thread). Geeft de oude
/// adressen en het nieuwe adres, zodat de DMX-uitgang mee kan verhuizen.
pub fn apply(mac: &str, fixed: Option<Fixed>) -> Result<(Vec<Ipv4Addr>, Option<Ipv4Addr>), String> {
    let before = ports().into_iter().find(|p| p.mac == mac).ok_or(tr(
        "deze netwerkpoort is er niet (meer)",
        "this network port does not exist (any more)",
    ))?;
    let old = load();
    let new = change(old.clone(), mac, fixed.clone())?;
    write(&new)?;
    if let Err(e) = crate::update::run_unit(UNIT) {
        // Niet gelukt: ook bij de volgende start niet alsnog doorvoeren.
        let _ = write(&old);
        return Err(
            tr!("het netwerk kan niet worden ingesteld: {e}" => "the network cannot be set up: {e}"),
        );
    }
    let current =
        || ports().into_iter().find(|p| p.mac == mac).map(|p| p.addresses).unwrap_or_default();
    for _ in 0..32 {
        std::thread::sleep(Duration::from_millis(250));
        let now = current();
        match &fixed {
            Some(f) if now.contains(&f.ip) => return Ok((before.addresses, Some(f.ip))),
            Some(_) => {}
            // Automatisch: een adres van de router gaat voor 169.254.x.x.
            None => {
                let was = before.fixed.as_ref().map(|f| f.ip);
                let found = now.iter().find(|a| !a.is_link_local() && Some(**a) != was);
                if let Some(a) = found {
                    return Ok((before.addresses, Some(*a)));
                }
            }
        }
    }
    match fixed {
        Some(f) => Err(
            tr!("het adres {} is ingesteld, maar nog niet actief" => "the address {} has been set, but is not active yet", f.ip),
        ),
        None => Ok((before.addresses, current().first().copied())),
    }
}

fn write(config: &Config) -> Result<(), String> {
    let path = Path::new(FILE);
    let tmp = path.with_extension("nieuw");
    sterklicht_show::file::write_synced(&tmp, format(config).as_bytes())
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(
            |e| tr!("kan de instelling niet bewaren: {e}" => "cannot save the setting: {e}"),
        )?;
    sterklicht_show::file::sync_dir(path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(ip: &str, mask: &str) -> Fixed {
        Fixed { ip: ip.parse().unwrap(), mask: mask.parse().unwrap(), gateway: None, dns: None }
    }

    #[test]
    fn geldige_en_ongeldige_adressen() {
        assert!(fixed("2.0.0.1", "255.0.0.0").check().is_ok());
        assert!(fixed("10.0.0.5", "255.255.255.0").check().is_ok());
        for (ip, mask) in [
            ("10.0.0.5", "255.0.255.0"),
            ("10.0.0.5", "0.0.0.0"),
            ("10.0.0.5", "255.255.255.255"),
            ("10.0.0.0", "255.255.255.0"),
            ("10.0.0.255", "255.255.255.0"),
            ("127.0.0.1", "255.0.0.0"),
            ("239.255.0.1", "255.0.0.0"),
            ("0.0.0.5", "255.0.0.0"),
        ] {
            assert!(fixed(ip, mask).check().is_err(), "{ip} {mask}");
        }
    }

    #[test]
    fn router_moet_in_het_netwerk_liggen() {
        let mut f = fixed("192.168.1.20", "255.255.255.0");
        f.gateway = Some(Ipv4Addr::new(192, 168, 1, 1));
        assert!(f.check().is_ok());
        f.gateway = Some(Ipv4Addr::new(192, 168, 2, 1));
        assert!(f.check().unwrap_err().contains("router"));
        f.gateway = Some(f.ip);
        assert!(f.check().is_err());
    }

    #[test]
    fn bestand_heen_en_terug() {
        let mut f = fixed("192.168.1.20", "255.255.255.0");
        f.gateway = Some(Ipv4Addr::new(192, 168, 1, 1));
        let c = change(Config::new(), "aa:bb:cc:dd:ee:01", Some(f)).unwrap();
        let c = change(c, "aa:bb:cc:dd:ee:02", Some(fixed("2.0.0.1", "255.0.0.0"))).unwrap();
        let text = format(&c);
        assert_eq!(
            text,
            "aa:bb:cc:dd:ee:01 192.168.1.20/24 192.168.1.1 -\naa:bb:cc:dd:ee:02 2.0.0.1/8 - -\n"
        );
        assert_eq!(parse(&text), c);
        let c = change(c, "aa:bb:cc:dd:ee:01", None).unwrap();
        assert_eq!(c.len(), 1, "terug naar automatisch haalt de regel weg");
        assert!(parse("onzin\nx y z\n").is_empty());
    }

    #[test]
    fn twee_poorten_in_hetzelfde_netwerk_kan_niet() {
        let c = change(Config::new(), "a", Some(fixed("10.0.0.5", "255.255.255.0"))).unwrap();
        assert!(change(c.clone(), "b", Some(fixed("10.0.0.6", "255.0.0.0"))).is_err());
        assert!(change(c.clone(), "b", Some(fixed("10.0.1.6", "255.255.255.0"))).is_ok());
        assert!(change(c, "a", Some(fixed("10.0.0.6", "255.255.255.0"))).is_ok(), "zelfde poort");
    }
}
