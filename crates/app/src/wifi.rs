//! Sterklicht OS: wifi voor internet (Beheer › Netwerk).
//!
//! Net als bij [`crate::osnet`] schrijft Sterklicht alleen een klein bestand
//! met de bewaarde netwerken; de diensten `sterklicht-wifi-*.service` (zie
//! `os/`) controleren dat en regelen de verbinding. DMX gaat niet via de wifi,
//! tenzij je de wifi zelf als netwerkkaart kiest: dat regelt het systeem met
//! aparte routes (`82-wifi.network`).

use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;
use sterklicht_lang::tr;

use serde::Serialize;

const FILE: &str = "/var/lib/sterklicht-os/netwerk/wifi";
/// Gevonden netwerken, zoals `wpa_cli scan_results` ze geeft.
const FOUND: &str = "/run/sterklicht-os/wifi-netwerken";
/// Waarom verbinden niet lukte (één woord).
const RESULT: &str = "/run/sterklicht-os/wifi-uitslag";
const UNIT_SET: &str = "sterklicht-wifi-instellen.service";
const UNIT_SCAN: &str = "sterklicht-wifi-zoeken.service";
/// Eerste regel van het bestand: wachten tot het bovenste netwerk verbonden is.
const WAIT: &str = "wacht";
/// Zo veel netwerken blijven bewaard (de oudste valt af).
const MAX_SAVED: usize = 20;

/// Beveiliging van een netwerk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    Open,
    /// Met een wachtwoord (WPA2 of WPA3).
    Password,
    /// Met een gebruikersnaam of verouderd (WEP): kan niet.
    Unsupported,
}

/// Een netwerk dat nu in de buurt is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// De naam als hexadecimale bytes: een naam hoeft geen geldige tekst te zijn.
    pub id: String,
    pub name: String,
    pub signal: i32,
    pub security: Security,
}

/// Een bewaard netwerk, zonder het wachtwoord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Known {
    pub id: String,
    pub name: String,
}

/// Stand van de wifi voor op het scherm. Wachtwoorden staan hier nooit in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Info {
    /// Draait dit op Sterklicht OS? Anders is er niets in te stellen.
    pub os: bool,
    /// Is er een wifi-kaart of wifi-stick?
    pub adapter: bool,
    /// Naam (hex) van het netwerk waar we nu op zitten.
    pub connected: Option<Known>,
    pub signal: Option<i32>,
    pub address: Option<Ipv4Addr>,
    /// Vast adres van een netwerkpoort die in hetzelfde netwerk zit als de wifi.
    pub clash: Option<Ipv4Addr>,
    pub known: Vec<Known>,
    pub found: Vec<Found>,
}

/// Een regel uit het bestand: naam (hex), wachtwoord en of de naam verborgen is.
#[derive(Clone, PartialEq, Eq)]
struct Saved {
    id: String,
    password: Option<String>,
    hidden: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// Is dit een netwerknaam (1 tot 32 bytes, als kleine hexletters)?
fn valid_id(id: &str) -> bool {
    unhex(id).is_some_and(|b| (1..=32).contains(&b.len()) && hex(&b) == id)
}

fn known(id: &str) -> Known {
    let name = String::from_utf8_lossy(&unhex(id).unwrap_or_default()).into_owned();
    Known { id: id.into(), name }
}

/// Namen zoals `wpa_cli` en `iw` ze schrijven: `\xc3\xa9`, `\\`, `\"`.
fn unescape(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 == b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        let code = b.get(i + 2..i + 4).and_then(|h| std::str::from_utf8(h).ok());
        if let (b'x', Some(Ok(v))) = (b[i + 1], code.map(|h| u8::from_str_radix(h, 16))) {
            out.push(v);
            i += 4;
            continue;
        }
        out.push(match b[i + 1] {
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'e' => 27,
            c => c,
        });
        i += 2;
    }
    out
}

fn security(flags: &str) -> Security {
    if flags.contains("PSK") || flags.contains("SAE") {
        Security::Password
    } else if flags.contains("EAP")
        || flags.contains("WEP")
        || (flags.contains("OWE") && !flags.contains("OWE-TRANS"))
    {
        Security::Unsupported
    } else {
        Security::Open
    }
}

/// Zoekresultaat: elke naam één keer, met het sterkste signaal, sterkste boven.
fn parse_found(text: &str) -> Vec<Found> {
    let mut list: Vec<Found> = Vec::new();
    for l in text.lines() {
        let p: Vec<&str> = l.splitn(5, '\t').collect();
        let [_, _, signal, flags, ssid] = p[..] else { continue };
        let Ok(signal) = signal.parse::<i32>() else { continue };
        let bytes = unescape(ssid);
        // Een verborgen netwerk stuurt een lege naam of alleen nullen.
        if bytes.len() > 32 || bytes.iter().all(|b| *b == 0) {
            continue;
        }
        let Known { id, name } = known(&hex(&bytes));
        let found = Found { id, name, signal, security: security(flags) };
        match list.iter_mut().find(|f| f.id == found.id) {
            Some(f) if f.signal < signal => *f = found,
            Some(_) => {}
            None => list.push(found),
        }
    }
    list.sort_by(|a, b| b.signal.cmp(&a.signal).then(a.name.cmp(&b.name)));
    list
}

/// Naam (hex) en signaal uit `iw dev … link`.
fn parse_link(text: &str) -> Option<(String, Option<i32>)> {
    let get = |k: &str| text.lines().find_map(|l| l.trim_start().strip_prefix(k));
    let id = hex(&unescape(get("SSID: ")?));
    let signal = get("signal: ").and_then(|s| s.split(' ').next()?.parse().ok());
    Some((id, signal))
}

fn parse(text: &str) -> Vec<Saved> {
    let line = |l: &str| {
        let p: Vec<&str> = l.split(' ').collect();
        let [id, kind, pw, hidden] = p[..] else { return None };
        let password = match kind {
            "open" => None,
            "wpa" => Some(String::from_utf8(unhex(pw)?).ok()?),
            _ => return None,
        };
        valid_id(id).then(|| Saved { id: id.into(), password, hidden: hidden == "1" })
    };
    text.lines().filter_map(line).collect()
}

fn format(list: &[Saved], wait: bool) -> String {
    let mut out = if wait { format!("{WAIT}\n") } else { String::new() };
    for s in list {
        let (kind, pw) = match &s.password {
            Some(p) => ("wpa", hex(p.as_bytes())),
            None => ("open", "-".into()),
        };
        out += &format!("{} {kind} {pw} {}\n", s.id, u8::from(s.hidden));
    }
    out
}

/// Zet een netwerk bovenaan de lijst. Zonder wachtwoord blijft een bewaard
/// wachtwoord gelden; `open`: het netwerk heeft er geen.
fn add(
    mut list: Vec<Saved>,
    id: &str,
    password: Option<String>,
    open: bool,
    hidden: bool,
) -> Result<Vec<Saved>, String> {
    if !valid_id(id) {
        return Err(tr(
            "de naam van het netwerk moet 1 tot 32 tekens zijn",
            "the network name must be 1 to 32 characters",
        )
        .into());
    }
    let old = list.iter().position(|s| s.id == id).map(|i| list.remove(i));
    let hidden = hidden || old.as_ref().is_some_and(|o| o.hidden);
    let password = match password {
        _ if open => None,
        Some(p) => Some(p),
        None => match old {
            Some(o) if o.password.is_some() => o.password,
            _ => {
                return Err(tr("vul het wachtwoord in", "enter the password").into());
            }
        },
    };
    if let Some(p) = &password {
        if !(8..=63).contains(&p.len()) || !p.bytes().all(|b| (0x20..0x7f).contains(&b)) {
            return Err(tr(
                "een wifi-wachtwoord heeft 8 tot 63 gewone letters, cijfers en leestekens",
                "a Wi-Fi password has 8 to 63 plain letters, digits and punctuation marks",
            )
            .into());
        }
    }
    list.insert(0, Saved { id: id.into(), password, hidden });
    list.truncate(MAX_SAVED);
    Ok(list)
}

fn load() -> Vec<Saved> {
    std::fs::read_to_string(FILE).map(|t| parse(&t)).unwrap_or_default()
}

/// Bewaart de lijst; alleen leesbaar voor Sterklicht zelf (er staan wachtwoorden in).
fn write(list: &[Saved], wait: bool) -> Result<(), String> {
    use std::io::Write;
    let path = Path::new(FILE);
    let tmp = path.with_extension("nieuw");
    let save = || -> std::io::Result<()> {
        let _ = std::fs::remove_file(&tmp);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut f = options.open(&tmp)?;
        f.write_all(format(list, wait).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    save().map_err(
        |e| tr!("kan de instelling niet bewaren: {e}" => "cannot save the setting: {e}"),
    )?;
    sterklicht_show::file::sync_dir(path);
    Ok(())
}

/// De wifi-kaart van deze computer. Een stick gaat voor een ingebouwde kaart:
/// die steek je er met een reden in. (Zelfde keuze als in `os/…/wifi`.)
fn adapter() -> Option<String> {
    let mut list: Vec<(bool, String)> = std::fs::read_dir("/sys/class/net")
        .ok()?
        .flatten()
        .filter(|e| e.path().join("wireless").exists())
        .map(|e| {
            let device = std::fs::canonicalize(e.path().join("device")).unwrap_or_default();
            let usb = device.to_string_lossy().contains("/usb");
            (!usb, e.file_name().to_string_lossy().to_string())
        })
        .collect();
    list.sort();
    list.into_iter().next().map(|(_, name)| name)
}

fn address(name: &str) -> Option<Ipv4Addr> {
    crate::network::list_interfaces().into_iter().find(|i| i.name == name).map(|i| i.ip)
}

pub fn info() -> Info {
    if crate::update::os_version().is_none() {
        return Info::default();
    }
    let known_list = load().iter().map(|s| known(&s.id)).collect();
    let Some(name) = adapter() else {
        return Info { os: true, known: known_list, ..Default::default() };
    };
    let link = std::process::Command::new("iw")
        .args(["dev", &name, "link"])
        .output()
        .ok()
        .and_then(|o| parse_link(&String::from_utf8_lossy(&o.stdout)));
    let address = link.as_ref().and_then(|_| address(&name));
    let clash = address.and_then(|a| {
        let fixed = crate::osnet::ports().into_iter().filter_map(|p| p.fixed);
        fixed.into_iter().find(|f| f.covers(a)).map(|f| f.ip)
    });
    Info {
        os: true,
        adapter: true,
        signal: link.as_ref().and_then(|l| l.1),
        connected: link.map(|l| known(&l.0)),
        address,
        clash,
        known: known_list,
        found: std::fs::read_to_string(FOUND).map(|t| parse_found(&t)).unwrap_or_default(),
    }
}

/// Zoekt netwerken in de buurt (blokkeert een paar seconden).
pub fn scan() -> Result<(), String> {
    crate::update::run_unit(UNIT_SCAN).map_err(|_| {
        tr(
            "zoeken lukt nu niet; probeer het zo nog eens",
            "searching does not work right now; try again in a moment",
        )
        .into()
    })
}

/// Verbindt met een netwerk en wacht tot dat gelukt is (blokkeert). Lukt het
/// niet, dan komt de vorige lijst terug en daarmee ook de vorige verbinding.
pub fn join(id: &str, password: Option<String>, hidden: bool) -> Result<(), String> {
    let name = adapter().ok_or(tr("er is geen wifi gevonden", "no Wi-Fi was found"))?;
    let old = load();
    let found = std::fs::read_to_string(FOUND).map(|t| parse_found(&t)).unwrap_or_default();
    let found = found.iter().find(|f| f.id == id).map(|f| f.security);
    if found == Some(Security::Unsupported) {
        return Err(tr(
            "dit soort beveiliging kan Sterklicht OS niet aan",
            "Sterklicht OS does not support this type of security",
        )
        .into());
    }
    // Een zelf ingetypt netwerk zonder wachtwoord is open.
    let open = match found {
        Some(s) => s == Security::Open,
        None => hidden && password.is_none(),
    };
    let new = add(old.clone(), id, password, open, hidden)?;
    write(&new, true)?;
    let result = crate::update::run_unit(UNIT_SET);
    if let Err(e) = result {
        let why = std::fs::read_to_string(RESULT).unwrap_or_default();
        let _ = write(&old, false);
        let _ = crate::update::run_unit(UNIT_SET);
        return Err(match why.trim() {
            "wachtwoord" => tr(
                "geen verbinding; waarschijnlijk klopt het wachtwoord niet",
                "no connection; the password is probably wrong",
            )
            .into(),
            "niet-gevonden" => tr(
                "het netwerk is niet gevonden of het signaal is te zwak",
                "the network was not found or the signal is too weak",
            )
            .into(),
            _ => tr!("de wifi kan niet worden ingesteld: {e}" => "the Wi-Fi cannot be set up: {e}"),
        });
    }
    let _ = write(&new, false);
    for _ in 0..40 {
        if address(&name).is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(tr(
        "verbonden, maar de router geeft nog geen adres",
        "connected, but the router has not given an address yet",
    )
    .into())
}

/// Vergeet een bewaard netwerk; was de lichttafel ermee verbonden, dan stopt dat.
pub fn forget(id: &str) -> Result<(), String> {
    let mut list = load();
    list.retain(|s| s.id != id);
    write(&list, false)?;
    crate::update::run_unit(UNIT_SET).map_err(
        |e| tr!("de wifi kan niet worden ingesteld: {e}" => "the Wi-Fi cannot be set up: {e}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCAN: &str = "aa:bb:cc:dd:ee:01\t2437\t-70\t[WPA2-PSK-CCMP][ESS]\tThuis\n\
        aa:bb:cc:dd:ee:02\t5180\t-52\t[WPA2-PSK+SAE-CCMP][ESS]\tThuis\n\
        aa:bb:cc:dd:ee:03\t2412\t-40\t[ESS]\tCaf\\xc3\\xa9 \\\"Ster\\\"\n\
        aa:bb:cc:dd:ee:04\t2412\t-45\t[WPA2-EAP-CCMP][ESS]\tSchool\n\
        aa:bb:cc:dd:ee:05\t2412\t-45\t[WPA2-PSK-CCMP][ESS]\t\n\
        aa:bb:cc:dd:ee:06\t2412\t-45\t[WPA2-PSK-CCMP][ESS]\t\\x00\\x00\nonzin\n";

    #[test]
    fn gevonden_netwerken() {
        let l = parse_found(SCAN);
        let names: Vec<_> = l.iter().map(|f| (f.name.as_str(), f.signal, f.security)).collect();
        assert_eq!(
            names,
            [
                ("Café \"Ster\"", -40, Security::Open),
                ("School", -45, Security::Unsupported),
                ("Thuis", -52, Security::Password),
            ]
        );
    }

    #[test]
    fn verbinding_uitlezen() {
        let t = "Connected to aa:bb:cc:dd:ee:01 (on wlan0)\n\tSSID: Mijn \\x5cnet\n\tfreq: 5180.0\n\tsignal: -52 dBm\n";
        assert_eq!(parse_link(t), Some((hex(b"Mijn \\net"), Some(-52))));
        assert_eq!(parse_link("Not connected.\n"), None);
    }

    #[test]
    fn bestand_heen_en_terug() {
        let l = add(vec![], &hex(b"Thuis"), Some("ge\"heim #1".into()), false, false).unwrap();
        let l = add(l, &hex(b"Gast"), None, true, true).unwrap();
        let text = format(&l, true);
        assert_eq!(text, "wacht\n47617374 open - 1\n5468756973 wpa 6765226865696d202331 0\n");
        assert!(parse(&text) == l);
        assert!(parse("zz open - 0\n5468756973 wep 00 0\n").is_empty());
    }

    #[test]
    fn bewaard_wachtwoord_blijft_gelden() {
        let l = add(vec![], &hex(b"A"), Some("wachtwoord".into()), false, false).unwrap();
        let l = add(l, &hex(b"B"), None, true, false).unwrap();
        let l = add(l, &hex(b"A"), None, false, false).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].id == hex(b"A") && l[0].password.as_deref() == Some("wachtwoord"));
    }

    #[test]
    fn verkeerde_invoer() {
        let try_pw =
            |p: Option<&str>| add(vec![], &hex(b"A"), p.map(str::to_string), false, false).is_err();
        assert!(try_pw(None));
        assert!(try_pw(Some("kort")));
        assert!(try_pw(Some("wachtwoord\nx")));
        assert!(try_pw(Some("wächtwoord")));
        assert!(try_pw(Some(&"x".repeat(64))));
        for id in ["", "4", "4G", "4A", &"41".repeat(33)] {
            assert!(add(vec![], id, None, true, false).is_err(), "{id}");
        }
    }
}
