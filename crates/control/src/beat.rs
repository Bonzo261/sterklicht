//! De maat uit muziek halen: hoe snel gaat het, en waar valt de tel?
//!
//! Honderd keer per seconde kijken we hoeveel er in elk toongebied bij komt:
//! een klap van een drum of een nieuwe noot geeft een piek. Uit de laatste
//! seconden van die pieken volgt het tempo (na hoeveel tijd herhaalt het zich?)
//! en daarna de tel (op welke plek liggen de pieken bij dat tempo?).

use std::collections::VecDeque;
use std::f32::consts::PI;

/// Metingen per seconde.
const RATE: f32 = 100.0;
/// Zoveel metingen kijken we terug voor het tempo (8 s) en voor de tel (5 s).
const HISTORY: usize = 800;
const PHASE_SPAN: usize = 500;
/// Vanaf zoveel metingen durven we een tempo te noemen.
const ENOUGH: usize = 300;
/// Om de zoveel metingen komt er een nieuwe uitkomst.
const EVERY: u32 = 25;
pub const MIN_BPM: f32 = 60.0;
pub const MAX_BPM: f32 = 190.0;
/// Zonder aanwijzing ligt een tempo rond de 120 het meest voor de hand.
const LIKELY_BPM: f32 = 120.0;
const BANDS: usize = 24;
/// Zachter dan dit (RMS van de volle uitslag, ongeveer -60 dB) is het stil.
const QUIET: f32 = 0.001;
/// Zo groot (RMS) zijn de pieken van muziek minstens; een vaste toon blijft eronder.
const LIVELY: f32 = 0.8;
/// Zo sterk moet de herhaling zijn om het een maat te noemen, en om dat te blijven.
const SURE_ON: f32 = 0.16;
const SURE_OFF: f32 = 0.09;

/// Een gevonden maat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub bpm: f32,
    /// Hoeveel seconden geleden de laatste tel viel.
    pub ago: f32,
}

/// Luistert naar één (gemengd) kanaal.
pub struct BeatFinder {
    rate: f32,
    hop: usize,
    /// De laatste samples, en hoeveel er sinds de vorige meting bij kwamen.
    buf: VecDeque<f32>,
    fresh: usize,
    window: Vec<f32>,
    /// Voor elk toongebied het eerste en laatste punt van het spectrum.
    bands: Vec<(usize, usize)>,
    before: [f32; BANDS],
    onsets: VecDeque<f32>,
    /// Hoe hard het nu is (RMS), en hoeveel metingen het al stil is.
    level: f32,
    quiet: u32,
    /// Hoe hard de muziek de laatste tijd was, om zacht en hard gelijk te trekken.
    loud: f32,
    ticks: u32,
    hint: Option<f32>,
    /// Lengte van een tel in metingen, en waar de laatste viel (metingen terug).
    period: Option<f32>,
    phase: f32,
    /// Hoe vaak een andere plek voor de tel al beter leek.
    doubt: u32,
    /// Iemand tikte de tel mee: die plek geldt, tot het stil wordt of het
    /// tempo verandert.
    tapped: bool,
}

impl BeatFinder {
    pub fn new(sample_rate: u32) -> Self {
        let rate = sample_rate as f32;
        // Ongeveer 23 ms geluid per meting, bij elke samplefrequentie.
        let size = ((rate * 0.0235) as usize).next_power_of_two().max(64);
        let window = (0..size).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / size as f32).cos());
        let top = (rate * 0.45).min(11_000.0);
        let edge = |b: usize| {
            let f = 40.0 * (top / 40.0).powf(b as f32 / BANDS as f32);
            ((f * size as f32 / rate) as usize).clamp(1, size / 2 - 1)
        };
        Self {
            rate,
            hop: ((rate / RATE).round() as usize).max(1),
            buf: VecDeque::with_capacity(size + 1),
            fresh: 0,
            window: window.collect(),
            bands: (0..BANDS).map(|b| (edge(b), edge(b + 1).max(edge(b) + 1))).collect(),
            before: [0.0; BANDS],
            onsets: VecDeque::with_capacity(HISTORY + 1),
            level: 0.0,
            quiet: 0,
            loud: 0.0,
            ticks: 0,
            hint: None,
            period: None,
            phase: 0.0,
            doubt: 0,
            tapped: false,
        }
    }

    /// Iemand tikte op de tel, `ago` seconden voor het laatste sample (of er
    /// net na, als dat stukje geluid nog moet komen).
    pub fn tap(&mut self, ago: f32) {
        // `phase` telt vanaf het midden van een meting, zie `late`.
        self.phase = (ago - self.late()) * self.fps();
        (self.doubt, self.tapped) = (0, true);
    }

    /// Een klap valt gemiddeld halverwege het stuk geluid van een meting.
    fn late(&self) -> f32 {
        self.window.len() as f32 * 0.5 / self.rate
    }

    /// Het tempo dat iemand meetikte: zoek in die buurt. `None` = vrij zoeken.
    pub fn hint(&mut self, bpm: Option<f32>) {
        self.hint = bpm.filter(|b| (MIN_BPM * 0.9..=MAX_BPM * 1.1).contains(b));
    }

    /// Hoe hard het geluid nu is, 0..=1.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Metingen per seconde, na afronding op hele samples.
    fn fps(&self) -> f32 {
        self.rate / self.hop as f32
    }

    /// Eén sample erbij. Geeft een paar keer per seconde de maat, als die er is.
    pub fn read(&mut self, x: f32) -> Option<Beat> {
        if self.buf.len() == self.window.len() {
            self.buf.pop_front();
        }
        self.buf.push_back(if x.is_finite() { x } else { 0.0 });
        self.fresh += 1;
        if self.fresh < self.hop || self.buf.len() < self.window.len() {
            return None;
        }
        self.fresh = 0;
        self.measure();
        self.ticks += 1;
        if self.ticks < EVERY {
            return None;
        }
        self.ticks = 0;
        self.find()
    }

    /// Eén meting: hoeveel kwam er in elk toongebied bij?
    fn measure(&mut self) {
        let n = self.window.len();
        let power = self.buf.iter().map(|x| x * x).sum::<f32>() / n as f32;
        // Meteen omhoog, rustig omlaag: tussen twee klappen is het niet stil.
        self.level = power.sqrt().max(self.level * 0.97);
        self.quiet = if self.level < QUIET { self.quiet + 1 } else { 0 };
        self.loud = (self.loud * 0.998).max(self.level).max(QUIET);
        let gain = 0.8 / (self.loud * n as f32);
        let mut re: Vec<f32> = self.buf.iter().zip(&self.window).map(|(x, w)| x * w).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let mut rise = 0.0;
        for (b, (from, to)) in self.bands.iter().enumerate() {
            let sum: f32 = (*from..*to).map(|i| re[i] * re[i] + im[i] * im[i]).sum();
            let mag = (sum / (to - from) as f32).sqrt() * gain;
            // Logaritmisch, want zo horen we ook; de vloer houdt ruis erbuiten.
            let now = (1.0 + 2000.0 * mag).ln();
            let up = (now - self.before[b]).max(0.0);
            // De bas draagt meestal de maat.
            rise += if b < BANDS / 4 { 2.0 * up } else { up };
            self.before[b] = now;
        }
        if self.onsets.len() == HISTORY {
            self.onsets.pop_front();
        }
        self.onsets.push_back(rise);
        self.phase += 1.0;
        if let Some(p) = self.period {
            self.phase %= p;
        }
        // Na een paar seconden stilte begint er straks iets nieuws. (Het duurt
        // al even voor `level` gezakt is.)
        if self.quiet as f32 > RATE {
            self.onsets.clear();
            self.period = None;
            (self.doubt, self.tapped) = (0, false);
        }
    }

    /// De pieken los van hoe hard en hoe druk de muziek is.
    fn peaks(&self) -> Option<Vec<f32>> {
        let x: Vec<f32> = self.onsets.iter().copied().collect();
        let mut sums = vec![0.0f32];
        for v in &x {
            sums.push(sums[sums.len() - 1] + v);
        }
        let near = 20;
        let flat = |i: usize| {
            let (a, b) = (i.saturating_sub(near), (i + near + 1).min(x.len()));
            (x[i] - (sums[b] - sums[a]) / (b - a) as f32).max(0.0)
        };
        let out: Vec<f32> = (0..x.len()).map(flat).collect();
        let size = (out.iter().map(|v| v * v).sum::<f32>() / out.len().max(1) as f32).sqrt();
        // Eén harde klap mag niet alles bepalen.
        (size > LIVELY).then(|| out.iter().map(|v| (v / size).min(4.0)).collect())
    }

    fn find(&mut self) -> Option<Beat> {
        if self.quiet > 0 || self.onsets.len() < ENOUGH {
            return None;
        }
        let peaks = self.peaks()?;
        let (period, sure) = self.tempo(&peaks)?;
        let need = if self.period.is_some() { SURE_OFF } else { SURE_ON };
        if sure < need {
            self.period = None;
            return None;
        }
        // Het eerste tempo na het meetikken hoort nog bij die tel.
        let known = self.period.map_or(self.tapped, |p| (p / period - 1.0).abs() < 0.08);
        self.period = Some(period);
        self.place(&peaks, period, known);
        let fps = self.fps();
        let ago = self.phase / fps + self.late();
        Some(Beat { bpm: 60.0 * fps / period, ago })
    }

    /// Lengte van een tel in metingen, en hoe duidelijk de herhaling is.
    fn tempo(&self, peaks: &[f32]) -> Option<(f32, f32)> {
        let fps = self.fps();
        let (short, long) = (60.0 * fps / MAX_BPM, 60.0 * fps / MIN_BPM);
        let lags = (long * 4.0) as usize + 3;
        let mean = peaks.iter().sum::<f32>() / peaks.len() as f32;
        let x: Vec<f32> = peaks.iter().map(|v| v - mean).collect();
        let zero = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
        if zero <= 0.0 {
            return None;
        }
        // Hoeveel lijkt de muziek op zichzelf, `lag` metingen eerder?
        let same: Vec<f32> = (0..lags.min(x.len() * 2 / 3))
            .map(|lag| {
                let s: f32 = x[lag..].iter().zip(&x).map(|(a, b)| a * b).sum();
                s / (x.len() - lag) as f32 / zero
            })
            .collect();
        let at = |lag: f32| -> Option<f32> {
            let i = lag as usize;
            let (a, b) = (same.get(i)?, same.get(i + 1)?);
            Some(a + (b - a) * (lag - i as f32))
        };
        // Een echte maat herhaalt zich ook na twee, drie en vier tellen, en
        // meestal valt er iets op de halve tel.
        let comb = |p: f32| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for (k, w) in [(0.5, 0.5), (1.0, 1.0), (2.0, 1.0), (3.0, 0.5), (4.0, 1.0)] {
                if let Some(v) = at(p * k) {
                    sum += v * w;
                    weight += w;
                }
            }
            sum / weight.max(1.0)
        };
        let (centre, width) = match self.hint {
            Some(bpm) => (60.0 * fps / bpm, 0.12),
            None => (60.0 * fps / LIKELY_BPM, 0.7),
        };
        let mut best: Option<(f32, f32)> = None;
        let mut p = short;
        while p <= long {
            let far = (p / centre).log2() / width;
            // Niet heen en weer springen tussen bijvoorbeeld 80 en 160.
            let stay = self.period.is_some_and(|q| (p / q - 1.0).abs() < 0.04);
            let score = comb(p) * (-0.5 * far * far).exp() * if stay { 1.3 } else { 1.0 };
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((p, score));
            }
            p += 0.1;
        }
        let (p, _) = best?;
        Some((p, comb(p)))
    }

    /// Zoekt waar de tel valt bij dit tempo. `known`: het tempo was al zo.
    fn place(&mut self, peaks: &[f32], period: f32, known: bool) {
        let last = peaks.len() as f32 - 1.0;
        // Hoeveel ligt er op de tellen als de laatste `back` metingen terug was?
        let fit = |back: f32| {
            let (mut sum, mut weight, mut w, mut t) = (0.0, 0.0, 1.0, back);
            while t < PHASE_SPAN as f32 && t < last - 2.0 {
                let i = (last - t).round() as usize;
                let near = 0.5 * (peaks[i - 1] + peaks.get(i + 1).unwrap_or(&0.0));
                sum += w * (peaks[i] + near);
                weight += w;
                w *= 0.88;
                t += period;
            }
            sum / f32::max(weight, 0.1)
        };
        let steps = (period * 2.0) as usize;
        let scores: Vec<f32> = (0..steps).map(|s| fit(s as f32 * 0.5)).collect();
        let Some(top) = (0..steps).max_by(|a, b| scores[*a].total_cmp(&scores[*b])) else {
            return;
        };
        // Het midden van de piek, preciezer dan een halve meting.
        let around = |c: usize| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for d in -4i32..=4 {
                let v = scores[(c as i32 + d).rem_euclid(steps as i32) as usize];
                let v = (v - 0.5 * scores[c]).max(0.0);
                sum += v * d as f32;
                weight += v;
            }
            (c as f32 + if weight > 0.0 { sum / weight } else { 0.0 }) * 0.5
        };
        let best = around(top);
        if !known {
            self.phase = best.rem_euclid(period);
            (self.doubt, self.tapped) = (0, false);
            return;
        }
        let gap = |a: f32, b: f32| (a - b + period * 0.5).rem_euclid(period) - period * 0.5;
        // De beste plek vlak bij waar we al zaten.
        let reach = period * 0.12;
        let near = (0..steps)
            .filter(|s| gap(*s as f32 * 0.5, self.phase).abs() <= reach)
            .max_by(|a, b| scores[*a].total_cmp(&scores[*b]));
        let here = near.map_or(0.0, |s| scores[s]);
        if !self.tapped && gap(best, self.phase).abs() > reach && scores[top] > here * 1.25 {
            self.doubt += 1;
            // Pas verspringen als het een paar seconden duidelijk beter is.
            if self.doubt >= 10 {
                (self.phase, self.doubt) = (best.rem_euclid(period), 0);
            }
            return;
        }
        self.doubt = 0;
        if let Some(s) = near.filter(|_| here > 0.0) {
            self.phase = (self.phase + 0.5 * gap(around(s), self.phase)).rem_euclid(period);
        }
    }
}

/// Snelle Fourier-transformatie op zijn plaats; de lengte is een macht van twee.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        for k in 0..half {
            let (s, c) = (-2.0 * PI * k as f32 / len as f32).sin_cos();
            for a in (k..n).step_by(len) {
                let b = a + half;
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Noise(u32);
    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
        }
    }

    /// Een drumstel: kick op 1 en 3, snare op 2 en 4, hihat op elke halve tel,
    /// een bas en wat ruis. Geeft het geluid; de tellen liggen op `k * 60/bpm`.
    fn drums(bpm: f32, seconds: f32, sr: f32, level: f32) -> Vec<f32> {
        let beat = 60.0 / bpm;
        let mut noise = Noise(12345);
        (0..(seconds * sr) as usize)
            .map(|i| {
                let t = i as f32 / sr;
                let k = (t / beat) as usize;
                let since = t - k as f32 * beat;
                let hat = t % (beat / 2.0);
                let n = noise.next();
                let kick = (2.0 * PI * 55.0 * since).sin() * (-since * 18.0).exp();
                let drum = if k.is_multiple_of(2) { kick } else { 0.7 * n * (-since * 25.0).exp() };
                let bass = 0.15 * (2.0 * PI * [55.0, 65.4, 49.0, 73.4][k / 4 % 4] * t).sin();
                level * (0.6 * drum + 0.15 * n * (-hat * 60.0).exp() + bass + 0.01 * n)
            })
            .collect()
    }

    /// Alle uitkomsten, met het moment (in seconden) waarop ze kwamen.
    fn listen(f: &mut BeatFinder, x: &[f32], sr: f32) -> Vec<(f32, Beat)> {
        x.iter()
            .enumerate()
            .filter_map(|(i, v)| f.read(*v).map(|b| ((i + 1) as f32 / sr, b)))
            .collect()
    }

    /// Hoe ver een gevonden tel naast een echte ligt, in seconden.
    fn off(at: f32, b: Beat, bpm: f32) -> f32 {
        let beat = 60.0 / bpm;
        (at - b.ago + beat / 2.0).rem_euclid(beat) - beat / 2.0
    }

    #[test]
    fn tempo_en_tel_bij_allerlei_snelheden() {
        for (sr, tempos) in [(44_100.0, &[100.0, 161.5][..]), (48_000.0, &[84.0, 120.0, 140.0])] {
            for &bpm in tempos {
                let mut f = BeatFinder::new(sr as u32);
                let got = listen(&mut f, &drums(bpm, 12.0, sr, 0.5), sr);
                assert!(got[0].0 < 6.0, "{bpm}: pas na {} s", got[0].0);
                for (at, b) in got.iter().filter(|(at, _)| *at > 8.0) {
                    assert!((b.bpm - bpm).abs() < 1.0, "{bpm} BPM werd {}", b.bpm);
                    let d = off(*at, *b, bpm);
                    assert!(d.abs() < 0.02, "{bpm} BPM: tel {d} s ernaast");
                }
            }
        }
    }

    #[test]
    fn zacht_geluid_werkt_ook() {
        let mut f = BeatFinder::new(48_000);
        let got = listen(&mut f, &drums(110.0, 10.0, 48_000.0, 0.02), 48_000.0);
        assert!((got.last().unwrap().1.bpm - 110.0).abs() < 1.0);
    }

    #[test]
    fn stilte_en_ruis_zijn_geen_maat() {
        let mut f = BeatFinder::new(48_000);
        assert!(listen(&mut f, &vec![0.0; 480_000], 48_000.0).is_empty());
        let mut n = Noise(99);
        let hiss: Vec<f32> = (0..960_000).map(|_| 0.2 * n.next()).collect();
        assert!(listen(&mut f, &hiss, 48_000.0).is_empty());
        let tone: Vec<f32> = (0..960_000).map(|i| 0.3 * (i as f32 * 0.03).sin()).collect();
        assert!(listen(&mut f, &tone, 48_000.0).len() < 8);
    }

    #[test]
    fn volgend_nummer_met_ander_tempo() {
        let sr = 48_000.0;
        let mut f = BeatFinder::new(48_000);
        listen(&mut f, &drums(125.0, 12.0, sr, 0.5), sr);
        // Zonder pauze: na een seconde of tien is de nieuwe maat er.
        let got = listen(&mut f, &drums(92.0, 14.0, sr, 0.5), sr);
        let (at, b) = *got.last().unwrap();
        assert!((b.bpm - 92.0).abs() < 1.0, "{}", b.bpm);
        assert!(off(at, b, 92.0).abs() < 0.03);
        // Met een pauze gaat het sneller.
        assert!(listen(&mut f, &vec![0.0; 168_000], sr).len() < 10);
        let got = listen(&mut f, &drums(132.0, 6.0, sr, 0.5), sr);
        assert!((got.last().unwrap().1.bpm - 132.0).abs() < 1.5);
    }

    #[test]
    fn meetikken_legt_de_tel_vast() {
        let sr = 48_000.0;
        let x = drums(120.0, 30.0, sr, 0.5);
        let mut f = BeatFinder::new(48_000);
        listen(&mut f, &x[..480_000], sr);
        // Op 10,27 s: net na de halve tel. De hihat daar is de nieuwe tel.
        f.read(0.0);
        listen(&mut f, &x[480_000..492_960], sr);
        f.tap(0.0);
        for (at, b) in listen(&mut f, &x[492_960..], sr) {
            let d = off(at + 10.27 - 0.25, b, 120.0);
            assert!(d.abs() < 0.04, "{at}: {d}");
        }
    }

    #[test]
    fn meetikken_kiest_dubbel_of_half() {
        let sr = 48_000.0;
        let x = drums(80.0, 12.0, sr, 0.5);
        for bpm in [80.0, 160.0] {
            let mut f = BeatFinder::new(48_000);
            f.hint(Some(bpm + 2.0));
            let got = listen(&mut f, &x, sr);
            assert!((got.last().unwrap().1.bpm - bpm).abs() < 1.5, "{bpm}");
        }
    }
}
