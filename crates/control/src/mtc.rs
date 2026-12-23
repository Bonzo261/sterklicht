//! MIDI Time Code lezen: losse kwartbeelden (`F1 xx`) en hele tijden (SysEx).

/// Een ontvangen tijd: uren, minuten, seconden, beelden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcTime {
    pub h: u8,
    pub m: u8,
    pub s: u8,
    pub f: u8,
    /// 0 = 24, 1 = 25, 2 = 29,97 drop-frame, 3 = 30 beelden per seconde.
    pub rate: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtcMsg {
    /// De tijd loopt, maar is nog niet compleet.
    Tick,
    /// De tijd loopt: zo laat was het [`QUARTERS`] kwartbeelden geleden.
    Running(MtcTime),
    /// De bron staat stil op deze tijd (of is erheen gespoeld).
    Locate(MtcTime),
}

/// Het laatste van de acht kwartbeelden komt zoveel kwartbeelden na het eerste,
/// en de tijd hoort bij het eerste.
pub const QUARTERS: f64 = 7.0;

/// Zet de kwartbeelden weer in elkaar.
#[derive(Debug, Default)]
pub struct MtcReader {
    parts: [u8; 8],
    next: u8,
}

fn time(h: u8, m: u8, s: u8, f: u8) -> MtcTime {
    MtcTime { h: h & 0x1f, m, s, f, rate: (h >> 5) & 3 }
}

impl MtcReader {
    pub fn read(&mut self, msg: &[u8]) -> Option<MtcMsg> {
        match *msg {
            [0xF1, data] => {
                let (part, value) = ((data >> 4) & 7, data & 0x0f);
                // Begin je midden in een reeks, of loopt de band achteruit:
                // wachten op een nieuwe hele reeks vanaf deel 0.
                if part != self.next {
                    self.next = 0;
                    if part != 0 {
                        return Some(MtcMsg::Tick);
                    }
                }
                self.parts[part as usize] = value;
                self.next = part + 1;
                if part < 7 {
                    return Some(MtcMsg::Tick);
                }
                self.next = 0;
                let p = &self.parts;
                let two = |i: usize| p[i] | (p[i + 1] << 4);
                Some(MtcMsg::Running(time(two(6), two(4) & 0x3f, two(2) & 0x3f, two(0) & 0x1f)))
            }
            [0xF0, 0x7F, _, 0x01, 0x01, h, m, s, f, 0xF7] => {
                self.next = 0;
                Some(MtcMsg::Locate(time(h, m, s, f)))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De acht kwartbeelden van een tijd.
    fn quarters(t: MtcTime) -> Vec<[u8; 2]> {
        let h = t.h | (t.rate << 5);
        [t.f & 15, t.f >> 4, t.s & 15, t.s >> 4, t.m & 15, t.m >> 4, h & 15, h >> 4]
            .iter()
            .enumerate()
            .map(|(i, v)| [0xF1, (i as u8) << 4 | v])
            .collect()
    }

    #[test]
    fn kwartbeelden_worden_een_tijd() {
        let t = MtcTime { h: 21, m: 59, s: 58, f: 23, rate: 1 };
        let q = quarters(t);
        assert_eq!(q[7], [0xF1, 0x73], "25 beelden en uur 21, zoals in de norm");
        let mut r = MtcReader::default();
        // Halverwege aanhaken geeft geen halve tijd.
        for m in &q[3..] {
            assert_eq!(r.read(m), Some(MtcMsg::Tick));
        }
        for m in &q[..7] {
            assert_eq!(r.read(m), Some(MtcMsg::Tick));
        }
        assert_eq!(r.read(&q[7]), Some(MtcMsg::Running(t)));
        // Een gemist deel: geen tijd.
        for m in q[..3].iter().chain(&q[4..]) {
            assert_eq!(r.read(m), Some(MtcMsg::Tick));
        }
    }

    #[test]
    fn hele_tijd_in_een_keer() {
        let mut r = MtcReader::default();
        let m = [0xF0, 0x7F, 0x7F, 1, 1, 0x61, 2, 3, 4, 0xF7];
        let t = MtcTime { h: 1, m: 2, s: 3, f: 4, rate: 3 };
        assert_eq!(r.read(&m), Some(MtcMsg::Locate(t)));
        assert_eq!(r.read(&[0x90, 60, 100]), None);
        assert_eq!(r.read(&[]), None);
    }
}
