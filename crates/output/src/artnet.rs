//! Art-Net-uitvoer (ArtDmx-pakketten over UDP, poort 6454).
//!
//! Nummering: Sterklicht-universe 1 wordt Art-Net Port-Address 0 (net 0,
//! subnet 0, universe 0), universe 2 wordt Port-Address 1, enzovoort. Dat is
//! wat de meeste nodes standaard verwachten.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use sterklicht_lang::tr;

use sterklicht_core::{DmxOutput, CHANNELS};

/// UDP-poort van Art-Net.
pub const ARTNET_PORT: u16 = 6454;
const HEADER_LEN: usize = 18;
/// Lengte van een volledig ArtDmx-pakket met 512 kanalen.
pub const PACKET_LEN: usize = HEADER_LEN + CHANNELS;

/// Bouwt een ArtDmx-pakket volgens de Art-Net 4-specificatie.
///
/// `port_address` is het 15-bits Art-Net-adres (net, subnet, universe).
pub fn build_artdmx(port_address: u16, sequence: u8, data: &[u8; CHANNELS]) -> [u8; PACKET_LEN] {
    let mut p = [0u8; PACKET_LEN];
    p[0..8].copy_from_slice(b"Art-Net\0");
    p[8..10].copy_from_slice(&0x5000u16.to_le_bytes()); // OpDmx, little-endian
    p[10..12].copy_from_slice(&14u16.to_be_bytes()); // protocolversie 14
    p[12] = sequence;
    p[13] = 0; // fysieke poort
    p[14] = (port_address & 0xff) as u8; // SubUni
    p[15] = ((port_address >> 8) & 0x7f) as u8; // Net
    p[16..18].copy_from_slice(&(CHANNELS as u16).to_be_bytes());
    p[HEADER_LEN..].copy_from_slice(data);
    p
}

/// Stuurt Art-Net naar één adres: een node (unicast) of een broadcast-adres.
///
/// Meerdere nodes krijgen elk een eigen uitgang met een eigen socket. Pakketten
/// voor een node die er niet is, blijven een paar seconden in de zendbuffer
/// staan; met één gedeelde socket zouden de andere nodes dan haperen.
pub struct ArtNetOutput {
    socket: UdpSocket,
    target: SocketAddr,
    /// Alleen deze universes; leeg = allemaal.
    universes: Vec<u16>,
    sequences: Vec<u8>,
}

impl ArtNetOutput {
    /// `target`: IP van de node, of een broadcast-adres zoals 2.255.255.255.
    /// `bind`: optioneel het IP van de netwerkkaart die naar de nodes gaat.
    pub fn new(target: Ipv4Addr, bind: Option<Ipv4Addr>) -> io::Result<Self> {
        let socket =
            UdpSocket::bind(SocketAddr::new(IpAddr::V4(bind.unwrap_or(Ipv4Addr::UNSPECIFIED)), 0))?;
        socket.set_broadcast(true)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            target: SocketAddr::new(IpAddr::V4(target), ARTNET_PORT),
            universes: Vec::new(),
            sequences: Vec::new(),
        })
    }

    /// Stuurt alleen deze universes; een lege lijst betekent allemaal.
    pub fn with_universes(mut self, universes: Vec<u16>) -> Self {
        self.universes = universes;
        self
    }

    fn next_sequence(&mut self, universe: u16) -> u8 {
        let i = universe.saturating_sub(1) as usize;
        if self.sequences.len() <= i {
            self.sequences.resize(i + 1, 0);
        }
        // 1..=255; 0 betekent "geen volgorde" in Art-Net.
        self.sequences[i] = self.sequences[i] % 255 + 1;
        self.sequences[i]
    }
}

impl DmxOutput for ArtNetOutput {
    fn name(&self) -> String {
        tr!("Art-Net naar {}" => "Art-Net to {}", self.target.ip())
    }

    fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
        if !self.universes.is_empty() && !self.universes.contains(&universe) {
            return Ok(());
        }
        let seq = self.next_sequence(universe);
        let packet = build_artdmx(universe.saturating_sub(1), seq, data);
        match self.socket.send_to(&packet, self.target) {
            Ok(_) => Ok(()),
            // Volle zendbuffer: dit frame overslaan, het volgende komt over 23 ms.
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artdmx_kop_klopt() {
        let mut data = [0u8; CHANNELS];
        data[0] = 255;
        data[511] = 7;
        let p = build_artdmx(0x0123, 42, &data);
        assert_eq!(p.len(), 530);
        assert_eq!(&p[0..8], b"Art-Net\0");
        assert_eq!(&p[8..10], &[0x00, 0x50]); // OpCode 0x5000, little-endian
        assert_eq!(&p[10..12], &[0, 14]);
        assert_eq!(p[12], 42);
        assert_eq!(p[14], 0x23); // SubUni
        assert_eq!(p[15], 0x01); // Net
        assert_eq!(&p[16..18], &[0x02, 0x00]); // 512, big-endian
        assert_eq!(p[18], 255);
        assert_eq!(p[529], 7);
    }

    #[test]
    fn volgnummer_loopt_van_1_tot_255() {
        let mut out = ArtNetOutput::new(Ipv4Addr::LOCALHOST, None).unwrap();
        assert_eq!(out.next_sequence(1), 1);
        for _ in 0..253 {
            out.next_sequence(1);
        }
        assert_eq!(out.next_sequence(1), 255);
        assert_eq!(out.next_sequence(1), 1);
        assert_eq!(out.next_sequence(2), 1, "elke universe telt apart");
    }

    #[test]
    fn verstuurt_echt_over_udp() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let mut out = ArtNetOutput::new(Ipv4Addr::LOCALHOST, None).unwrap();
        out.target = rx.local_addr().unwrap();
        let mut data = [0u8; CHANNELS];
        data[9] = 128;
        out.send(3, &data).unwrap();
        let mut buf = [0u8; 600];
        let (n, _) = rx.recv_from(&mut buf).unwrap();
        assert_eq!(n, PACKET_LEN);
        assert_eq!(buf[14], 2, "universe 3 wordt Port-Address 2");
        assert_eq!(buf[18 + 9], 128);
    }

    #[test]
    fn stuurt_alleen_de_gekozen_universes() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(std::time::Duration::from_millis(300))).unwrap();
        let mut out =
            ArtNetOutput::new(Ipv4Addr::LOCALHOST, None).unwrap().with_universes(vec![2, 4]);
        out.target = rx.local_addr().unwrap();
        for u in 1..=4 {
            out.send(u, &[0; CHANNELS]).unwrap();
        }
        let mut buf = [0u8; 600];
        let mut got = Vec::new();
        while rx.recv_from(&mut buf).is_ok() {
            got.push(buf[14] + 1);
        }
        assert_eq!(got, [2, 4]);
    }
}
