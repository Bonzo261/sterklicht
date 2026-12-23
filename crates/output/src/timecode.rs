//! Tijdcode ontvangen via Art-Net (ArtTimeCode, UDP-poort 6454).

use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::Duration;

use crate::artnet::ARTNET_PORT;
use crate::nodes::{port_in_use, reusable};

const OP_TIMECODE: u16 = 0x9700;

/// Een ontvangen tijd: uren, minuten, seconden en beelden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtTime {
    pub h: u8,
    pub m: u8,
    pub s: u8,
    pub f: u8,
    /// 0 = 24, 1 = 25, 2 = 29,97 drop-frame, 3 = 30 beelden per seconde.
    pub rate: u8,
}

/// Leest een ArtTimeCode-pakket. Andere pakketten geven `None`.
pub fn parse_arttimecode(b: &[u8]) -> Option<ArtTime> {
    if b.len() < 19 || &b[0..8] != b"Art-Net\0" || u16::from_le_bytes([b[8], b[9]]) != OP_TIMECODE {
        return None;
    }
    (b[18] <= 3).then_some(ArtTime { f: b[14], s: b[15], m: b[16], h: b[17], rate: b[18] })
}

/// Luistert naar tijdcode. Zoekt Sterklicht ondertussen nodes of RDM-lampen,
/// dan laat hij de poort even los: van twee luisteraars op één poort krijgt er
/// maar één de antwoorden.
#[derive(Default)]
pub struct TimecodeListener {
    socket: Option<UdpSocket>,
}

impl TimecodeListener {
    /// Wacht hooguit 100 ms op een pakket.
    pub fn poll(&mut self) -> io::Result<Option<ArtTime>> {
        if port_in_use() {
            self.socket = None;
            std::thread::sleep(Duration::from_millis(100));
            return Ok(None);
        }
        let socket = match &mut self.socket {
            Some(s) => s,
            None => {
                let s = reusable(Ipv4Addr::UNSPECIFIED, ARTNET_PORT)?;
                s.set_read_timeout(Some(Duration::from_millis(100)))?;
                self.socket.insert(s)
            }
        };
        let mut buf = [0u8; 1024];
        match socket.recv_from(&mut buf) {
            Ok((n, _)) => Ok(parse_arttimecode(&buf[..n])),
            // ConnectionReset: Windows meldt zo dat een eerder pakket niet aankwam.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::ConnectionReset
                ) =>
            {
                Ok(None)
            }
            Err(e) => {
                self.socket = None;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pakket_lezen() {
        let mut p = b"Art-Net\0\x00\x97\x00\x0e\x00\x00".to_vec();
        p.extend([12, 34, 56, 1, 1]);
        assert_eq!(parse_arttimecode(&p), Some(ArtTime { h: 1, m: 56, s: 34, f: 12, rate: 1 }));
        assert_eq!(parse_arttimecode(&p[..18]), None);
        p[9] = 0x50;
        assert_eq!(parse_arttimecode(&p), None, "DMX is geen tijdcode");
    }

    #[test]
    fn poort_even_loslaten() {
        let held = crate::nodes::listen_socket();
        assert!(held.is_err() || port_in_use());
        let mut l = TimecodeListener::default();
        if held.is_ok() {
            assert_eq!(l.poll().unwrap(), None);
            assert!(l.socket.is_none());
        }
    }
}
