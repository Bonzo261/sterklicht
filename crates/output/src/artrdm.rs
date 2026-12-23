//! RDM via Art-Net: de node zoekt zelf de lampen op zijn uitgangen en houdt
//! een lijst bij (de "Table of Devices", TOD). Sterklicht vraagt die lijst op
//! (ArtTodRequest / ArtTodControl → ArtTodData) en stuurt vragen aan één lamp
//! in een ArtRdm-pakket; de node geeft het antwoord terug in een ArtRdm.
//!
//! Niet elke node kan RDM. Een node zonder RDM antwoordt gewoon niet; dan
//! blijft de lijst leeg.

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use crate::artnet::ARTNET_PORT;
use crate::nodes::{listen_socket, ReplySocket};
use crate::rdm::{Transport, Uid, START_CODE};

const ID: &[u8; 8] = b"Art-Net\0";
const OP_TOD_REQUEST: u16 = 0x8000;
const OP_TOD_DATA: u16 = 0x8100;
const OP_TOD_CONTROL: u16 = 0x8200;
const OP_RDM: u16 = 0x8300;
/// ArtTodControl-commando: lijst weggooien en opnieuw zoeken.
const ATC_FLUSH: u8 = 0x01;

fn header(op: u16, len: usize) -> Vec<u8> {
    let mut p = vec![0u8; len];
    p[0..8].copy_from_slice(ID);
    p[8..10].copy_from_slice(&op.to_le_bytes());
    p[10..12].copy_from_slice(&14u16.to_be_bytes());
    p
}

/// Port-Address (15 bits) van een Sterklicht-universe (1 = Port-Address 0).
pub fn port_address(universe: u16) -> u16 {
    universe.saturating_sub(1) & 0x7fff
}

/// ArtTodRequest voor een lijst universes. Eén pakket per Net (blok van 256),
/// met hoogstens 32 universes per pakket.
pub fn build_tod_requests(universes: &[u16]) -> Vec<Vec<u8>> {
    let mut by_net: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for u in universes {
        let pa = port_address(*u);
        let list = by_net.entry((pa >> 8) as u8).or_default();
        if !list.contains(&(pa as u8)) {
            list.push(pa as u8);
        }
    }
    let mut out = Vec::new();
    for (net, list) in by_net {
        for chunk in list.chunks(32) {
            let mut p = header(OP_TOD_REQUEST, 24 + chunk.len());
            p[21] = net;
            p[22] = 0; // TodFull
            p[23] = chunk.len() as u8;
            p[24..].copy_from_slice(chunk);
            out.push(p);
        }
    }
    out
}

/// ArtTodControl met AtcFlush: de node zoekt die universe opnieuw helemaal af.
pub fn build_tod_flush(universe: u16) -> Vec<u8> {
    let pa = port_address(universe);
    let mut p = header(OP_TOD_CONTROL, 24);
    p[21] = (pa >> 8) as u8;
    p[22] = ATC_FLUSH;
    p[23] = pa as u8;
    p
}

/// ArtRdm met een RDM-pakket. `rdm` mag met of zonder startcode; in het
/// Art-Net-pakket gaat hij zonder.
pub fn build_artrdm(universe: u16, rdm: &[u8]) -> Vec<u8> {
    let rdm = rdm.strip_prefix(&[START_CODE]).unwrap_or(rdm);
    let pa = port_address(universe);
    let mut p = header(OP_RDM, 24);
    p[12] = 0x01; // RDM-versie 1.0
    p[21] = (pa >> 8) as u8;
    p[22] = 0; // ArProcess
    p[23] = pa as u8;
    p.extend_from_slice(rdm);
    p
}

fn opcode(b: &[u8]) -> Option<u16> {
    (b.len() >= 12 && &b[0..8] == ID).then(|| u16::from_le_bytes([b[8], b[9]]))
}

/// Inhoud van een ArtTodData-pakket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodData {
    pub universe: u16,
    /// Totaal aantal lampen op die uitgang (over alle blokken).
    pub total: u16,
    /// Welk blok van de lijst dit is (0 = het eerste).
    pub block: u8,
    pub uids: Vec<Uid>,
}

pub fn parse_tod_data(b: &[u8]) -> Option<TodData> {
    if opcode(b)? != OP_TOD_DATA || b.len() < 28 {
        return None;
    }
    let pa = (b[21] as u16 & 0x7f) << 8 | b[23] as u16;
    let count = b[27] as usize;
    let uids = b[28..]
        .as_chunks::<6>()
        .0
        .iter()
        .take(count)
        .map(|c| Uid::from_bytes(c))
        .collect::<Vec<_>>();
    Some(TodData {
        universe: pa + 1,
        total: u16::from_be_bytes([b[24], b[25]]),
        block: b[26],
        uids,
    })
}

/// Leest een ArtRdm: universe en het RDM-pakket (met startcode ervoor).
pub fn parse_artrdm(b: &[u8]) -> Option<(u16, Vec<u8>)> {
    if opcode(b)? != OP_RDM || b.len() < 24 + 24 {
        return None;
    }
    let pa = (b[21] as u16 & 0x7f) << 8 | b[23] as u16;
    let mut rdm = vec![START_CODE];
    rdm.extend_from_slice(&b[24..]);
    Some((pa + 1, rdm))
}

/// Een lamp in de lijst van een node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TodEntry {
    pub node: Ipv4Addr,
    pub universe: u16,
    pub uid: Uid,
}

/// Vraagt de lampenlijst op bij alle nodes. Met `flush` zoeken de nodes eerst
/// opnieuw (duurt langer, vindt ook net aangesloten lampen).
pub fn find(
    targets: &[Ipv4Addr],
    universes: &[u16],
    flush: bool,
    wait: Duration,
) -> io::Result<Vec<TodEntry>> {
    let socket = listen_socket()?;
    socket.set_read_timeout(Some(Duration::from_millis(100)))?;
    let send_all = |packets: &[Vec<u8>]| -> io::Result<()> {
        let mut sent = false;
        let mut last = None;
        for t in targets {
            for p in packets {
                match socket.send_to(p, SocketAddr::new(IpAddr::V4(*t), ARTNET_PORT)) {
                    Ok(_) => sent = true,
                    Err(e) => last = Some(e),
                }
            }
        }
        if sent {
            Ok(())
        } else {
            Err(last.unwrap_or_else(|| {
                io::Error::other(tr("geen adres om te zoeken", "no address to search"))
            }))
        }
    };
    if flush {
        let flushes: Vec<Vec<u8>> = universes.iter().map(|u| build_tod_flush(*u)).collect();
        send_all(&flushes)?;
    }
    let requests = build_tod_requests(universes);
    // Een node die net opnieuw zoekt, stuurt zijn lijst als hij klaar is;
    // daarom halverwege nog eens vragen.
    let ask_at = [if flush { Duration::from_millis(800) } else { Duration::ZERO }, wait / 2];
    let mut asked = 0;
    // Per node en universe: blok → lampen.
    type Blocks = (u16, BTreeMap<u8, Vec<Uid>>);
    let mut lists: BTreeMap<(Ipv4Addr, u16), Blocks> = BTreeMap::new();
    let start = Instant::now();
    let mut buf = [0u8; 1500];
    while start.elapsed() < wait {
        if asked < ask_at.len() && start.elapsed() >= ask_at[asked] {
            send_all(&requests)?;
            asked += 1;
        }
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                let Some(tod) = parse_tod_data(&buf[..n]) else { continue };
                let IpAddr::V4(ip) = from.ip() else { continue };
                let entry = lists.entry((ip, tod.universe)).or_default();
                if entry.0 != tod.total {
                    // Nieuwe lijst: oude blokken weg.
                    entry.1.clear();
                }
                entry.0 = tod.total;
                entry.1.insert(tod.block, tod.uids);
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
    let mut out: Vec<TodEntry> = lists
        .into_iter()
        .flat_map(|((node, universe), (_, blocks))| {
            blocks.into_values().flatten().map(move |uid| TodEntry { node, universe, uid })
        })
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// RDM naar één universe van één node, als [`Transport`].
pub struct ArtRdmLink {
    socket: ReplySocket,
    node: Ipv4Addr,
    universe: u16,
    timeout: Duration,
}

impl ArtRdmLink {
    pub fn new(node: Ipv4Addr, universe: u16) -> io::Result<Self> {
        let socket = listen_socket()?;
        socket.set_read_timeout(Some(Duration::from_millis(50)))?;
        Ok(Self { socket, node, universe, timeout: Duration::from_millis(1500) })
    }

    fn send(&self, rdm: &[u8]) -> Result<(), String> {
        self.socket
            .send_to(
                &build_artrdm(self.universe, rdm),
                SocketAddr::new(IpAddr::V4(self.node), ARTNET_PORT),
            )
            .map(|_| ())
            .map_err(|e| tr!("kon de node {} niet bereiken: {e}" => "could not reach node {}: {e}", self.node))
    }
}

impl Transport for ArtRdmLink {
    fn request(
        &mut self,
        packet: &[u8],
        accept: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<Vec<u8>>, String> {
        self.send(packet)?;
        let end = Instant::now() + self.timeout;
        let mut buf = [0u8; 1500];
        while Instant::now() < end {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if from.ip() != IpAddr::V4(self.node) {
                        continue;
                    }
                    if let Some((u, rdm)) = parse_artrdm(&buf[..n]) {
                        if u == self.universe && accept(&rdm) {
                            return Ok(Some(rdm));
                        }
                    }
                }
                Err(e)
                    if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(None)
    }

    fn broadcast(&mut self, packet: &[u8]) -> Result<(), String> {
        self.send(packet)
    }
}

// --- Nep-node (tests en proefopstelling) ----------------------------------------

/// Een gesimuleerde Art-Net-node met RDM-lampen. Antwoordt op ArtTodRequest,
/// ArtTodControl en ArtRdm. Voor tests en om Sterklicht zonder echte lampen te
/// proberen (zie tools/nep-rdm-node).
pub struct FakeNode {
    pub socket: UdpSocket,
    /// Per universe de lampen op die uitgang.
    pub lines: BTreeMap<u16, crate::rdm::FakeLine>,
}

impl FakeNode {
    /// Verwerkt één binnenkomend pakket. Geeft `false` bij een leesfout of
    /// time-out.
    pub fn step(&mut self) -> bool {
        let mut buf = [0u8; 1500];
        let Ok((n, from)) = self.socket.recv_from(&mut buf) else { return false };
        let to = SocketAddr::new(from.ip(), ARTNET_PORT);
        let b = &buf[..n];
        let tod = |u: u16, line: &crate::rdm::FakeLine| {
            let pa = port_address(u);
            let mut p = header(OP_TOD_DATA, 28);
            p[12] = 1;
            p[13] = 1;
            p[21] = (pa >> 8) as u8;
            p[23] = pa as u8;
            p[24..26].copy_from_slice(&(line.devices.len() as u16).to_be_bytes());
            p[27] = line.devices.len() as u8;
            for d in &line.devices {
                p.extend_from_slice(&d.uid.bytes());
            }
            p
        };
        match opcode(b) {
            Some(OP_TOD_REQUEST) if b.len() >= 24 => {
                let net = b[21] as u16;
                let count = (b[23] as usize).min(b.len() - 24);
                for a in &b[24..24 + count] {
                    let u = (net << 8 | *a as u16) + 1;
                    if let Some(line) = self.lines.get(&u) {
                        let _ = self.socket.send_to(&tod(u, line), to);
                    }
                }
            }
            Some(OP_TOD_CONTROL) if b.len() >= 24 => {
                let u = ((b[21] as u16 & 0x7f) << 8 | b[23] as u16) + 1;
                if let Some(line) = self.lines.get(&u) {
                    let _ = self.socket.send_to(&tod(u, line), to);
                }
            }
            Some(OP_RDM) => {
                if let Some((u, rdm)) = parse_artrdm(b) {
                    if let Some(line) = self.lines.get_mut(&u) {
                        if let Ok(Some(reply)) = line.request(&rdm, &|_| true) {
                            let _ = self.socket.send_to(&build_artrdm(u, &reply), to);
                        }
                    }
                }
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tod_request_bytes() {
        let p = build_tod_requests(&[1, 2, 257]);
        assert_eq!(p.len(), 2, "universe 257 zit in Net 1");
        assert_eq!(&p[0][8..10], &[0x00, 0x80]);
        assert_eq!(&p[0][21..], &[0, 0, 2, 0, 1]);
        assert_eq!(&p[1][21..], &[1, 0, 1, 0]);
        let many: Vec<u16> = (1..=40).collect();
        assert_eq!(build_tod_requests(&many).len(), 2, "hoogstens 32 per pakket");
    }

    #[test]
    fn tod_control_en_rdm_bytes() {
        let p = build_tod_flush(18);
        assert_eq!(&p[8..10], &[0x00, 0x82]);
        assert_eq!((p[21], p[22], p[23]), (0, 1, 17));
        let rdm = [0xcc, 0x01, 0x18, 9, 9];
        let p = build_artrdm(3, &rdm);
        assert_eq!(&p[8..10], &[0x00, 0x83]);
        assert_eq!(p[12], 1);
        assert_eq!(p[23], 2);
        assert_eq!(&p[24..], &rdm[1..], "zonder startcode");
    }

    #[test]
    fn tod_data_lezen() {
        let mut p = header(OP_TOD_DATA, 28);
        p[21] = 0;
        p[23] = 4;
        p[24..26].copy_from_slice(&2u16.to_be_bytes());
        p[27] = 2;
        p.extend_from_slice(&Uid::new(0x4d41, 1).bytes());
        p.extend_from_slice(&Uid::new(0x4d41, 2).bytes());
        let t = parse_tod_data(&p).unwrap();
        assert_eq!(t.universe, 5);
        assert_eq!(t.total, 2);
        assert_eq!(t.uids, vec![Uid::new(0x4d41, 1), Uid::new(0x4d41, 2)]);
        assert!(parse_tod_data(&build_tod_flush(1)).is_none());
    }

    // Alleen op Linux: daar is het gedrag van SO_REUSEADDR met 127.0.0.3 vast.
    #[cfg(target_os = "linux")]
    #[test]
    fn via_een_nep_node() {
        use crate::rdm::{Controller, FakeDevice, FakeLine};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let _lock = crate::nodes::tests::PORT_6454.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(socket) = crate::nodes::reusable(Ipv4Addr::new(127, 0, 0, 3), ARTNET_PORT) else {
            return;
        };
        socket.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        let mut lines = BTreeMap::new();
        lines.insert(
            1,
            FakeLine {
                devices: vec![
                    FakeDevice::new(Uid::new(0x4d41, 1), "Spot", 1, &[(16, "Std")]),
                    FakeDevice::new(
                        Uid::new(0x4d41, 2),
                        "Par",
                        17,
                        &[(4, "RGBW"), (8, "Uitgebreid")],
                    ),
                ],
            },
        );
        let mut node = FakeNode { socket, lines };
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let t = std::thread::spawn(move || {
            while !s2.load(Ordering::SeqCst) {
                node.step();
            }
            node
        });
        let ip = Ipv4Addr::new(127, 0, 0, 3);
        let found = find(&[ip], &[1, 2], true, Duration::from_millis(1500)).unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].node, ip);
        assert_eq!(found[1].uid, Uid::new(0x4d41, 2));

        let mut c = Controller::new(ArtRdmLink::new(ip, 1).unwrap(), Uid::new(0x7ff0, 1));
        let d = c.read_device(found[1].uid).unwrap();
        assert_eq!(d.info.start_address, Some(17));
        assert_eq!(d.personalities.len(), 2);
        c.set_start_address(found[1].uid, 101).unwrap();
        c.identify(found[1].uid, true).unwrap();
        stop.store(true, Ordering::SeqCst);
        let node = t.join().unwrap();
        let dev = &node.lines[&1].devices[1];
        assert_eq!(dev.info.start_address, Some(101));
        assert!(dev.identify);
    }
}
