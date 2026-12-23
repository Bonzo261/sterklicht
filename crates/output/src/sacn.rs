//! sACN-uitvoer (ANSI E1.31) over UDP, poort 5568.
//!
//! Standaard via multicast (239.255.x.y per universe); een node kan ook direct
//! (unicast) worden aangesproken. Sterklicht-universe 1 is sACN-universe 1.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use sterklicht_lang::tr;

use socket2::{Domain, Protocol, Socket, Type};
use sterklicht_core::{DmxOutput, CHANNELS};

/// UDP-poort van sACN.
pub const SACN_PORT: u16 = 5568;
/// Lengte van een volledig E1.31-datapakket met 512 kanalen.
pub const PACKET_LEN: usize = 126 + CHANNELS;
/// Standaardprioriteit volgens E1.31.
pub const DEFAULT_PRIORITY: u8 = 100;
const OPTION_STREAM_TERMINATED: u8 = 0x40;

/// Multicast-adres van een sACN-universe (1..=63999).
pub fn multicast_addr(universe: u16) -> Ipv4Addr {
    Ipv4Addr::new(239, 255, (universe >> 8) as u8, (universe & 0xff) as u8)
}

fn flags_len(len: usize) -> [u8; 2] {
    (0x7000u16 | len as u16).to_be_bytes()
}

/// Bouwt een E1.31-datapakket.
pub fn build_packet(
    cid: &[u8; 16],
    source_name: &str,
    priority: u8,
    sequence: u8,
    options: u8,
    universe: u16,
    data: &[u8; CHANNELS],
) -> [u8; PACKET_LEN] {
    let mut p = [0u8; PACKET_LEN];
    // Root layer
    p[0..2].copy_from_slice(&0x0010u16.to_be_bytes());
    p[4..16].copy_from_slice(b"ASC-E1.17\0\0\0");
    p[16..18].copy_from_slice(&flags_len(PACKET_LEN - 16));
    p[18..22].copy_from_slice(&4u32.to_be_bytes()); // VECTOR_ROOT_E131_DATA
    p[22..38].copy_from_slice(cid);
    // Framing layer
    p[38..40].copy_from_slice(&flags_len(PACKET_LEN - 38));
    p[40..44].copy_from_slice(&2u32.to_be_bytes()); // VECTOR_E131_DATA_PACKET
    let name = source_name.as_bytes();
    let n = name.len().min(63); // laatste byte blijft 0
    p[44..44 + n].copy_from_slice(&name[..n]);
    p[108] = priority.min(200);
    // 109..111: sync-adres 0
    p[111] = sequence;
    p[112] = options;
    p[113..115].copy_from_slice(&universe.to_be_bytes());
    // DMP layer
    p[115..117].copy_from_slice(&flags_len(PACKET_LEN - 115));
    p[117] = 0x02; // VECTOR_DMP_SET_PROPERTY
    p[118] = 0xa1;
    p[121..123].copy_from_slice(&1u16.to_be_bytes()); // adres-stap
    p[123..125].copy_from_slice(&(CHANNELS as u16 + 1).to_be_bytes());
    p[125] = 0; // startcode
    p[126..].copy_from_slice(data);
    p
}

/// Een willekeurige, per opstart vaste bron-ID (CID).
fn random_cid() -> [u8; 16] {
    let mut cid = [0u8; 16];
    for chunk in cid.chunks_mut(8) {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        h.write_u32(std::process::id());
        chunk.copy_from_slice(&h.finish().to_be_bytes());
    }
    // Markeer als UUID versie 4.
    cid[6] = (cid[6] & 0x0f) | 0x40;
    cid[8] = (cid[8] & 0x3f) | 0x80;
    cid
}

/// Stuurt sACN via multicast of naar één node.
pub struct SacnOutput {
    socket: Socket,
    unicast: Option<Ipv4Addr>,
    cid: [u8; 16],
    source_name: String,
    priority: u8,
    sequences: Vec<u8>,
}

impl SacnOutput {
    /// `unicast`: IP van één node; `None` = multicast.
    /// `bind`: optioneel het IP van de netwerkkaart die naar de nodes gaat.
    pub fn new(
        unicast: Option<Ipv4Addr>,
        bind: Option<Ipv4Addr>,
        priority: u8,
    ) -> io::Result<Self> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        let local = bind.unwrap_or(Ipv4Addr::UNSPECIFIED);
        socket.bind(&SocketAddr::new(IpAddr::V4(local), 0).into())?;
        if let Some(ip) = bind {
            socket.set_multicast_if_v4(&ip)?;
        }
        socket.set_multicast_ttl_v4(16)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            unicast,
            cid: random_cid(),
            source_name: "Sterklicht".into(),
            priority,
            sequences: Vec::new(),
        })
    }

    fn target(&self, universe: u16) -> SocketAddr {
        let ip = self.unicast.unwrap_or_else(|| multicast_addr(universe));
        SocketAddr::new(IpAddr::V4(ip), SACN_PORT)
    }

    fn next_sequence(&mut self, universe: u16) -> u8 {
        let i = universe.saturating_sub(1) as usize;
        if self.sequences.len() <= i {
            self.sequences.resize(i + 1, 0);
        }
        self.sequences[i] = self.sequences[i].wrapping_add(1);
        self.sequences[i]
    }

    fn send_packet(&mut self, universe: u16, options: u8, data: &[u8; CHANNELS]) -> io::Result<()> {
        let seq = self.next_sequence(universe);
        let p =
            build_packet(&self.cid, &self.source_name, self.priority, seq, options, universe, data);
        match self.socket.send_to(&p, &self.target(universe).into()) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(e),
        }
    }
}

impl DmxOutput for SacnOutput {
    fn name(&self) -> String {
        match self.unicast {
            Some(ip) => tr!("sACN naar {ip}" => "sACN to {ip}"),
            None => "sACN (multicast)".into(),
        }
    }

    fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
        self.send_packet(universe, 0, data)
    }

    /// Meldt de stroom af, zodat ontvangers direct naar de andere computer luisteren.
    fn standby(&mut self, universes: &[u16]) {
        self.shutdown(universes);
    }

    fn release(&mut self, universes: &[u16]) {
        self.shutdown(universes);
    }

    /// E1.31 vraagt bij stoppen drie pakketten met "stream terminated".
    fn shutdown(&mut self, universes: &[u16]) {
        let empty = [0u8; CHANNELS];
        for _ in 0..3 {
            for u in universes {
                let _ = self.send_packet(*u, OPTION_STREAM_TERMINATED, &empty);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multicast_adressen() {
        assert_eq!(multicast_addr(1), Ipv4Addr::new(239, 255, 0, 1));
        assert_eq!(multicast_addr(256), Ipv4Addr::new(239, 255, 1, 0));
    }

    #[test]
    fn e131_pakket_klopt() {
        let cid = [7u8; 16];
        let mut data = [0u8; CHANNELS];
        data[0] = 255;
        let p = build_packet(&cid, "Sterklicht", 100, 9, 0, 2, &data);
        assert_eq!(p.len(), 638);
        assert_eq!(&p[0..2], &[0x00, 0x10]);
        assert_eq!(&p[4..16], b"ASC-E1.17\0\0\0");
        assert_eq!(&p[16..18], &[0x72, 0x6e]); // 0x7000 | 622
        assert_eq!(&p[18..22], &[0, 0, 0, 4]);
        assert_eq!(&p[22..38], &cid);
        assert_eq!(&p[38..40], &[0x72, 0x58]); // 0x7000 | 600
        assert_eq!(&p[40..44], &[0, 0, 0, 2]);
        assert_eq!(&p[44..54], b"Sterklicht");
        assert_eq!(p[108], 100);
        assert_eq!(p[111], 9);
        assert_eq!(&p[113..115], &[0, 2]);
        assert_eq!(&p[115..117], &[0x72, 0x0b]); // 0x7000 | 523
        assert_eq!(p[117], 0x02);
        assert_eq!(p[118], 0xa1);
        assert_eq!(&p[121..123], &[0, 1]);
        assert_eq!(&p[123..125], &[0x02, 0x01]); // 513
        assert_eq!(p[125], 0);
        assert_eq!(p[126], 255);
    }

    #[test]
    fn lange_bronnaam_wordt_afgekapt_met_nul() {
        let name = "x".repeat(100);
        let p = build_packet(&[0; 16], &name, 100, 0, 0, 1, &[0; CHANNELS]);
        assert_eq!(p[106], b'x');
        assert_eq!(p[107], 0);
    }

    #[test]
    fn cid_is_uuid_v4() {
        let cid = random_cid();
        assert_eq!(cid[6] >> 4, 4);
        assert_eq!(cid[8] >> 6, 0b10);
    }

    #[test]
    fn verstuurt_unicast_over_udp() {
        let rx = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let port = rx.local_addr().unwrap().port();
        let out = SacnOutput::new(Some(Ipv4Addr::LOCALHOST), None, 100).unwrap();
        // Testpoort in plaats van 5568, zodat de test niets op het netwerk stoort.
        let mut data = [0u8; CHANNELS];
        data[3] = 99;
        let p = build_packet(&out.cid, &out.source_name, 100, 1, 0, 1, &data);
        out.socket
            .send_to(&p, &SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port).into())
            .unwrap();
        let mut buf = [0u8; 700];
        let (n, _) = rx.recv_from(&mut buf).unwrap();
        assert_eq!(n, PACKET_LEN);
        assert_eq!(buf[126 + 3], 99);
    }
}
