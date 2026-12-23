//! LTC lezen: tijdcode als geluidssignaal (SMPTE 12M).
//!
//! Een beeld is 80 bits. Bij het begin van elke bit wisselt het signaal van
//! kant; bij een 1 ook nog eens halverwege. De laatste 16 bits zijn altijd
//! hetzelfde, daaraan herkennen we het einde van een beeld. De richting van het
//! signaal (welke draad waar zit) maakt daardoor niet uit.

use crate::mtc::MtcTime;

/// Zachter dan dit (van de volle uitslag) is het ruis.
const MIN_LEVEL: f32 = 0.004;
/// De vaste laatste 16 bits, de eerste als laagste bit.
const SYNC: u128 = 0xBFFC;
const BITS: u32 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LtcMsg {
    /// De tijd loopt: het beeld met deze tijd is net afgelopen.
    Running(MtcTime),
    /// De bron stuurt steeds dezelfde tijd.
    Still(MtcTime),
}

/// Leest één geluidskanaal.
#[derive(Debug)]
pub struct LtcReader {
    sample_rate: f32,
    /// Hoogste en laagste stand van de laatste tijd; zakt langzaam terug.
    hi: f32,
    lo: f32,
    decay: f32,
    up: bool,
    last: f32,
    /// Samples sinds de laatste wissel, en geschatte lengte van een halve bit.
    since: f32,
    half: f32,
    /// De eerste helft van een 1 is binnen.
    pending: bool,
    bits: u128,
    /// Bits en samples sinds het einde van het vorige beeld.
    count: u32,
    length: f32,
    prev: Option<Raw>,
    /// Beelden per seconde, als we een seconde hebben zien omslaan.
    nominal: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Raw {
    h: u8,
    m: u8,
    s: u8,
    f: u8,
    drop: bool,
}

impl Raw {
    fn read(bits: u128) -> Option<Self> {
        let n = |at: u32, len: u32| (bits >> at) as u8 & ((1 << len) - 1);
        let two = |at: u32, tens: u32| {
            let (low, high) = (n(at, 4), n(at + 8, tens));
            (low < 10).then_some(high * 10 + low)
        };
        let r = Raw {
            f: two(0, 2)?,
            s: two(16, 3)?,
            m: two(32, 3)?,
            h: two(48, 2)?,
            drop: n(10, 1) == 1,
        };
        (r.f < 30 && r.s < 60 && r.m < 60 && r.h < 24).then_some(r)
    }

    fn second(self) -> u32 {
        (self.h as u32 * 60 + self.m as u32) * 60 + self.s as u32
    }

    /// Is dit het beeld direct na `prev`?
    fn follows(self, prev: Raw) -> bool {
        if self.second() == prev.second() {
            return self.f == prev.f + 1;
        }
        // Bij drop-frame begint een minuut op beeld 2.
        let first = self.f == 0 || (self.drop && self.f == 2);
        first && prev.f >= 23 && self.second() == (prev.second() + 1) % 86_400
    }
}

impl LtcReader {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate as f32;
        Self {
            sample_rate,
            hi: 0.0,
            lo: 0.0,
            decay: 1.0 / (0.02 * sample_rate),
            up: false,
            last: 0.0,
            since: 0.0,
            half: Self::start_half(sample_rate),
            pending: false,
            bits: 0,
            count: 0,
            length: 0.0,
            prev: None,
            nominal: None,
        }
    }

    /// Midden tussen 24 en 30 beelden per seconde.
    fn start_half(sample_rate: f32) -> f32 {
        sample_rate / (27.0 * 2.0 * BITS as f32)
    }

    /// Komt er geluid binnen?
    pub fn loud(&self) -> bool {
        self.hi - self.lo > 2.0 * MIN_LEVEL
    }

    /// Eén sample. Geeft de tijd zodra een beeld af is.
    pub fn read(&mut self, x: f32) -> Option<LtcMsg> {
        let x = if x.is_finite() { x } else { 0.0 };
        let fall = (self.hi - self.lo) * self.decay;
        self.hi = x.max(self.hi - fall);
        self.lo = x.min(self.lo + fall);
        self.since += 1.0;
        self.length += 1.0;
        let from = std::mem::replace(&mut self.last, x);
        if !self.loud() || self.since > 6.0 * self.half {
            self.lost();
        }
        // Pas voorbij het midden, met wat speling tegen ruis, is het een wissel.
        let (mid, margin) = ((self.hi + self.lo) / 2.0, (self.hi - self.lo) * 0.1);
        let edge = if self.up { mid - margin } else { mid + margin };
        if !self.loud() || (if self.up { x >= edge } else { x <= edge }) {
            return None;
        }
        self.up = !self.up;
        // Waar tussen de twee samples de wissel precies viel.
        let past = if x == from { 0.0 } else { ((x - edge) / (x - from)).clamp(0.0, 1.0) };
        let d = self.since - past;
        self.since = past;
        let bit = self.interval(d)?;
        self.bit(bit)
    }

    /// Het signaal is weg: opnieuw beginnen.
    fn lost(&mut self) {
        self.half = Self::start_half(self.sample_rate);
        self.since = 0.0;
        self.nominal = None;
        self.broken();
    }

    fn broken(&mut self) {
        self.pending = false;
        self.count = 0;
        self.prev = None;
    }

    /// De tijd tussen twee wissels: een hele bit (0) of een halve (deel van een 1).
    fn interval(&mut self, d: f32) -> Option<bool> {
        if d < 0.4 * self.half || d > 3.0 * self.half {
            self.broken();
            return None;
        }
        let short = d < 1.5 * self.half;
        // Meelopen met de snelheid van de bron.
        self.half += ((if short { d } else { d / 2.0 }) - self.half) * 0.05;
        if short {
            self.pending = !self.pending;
            return (!self.pending).then_some(true);
        }
        if self.pending {
            // We telden een halve bit verkeerd; vanaf hier klopt het weer.
            self.broken();
        }
        Some(false)
    }

    fn bit(&mut self, bit: bool) -> Option<LtcMsg> {
        self.bits = self.bits >> 1 | (bit as u128) << (BITS - 1);
        self.count += 1;
        if self.bits >> 64 != SYNC {
            return None;
        }
        let whole = std::mem::take(&mut self.count) == BITS;
        let length = std::mem::take(&mut self.length);
        let raw = Raw::read(self.bits);
        // Eén beeld kan toeval of een leesfout zijn. Pas als het volgende beeld
        // erop aansluit, geloven we de tijd.
        let prev = std::mem::replace(&mut self.prev, raw).filter(|_| whole)?;
        let raw = raw?;
        let msg = if raw == prev {
            LtcMsg::Still
        } else if raw.follows(prev) {
            if raw.f < prev.f {
                self.nominal = Some(prev.f + 1);
            }
            LtcMsg::Running
        } else {
            return None;
        };
        let nominal = self.nominal.unwrap_or_else(|| {
            let fps = self.sample_rate / length;
            let measured = if fps < 24.5 {
                24
            } else if fps < 27.5 {
                25
            } else {
                30
            };
            measured.max(raw.f + 1)
        });
        let rate = match nominal {
            ..=24 => 0,
            25 => 1,
            _ if raw.drop => 2,
            _ => 3,
        };
        Some(msg(MtcTime { h: raw.h, m: raw.m, s: raw.s, f: raw.f, rate }))
    }
}

/// Leest alle kanalen van een ingang; het kanaal met tijdcode wijst zich vanzelf.
#[derive(Debug)]
pub struct LtcChannels {
    readers: Vec<LtcReader>,
    active: usize,
    /// Samples sinds de laatste tijd op het actieve kanaal.
    quiet: u32,
    hold: u32,
}

impl LtcChannels {
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        Self {
            readers: (0..channels).map(|_| LtcReader::new(sample_rate)).collect(),
            active: 0,
            quiet: sample_rate,
            hold: sample_rate,
        }
    }

    pub fn loud(&self) -> bool {
        self.readers.iter().any(LtcReader::loud)
    }

    /// Eén sample van elk kanaal.
    pub fn read(&mut self, samples: impl Iterator<Item = f32>) -> Option<LtcMsg> {
        self.quiet = self.quiet.saturating_add(1);
        let mut out = None;
        for (i, (r, x)) in self.readers.iter_mut().zip(samples).enumerate() {
            let Some(m) = r.read(x) else { continue };
            // Staat er op twee kanalen tijdcode, dan geldt het eerste dat liep.
            if i == self.active || self.quiet >= self.hold {
                self.active = i;
                self.quiet = 0;
                out = Some(m);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Hmsf = (u8, u8, u8, u8);

    fn frame_bits((h, m, s, f): Hmsf, drop: bool) -> u128 {
        let two = |v: u8, at: u32| ((v % 10) as u128 | ((v / 10) as u128) << 8) << at;
        // Gebruikersbits gevuld, zodat er ook andere patronen langskomen.
        let user = (0..8).fold(0u128, |b, i| b | (i as u128 * 2 + 1) << (4 + 8 * i));
        two(f, 0) | (drop as u128) << 10 | two(s, 16) | two(m, 32) | two(h, 48) | user | SYNC << 64
    }

    /// Maakt het geluid van een reeks beelden, met `fps` echte beelden per seconde.
    fn sound(times: &[Hmsf], drop: bool, fps: f64, sr: f64, level: f32) -> Vec<f32> {
        let half = sr / fps / 160.0;
        let (mut out, mut at, mut side) = (Vec::new(), 0.0, level);
        for t in times {
            let bits = frame_bits(*t, drop);
            for i in 0..80 {
                let one = bits >> i & 1 == 1;
                side = -side;
                for part in 0..2 {
                    if part == 1 && one {
                        side = -side;
                    }
                    at += half;
                    while (out.len() as f64) < at {
                        out.push(side);
                    }
                }
            }
        }
        // De laatste bit is pas af bij de volgende wissel.
        out.extend([-side; 4]);
        out
    }

    /// Ronde flanken, zoals na een echte kabel en geluidskaart.
    fn soften(x: &mut [f32]) {
        let mut y = 0.0;
        for v in x {
            y += (*v - y) * 0.5;
            *v = y;
        }
    }

    fn read_all(x: &[f32], sr: u32) -> Vec<LtcMsg> {
        let mut r = LtcReader::new(sr);
        x.iter().filter_map(|x| r.read(*x)).collect()
    }

    fn run((h, m, s, f): Hmsf, rate: u8) -> LtcMsg {
        LtcMsg::Running(MtcTime { h, m, s, f, rate })
    }

    /// `n` beelden vanaf een tijd, met `per` beelden per seconde.
    fn count(from: Hmsf, per: u8, n: usize) -> Vec<Hmsf> {
        let mut t = from;
        (0..n)
            .map(|_| {
                let now = t;
                t.3 += 1;
                if t.3 == per {
                    (t.3, t.2) = (0, t.2 + 1);
                }
                now
            })
            .collect()
    }

    #[test]
    fn alle_beeldsnelheden() {
        for sr in [44_100u32, 48_000, 96_000] {
            for (per, fps, rate) in
                [(24, 24.0, 0), (24, 23.976, 0), (25, 25.0, 1), (30, 30.0, 3), (30, 29.97, 3)]
            {
                let times = count((21, 47, 35, 9), per, 60);
                let mut x = sound(&times, false, fps, sr as f64, 0.5);
                soften(&mut x);
                let got = read_all(&x, sr);
                let want: Vec<_> =
                    times[times.len() - got.len()..].iter().map(|t| run(*t, rate)).collect();
                assert_eq!(got, want, "{sr} {fps}");
                assert!(got.len() >= 57, "{sr} {fps}: {} beelden", got.len());
            }
        }
    }

    #[test]
    fn drop_frame() {
        let x = sound(
            &[(1, 0, 59, 28), (1, 0, 59, 29), (1, 1, 0, 2), (1, 1, 0, 3)],
            true,
            29.97,
            48e3,
            0.5,
        );
        let got = read_all(&x, 48_000);
        assert_eq!(got[got.len() - 2..], [run((1, 1, 0, 2), 2), run((1, 1, 0, 3), 2)]);
    }

    #[test]
    fn zacht_omgedraaid_scheef_en_met_ruis() {
        let times = count((0, 1, 2, 3), 25, 50);
        let clean = sound(&times, false, 25.0, 48e3, 1.0);
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 32768.0 - 1.0
        };
        // Niveau, gelijkspanning en ruis.
        for (level, dc, n) in
            [(0.01, 0.0, 0.0), (-0.5, 0.0, 0.0), (0.3, 0.4, 0.0), (0.5, 0.0, 0.06)]
        {
            let mut x: Vec<f32> = clean.iter().map(|v| v * level + noise() * n).collect();
            soften(&mut x);
            x.iter_mut().for_each(|v| *v += dc);
            let got = read_all(&x, 48_000);
            assert!(got.len() >= 45, "{level} {dc} {n}: {} beelden", got.len());
            assert_eq!(got.last(), Some(&run(times[49], 1)));
        }
        // Alleen ruis: geen tijd.
        let mut r = LtcReader::new(48_000);
        assert!((0..960_000).all(|_| r.read(noise() * 0.5).is_none()));
        assert!(r.loud());
        // Stilte: niet hard.
        assert!((0..48_000).all(|_| r.read(0.0).is_none()));
        assert!(!r.loud());
    }

    #[test]
    fn iets_sneller_en_langzamer() {
        for speed in [0.85, 0.95, 1.1] {
            let times = count((0, 0, 9, 0), 25, 60);
            let got = read_all(&sound(&times, false, 25.0 * speed, 48e3, 0.5), 48_000);
            assert_eq!(got.last(), Some(&run(times[59], 1)), "{speed}");
        }
    }

    #[test]
    fn springen_en_stilstaan() {
        let still = LtcMsg::Still(MtcTime { h: 0, m: 0, s: 5, f: 0, rate: 1 });
        let mut times = count((0, 0, 1, 0), 25, 5);
        times.extend(count((0, 0, 5, 0), 25, 1));
        times.extend(count((0, 0, 5, 0), 25, 3));
        let got = read_all(&sound(&times, false, 25.0, 48e3, 0.5), 48_000);
        // Na de sprong telt pas het beeld dat aansluit.
        let want = [run((0, 0, 1, 4), 1), still, run((0, 0, 5, 1), 1), run((0, 0, 5, 2), 1)];
        assert_eq!(got[got.len() - 4..], want);
    }

    #[test]
    fn elk_kanaal_kan() {
        let times = count((0, 0, 1, 0), 25, 20);
        let x = sound(&times, false, 25.0, 48e3, 0.5);
        let mut c = LtcChannels::new(48_000, 2);
        let got: Vec<_> = x
            .iter()
            .enumerate()
            .filter_map(|(i, v)| c.read([(i as f32 * 0.05).sin(), *v].into_iter()))
            .collect();
        assert_eq!(got.last(), Some(&run(times[19], 1)));
        assert!(got.len() >= 17);
    }
}
