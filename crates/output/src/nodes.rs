//! Art-Net-nodes in het netwerk vinden (ArtPoll / ArtPollReply) en instellen
//! (ArtAddress): naam en de universe van elke uitgang.
//!
//! Een node antwoordt op een ArtPoll naar UDP-poort 6454 van de afzender.
//! Daarom luistert het zoeken zelf op 6454, met SO_REUSEADDR zodat andere
//! Art-Net-software op dezelfde computer kan blijven draaien.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use socket2::{Domain, Protocol, Socket, Type};

use crate::artnet::ARTNET_PORT;

const ID: &[u8; 8] = b"Art-Net\0";
const OP_POLL: u16 = 0x2000;
const OP_POLL_REPLY: u16 = 0x2100;
const OP_ADDRESS: u16 = 0x6000;
/// Kortste ArtPollReply die we nog begrijpen (tot en met SwOut).
const MIN_REPLY: usize = 194;
/// Lengte van een ArtAddress-pakket.
pub const ADDRESS_LEN: usize = 107;

/// Eén uitgang (of ingang) van een node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NodePort {
    /// 0..=3 binnen deze node.
    pub index: u8,
    /// Kan DMX naar buiten sturen (een uitgang naar de lampen).
    pub output: bool,
    /// Kan DMX ontvangen (een ingang).
    pub input: bool,
    /// Sterklicht-universe van de uitgang (Port-Address + 1).
    pub universe: u16,
    /// De node meldt dat er nu DMX over deze uitgang gaat.
    pub active: bool,
}

/// Een gevonden node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Node {
    pub ip: Ipv4Addr,
    /// Bij nodes met meer dan 4 poorten: welk blok van 4 dit is (1 = de eerste).
    pub bind_index: u8,
    pub short_name: String,
    pub long_name: String,
    /// Statusmelding van de node zelf.
    pub report: String,
    pub mac: Option<String>,
    /// Firmwareversie.
    pub version: u16,
    /// Fabrikantcode (ESTA), 0 als onbekend.
    pub esta: u16,
    pub ports: Vec<NodePort>,
}

/// Het ArtPoll-pakket waarmee je nodes vraagt zich te melden.
pub fn build_artpoll() -> [u8; 14] {
    let mut p = [0u8; 14];
    p[0..8].copy_from_slice(ID);
    p[8..10].copy_from_slice(&OP_POLL.to_le_bytes());
    p[10..12].copy_from_slice(&14u16.to_be_bytes());
    p[12] = 0; // Flags: alleen antwoorden op deze vraag
    p[13] = 0; // DiagPriority
    p
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// Leest een ArtPollReply. Andere pakketten geven `None`.
pub fn parse_artpollreply(b: &[u8]) -> Option<Node> {
    if b.len() < MIN_REPLY || &b[0..8] != ID {
        return None;
    }
    if u16::from_le_bytes([b[8], b[9]]) != OP_POLL_REPLY {
        return None;
    }
    let ip = Ipv4Addr::new(b[10], b[11], b[12], b[13]);
    let version = u16::from_be_bytes([b[16], b[17]]);
    let (net, sub) = (b[18] & 0x7f, b[19] & 0x0f);
    let esta = u16::from_le_bytes([b[24], b[25]]);
    let short_name = text(&b[26..44]);
    let long_name = text(&b[44..108]);
    let report = text(&b[108..172]);
    let num = u16::from_be_bytes([b[172], b[173]]).min(4) as usize;
    let mut ports = Vec::new();
    for i in 0..num {
        let kind = b[174 + i];
        let good_out = b[182 + i];
        let sw_out = b[190 + i] & 0x0f;
        let address = (net as u16) << 8 | (sub as u16) << 4 | sw_out as u16;
        ports.push(NodePort {
            index: i as u8,
            output: kind & 0x80 != 0,
            input: kind & 0x40 != 0,
            universe: address + 1,
            active: good_out & 0x80 != 0,
        });
    }
    let mac = (b.len() >= 207 && b[201..207].iter().any(|x| *x != 0))
        .then(|| b[201..207].iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":"));
    let bind_index = if b.len() > 211 { b[211].max(1) } else { 1 };
    Some(Node { ip, bind_index, short_name, long_name, report, mac, version, esta, ports })
}

/// Wat je aan een node wilt veranderen. `None` = laten zoals het is.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct NodeChange {
    #[serde(default)]
    pub short_name: Option<String>,
    #[serde(default)]
    pub long_name: Option<String>,
    /// Sterklicht-universe per uitgang (1 = Port-Address 0).
    #[serde(default)]
    pub universes: Vec<Option<u16>>,
}

/// Bouwt een ArtAddress-pakket. Alle uitgangen van één node delen Net en
/// Sub-Net, dus de gekozen universes moeten in hetzelfde blok van 16 liggen.
pub fn build_artaddress(bind_index: u8, change: &NodeChange) -> Result<[u8; ADDRESS_LEN], String> {
    let mut p = [0u8; ADDRESS_LEN];
    p[0..8].copy_from_slice(ID);
    p[8..10].copy_from_slice(&OP_ADDRESS.to_le_bytes());
    p[10..12].copy_from_slice(&14u16.to_be_bytes());
    p[12] = 0x7f; // Net: niet veranderen
    p[13] = bind_index.max(1);
    let put = |dst: &mut [u8], s: &str| {
        let bytes: Vec<u8> =
            s.chars().filter(|c| c.is_ascii() && !c.is_control()).map(|c| c as u8).collect();
        let n = bytes.len().min(dst.len() - 1);
        dst[..n].copy_from_slice(&bytes[..n]);
    };
    if let Some(s) = change.short_name.as_deref().filter(|s| !s.trim().is_empty()) {
        put(&mut p[14..32], s.trim());
    }
    if let Some(s) = change.long_name.as_deref().filter(|s| !s.trim().is_empty()) {
        put(&mut p[32..96], s.trim());
    }
    p[96..100].fill(0x7f); // SwIn: niet veranderen
    p[100..104].fill(0x7f); // SwOut: niet veranderen
    p[104] = 0x7f; // Sub-Net: niet veranderen
    p[105] = 0xff; // AcnPriority: niet veranderen
    p[106] = 0; // geen commando
    let chosen: Vec<(usize, u16)> = change
        .universes
        .iter()
        .take(4)
        .enumerate()
        .filter_map(|(i, u)| u.map(|u| (i, u)))
        .collect();
    if let Some(&(_, first)) = chosen.first() {
        for &(_, u) in &chosen {
            if !(1..=32768).contains(&u) {
                return Err(
                    tr!("universe {u} kan niet (1 t/m 32768)" => "universe {u} is not possible (1 to 32768)"),
                );
            }
        }
        let block = (first - 1) >> 4;
        if chosen.iter().any(|&(_, u)| (u - 1) >> 4 != block) {
            let lo = block * 16 + 1;
            return Err(tr!(
                "alle uitgangen van één node moeten in hetzelfde blok van 16 universes liggen \
                 (bijv. {lo} t/m {})" => "all outputs of one node must be in the same block of 16 universes (e.g. {lo} to {})",
                lo + 15
            ));
        }
        let address = block << 4;
        p[12] = 0x80 | ((address >> 8) & 0x7f) as u8;
        p[104] = 0x80 | ((address >> 4) & 0x0f) as u8;
        for (i, u) in chosen {
            p[100 + i] = 0x80 | ((u - 1) & 0x0f) as u8;
        }
    }
    Ok(p)
}

pub(crate) fn reusable(ip: Ipv4Addr, port: u16) -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.bind(&SocketAddr::new(IpAddr::V4(ip), port).into())?;
    Ok(s.into())
}

/// Luistert op poort 6454 (op alle kaarten: antwoorden kunnen overal
/// binnenkomen). Houdt een ander programma die poort vast, dan een vrije
/// poort: veel nodes antwoorden ook naar de poort van de afzender.
pub(crate) fn listen_socket() -> io::Result<ReplySocket> {
    // Eerst melden, dan pas openen: zo laat de tijdcode de poort op tijd los.
    let user = PortUser::new();
    let socket = reusable(Ipv4Addr::UNSPECIFIED, ARTNET_PORT)
        .or_else(|_| reusable(Ipv4Addr::UNSPECIFIED, 0))?;
    Ok(ReplySocket { socket, _user: user })
}

/// Hoeveel zoekacties er nu op antwoorden van nodes wachten.
static PORT_USERS: AtomicUsize = AtomicUsize::new(0);

struct PortUser;

impl PortUser {
    fn new() -> Self {
        PORT_USERS.fetch_add(1, Ordering::SeqCst);
        PortUser
    }
}

impl Drop for PortUser {
    fn drop(&mut self) {
        PORT_USERS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Wacht er nu iets op antwoorden van nodes? Dan moet de tijdcode-ontvanger
/// de poort vrijlaten.
pub(crate) fn port_in_use() -> bool {
    PORT_USERS.load(Ordering::SeqCst) > 0
}

/// Een socket voor antwoorden van nodes; de poort telt als bezet zolang hij
/// bestaat.
pub(crate) struct ReplySocket {
    socket: UdpSocket,
    _user: PortUser,
}

impl std::ops::Deref for ReplySocket {
    type Target = UdpSocket;
    fn deref(&self) -> &UdpSocket {
        &self.socket
    }
}

/// Stuurt een ArtPoll naar `targets` en verzamelt `wait` lang de antwoorden.
/// Dezelfde node (IP en blok) komt maar één keer in de lijst.
pub fn discover(targets: &[Ipv4Addr], wait: Duration) -> io::Result<Vec<Node>> {
    let socket = listen_socket()?;
    socket.set_read_timeout(Some(Duration::from_millis(100)))?;
    let poll = build_artpoll();
    let mut sent = false;
    let mut last = None;
    for t in targets {
        match socket.send_to(&poll, SocketAddr::new(IpAddr::V4(*t), ARTNET_PORT)) {
            Ok(_) => sent = true,
            Err(e) => last = Some(e),
        }
    }
    if !sent {
        return Err(last.unwrap_or_else(|| {
            io::Error::other(tr("geen adres om te zoeken", "no address to search"))
        }));
    }
    let mut found: Vec<Node> = Vec::new();
    let end = Instant::now() + wait;
    let mut buf = [0u8; 1024];
    while Instant::now() < end {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                let Some(mut node) = parse_artpollreply(&buf[..n]) else { continue };
                // Sommige nodes vullen hun eigen IP niet in: neem de afzender.
                if node.ip.is_unspecified() {
                    if let IpAddr::V4(v4) = from.ip() {
                        node.ip = v4;
                    }
                }
                found.retain(|x| !(x.ip == node.ip && x.bind_index == node.bind_index));
                found.push(node);
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
    found.sort_by(|a, b| a.ip.cmp(&b.ip).then(a.bind_index.cmp(&b.bind_index)));
    Ok(found)
}

/// Stuurt een ArtAddress naar één node.
pub fn program(ip: Ipv4Addr, bind_index: u8, change: &NodeChange) -> Result<(), String> {
    let packet = build_artaddress(bind_index, change)?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket
        .send_to(&packet, SocketAddr::new(IpAddr::V4(ip), ARTNET_PORT))
        .map_err(|e| tr!("kon de node niet bereiken: {e}" => "could not reach the node: {e}"))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Tests die op poort 6454 luisteren, één tegelijk: met twee luisteraars
    /// op dezelfde poort krijgt maar één van beide het antwoord.
    #[cfg(target_os = "linux")]
    pub(crate) static PORT_6454: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Een ArtPollReply zoals een node met 2 uitgangen hem stuurt.
    pub(crate) fn reply(ip: [u8; 4], net: u8, sub: u8, sw_out: [u8; 2], name: &str) -> Vec<u8> {
        let mut b = vec![0u8; 239];
        b[0..8].copy_from_slice(ID);
        b[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
        b[10..14].copy_from_slice(&ip);
        b[14..16].copy_from_slice(&ARTNET_PORT.to_le_bytes());
        b[16..18].copy_from_slice(&0x0102u16.to_be_bytes());
        b[18] = net;
        b[19] = sub;
        b[24..26].copy_from_slice(&0x1234u16.to_le_bytes());
        b[26..26 + name.len()].copy_from_slice(name.as_bytes());
        b[44..54].copy_from_slice(b"Lange naam");
        b[108..120].copy_from_slice(b"#0001 [0001]");
        b[172..174].copy_from_slice(&2u16.to_be_bytes());
        b[174] = 0x80;
        b[175] = 0x80;
        b[182] = 0x80;
        b[190] = sw_out[0];
        b[191] = sw_out[1];
        b[201..207].copy_from_slice(&[0, 0x11, 0x22, 0x33, 0x44, 0x55]);
        b[211] = 1;
        b
    }

    #[test]
    fn artpoll_kop() {
        let p = build_artpoll();
        assert_eq!(&p[0..8], b"Art-Net\0");
        assert_eq!(&p[8..10], &[0x00, 0x20]);
        assert_eq!(&p[10..12], &[0, 14]);
    }

    #[test]
    fn antwoord_lezen() {
        let n = parse_artpollreply(&reply([2, 0, 0, 10], 0, 1, [0, 1], "Node A")).unwrap();
        assert_eq!(n.ip, Ipv4Addr::new(2, 0, 0, 10));
        assert_eq!(n.short_name, "Node A");
        assert_eq!(n.long_name, "Lange naam");
        assert_eq!(n.report, "#0001 [0001]");
        assert_eq!(n.mac.as_deref(), Some("00:11:22:33:44:55"));
        assert_eq!(n.version, 0x0102);
        assert_eq!(n.ports.len(), 2);
        // Sub-Net 1, uitgang 0 = Port-Address 16 = universe 17.
        assert_eq!(n.ports[0].universe, 17);
        assert_eq!(n.ports[1].universe, 18);
        assert!(n.ports[0].output && n.ports[0].active && !n.ports[1].active);
        assert!(parse_artpollreply(&build_artpoll()).is_none());
        assert!(parse_artpollreply(&[0u8; 300]).is_none());
    }

    #[test]
    fn artaddress_bouwen() {
        let c = NodeChange {
            short_name: Some("Brug".into()),
            long_name: None,
            universes: vec![Some(17), Some(18), None],
        };
        let p = build_artaddress(1, &c).unwrap();
        assert_eq!(p.len(), 107);
        assert_eq!(&p[8..10], &[0x00, 0x60]);
        assert_eq!(p[12], 0x80, "Net 0, programmeren");
        assert_eq!(p[13], 1);
        assert_eq!(&p[14..18], b"Brug");
        assert_eq!(p[32], 0, "lange naam blijft");
        assert_eq!(p[104], 0x81, "Sub-Net 1");
        assert_eq!(&p[100..104], &[0x80, 0x81, 0x7f, 0x7f]);
        assert_eq!(&p[96..100], &[0x7f; 4]);
        // Alleen een naam: universes blijven.
        let p =
            build_artaddress(1, &NodeChange { short_name: Some("X".into()), ..Default::default() })
                .unwrap();
        assert_eq!((p[12], p[104]), (0x7f, 0x7f));
        // Universes uit verschillende blokken kan niet.
        let bad = NodeChange { universes: vec![Some(1), Some(17)], ..Default::default() };
        assert!(build_artaddress(1, &bad).unwrap_err().contains("blok van 16"));
    }

    // Alleen op Linux: daar is het gedrag van SO_REUSEADDR met 127.0.0.2 vast.
    #[cfg(target_os = "linux")]
    #[test]
    fn zoeken_vindt_een_node() {
        let _lock = PORT_6454.lock().unwrap_or_else(|e| e.into_inner());
        // Nep-node op 127.0.0.2 die op een ArtPoll antwoordt naar poort 6454.
        let node = match reusable(Ipv4Addr::new(127, 0, 0, 2), ARTNET_PORT) {
            Ok(s) => s,
            Err(_) => return, // geen 127.0.0.2 op dit systeem
        };
        node.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let t = std::thread::spawn(move || {
            let mut buf = [0u8; 64];
            let (n, from) = node.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], &build_artpoll());
            let to = SocketAddr::new(from.ip(), ARTNET_PORT);
            node.send_to(&reply([127, 0, 0, 2], 0, 0, [0, 1], "Nep"), to).unwrap();
        });
        let found = discover(&[Ipv4Addr::new(127, 0, 0, 2)], Duration::from_millis(800)).unwrap();
        t.join().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].short_name, "Nep");
        assert_eq!(found[0].ports[1].universe, 2);
    }
}
