//! Tijdcode en tijdstippen: cues die op een vast moment starten.
//!
//! [`TimeCode`] is uren:minuten:seconden:beelden, zoals in MTC en Art-Net.
//! [`DayTime`] is een tijd op de klok. [`Chase`] en [`ClockChase`] bepalen welke
//! cue aan de beurt is als de tijd verder loopt of verspringt.

use std::fmt;
use std::str::FromStr;
use sterklicht_lang::tr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::cue::{CueList, CueNumber, Trigger};

/// Beelden per seconde van de tijdcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Rate {
    #[serde(rename = "24")]
    Fps24,
    #[default]
    #[serde(rename = "25")]
    Fps25,
    /// 29,97 beelden met drop-frame (NTSC).
    #[serde(rename = "29.97")]
    Drop30,
    #[serde(rename = "30")]
    Fps30,
}

impl Rate {
    /// De code die MTC en Art-Net allebei gebruiken.
    pub fn from_code(code: u8) -> Self {
        match code & 3 {
            0 => Rate::Fps24,
            1 => Rate::Fps25,
            2 => Rate::Drop30,
            _ => Rate::Fps30,
        }
    }

    /// Hoeveel beeldnummers er in een seconde passen.
    fn nominal(self) -> u32 {
        match self {
            Rate::Fps24 => 24,
            Rate::Fps25 => 25,
            Rate::Drop30 | Rate::Fps30 => 30,
        }
    }

    /// Echte beelden per seconde.
    pub fn fps(self) -> f64 {
        match self {
            Rate::Drop30 => 30_000.0 / 1001.0,
            r => r.nominal() as f64,
        }
    }

    fn frames_per_day(self) -> u64 {
        match self {
            Rate::Drop30 => 24 * 6 * 17_982,
            r => 86_400 * r.nominal() as u64,
        }
    }
}

/// Een tijdcode: uren, minuten, seconden en beelden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TimeCode {
    pub h: u8,
    pub m: u8,
    pub s: u8,
    pub f: u8,
}

impl TimeCode {
    /// `None` als een deel niet kan (bijv. 61 seconden).
    pub fn new(h: u8, m: u8, s: u8, f: u8) -> Option<Self> {
        (h < 24 && m < 60 && s < 60 && f < 30).then_some(TimeCode { h, m, s, f })
    }

    /// Beelden sinds 00:00:00:00.
    pub fn frames(self, rate: Rate) -> u64 {
        let minutes = self.h as u64 * 60 + self.m as u64;
        let n = rate.nominal() as u64;
        let f = (self.f as u64).min(n - 1);
        let total = (minutes * 60 + self.s as u64) * n + f;
        if rate == Rate::Drop30 {
            // Elke minuut vallen beeld 0 en 1 weg, behalve elke tiende minuut.
            total.saturating_sub(2 * (minutes - minutes / 10))
        } else {
            total
        }
    }

    pub fn from_frames(frames: u64, rate: Rate) -> Self {
        let mut t = frames % rate.frames_per_day();
        if rate == Rate::Drop30 {
            let (tens, rest) = (t / 17_982, t % 17_982);
            t += 18 * tens + if rest >= 1800 { 2 * ((rest - 1800) / 1798 + 1) } else { 0 };
        }
        let n = rate.nominal() as u64;
        let secs = t / n;
        TimeCode {
            h: (secs / 3600 % 24) as u8,
            m: (secs / 60 % 60) as u8,
            s: (secs % 60) as u8,
            f: (t % n) as u8,
        }
    }

    /// De tijdcode zoveel seconden later (na 24 uur weer vanaf 0).
    pub fn plus(self, secs: f64, rate: Rate) -> Self {
        Self::from_frames(self.frames(rate) + (secs.max(0.0) * rate.fps()) as u64, rate)
    }

    /// Ongeveer in seconden, om te zien hoe groot een sprong is.
    fn secs(self) -> f64 {
        self.h as f64 * 3600.0 + self.m as f64 * 60.0 + self.s as f64 + self.f as f64 / 30.0
    }
}

impl fmt::Display for TimeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}:{:02}", self.h, self.m, self.s, self.f)
    }
}

/// Splitst "1:02:03" in getallen; `None` als er iets anders in staat.
fn numbers(s: &str) -> Option<Vec<u8>> {
    s.trim()
        .split([':', ';', '.', ','])
        .map(|p| {
            let p = p.trim();
            (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())?
        })
        .collect()
}

impl FromStr for TimeCode {
    type Err = String;
    /// `1:02:03:12`, zonder beelden `1:02:03`, of alleen `2:03` (minuten en seconden).
    fn from_str(s: &str) -> Result<Self, String> {
        let t = match numbers(s).as_deref() {
            Some([h, m, s, f]) => TimeCode::new(*h, *m, *s, *f),
            Some([h, m, s]) => TimeCode::new(*h, *m, *s, 0),
            Some([m, s]) => TimeCode::new(0, *m, *s, 0),
            _ => None,
        };
        t.ok_or_else(|| tr!("\"{}\" is geen geldige tijdcode (bijv. 00:01:30:00)" => "\"{}\" is not a valid timecode (e.g. 00:01:30:00)", s.trim()))
    }
}

/// Een tijd op de klok, in de tijdzone van de computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct DayTime {
    pub h: u8,
    pub m: u8,
    pub s: u8,
}

impl DayTime {
    /// Seconden sinds middernacht.
    pub fn secs(self) -> u32 {
        self.h as u32 * 3600 + self.m as u32 * 60 + self.s as u32
    }
}

impl fmt::Display for DayTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.h, self.m, self.s)
    }
}

impl FromStr for DayTime {
    type Err = String;
    /// `19:45` of `19:45:30`.
    fn from_str(s: &str) -> Result<Self, String> {
        let t = match numbers(s).as_deref() {
            Some([h, m, s]) => TimeCode::new(*h, *m, *s, 0),
            Some([h, m]) => TimeCode::new(*h, *m, 0, 0),
            _ => None,
        };
        t.map(|t| DayTime { h: t.h, m: t.m, s: t.s })
            .ok_or_else(|| tr!("\"{}\" is geen geldig tijdstip (bijv. 19:45)" => "\"{}\" is not a valid clock time (e.g. 19:45)", s.trim()))
    }
}

macro_rules! as_text {
    ($t:ty) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}
as_text!(TimeCode);
as_text!(DayTime);

/// Sprongen terug tot zoveel seconden tellen niet: dat is ruis van de bron.
const JITTER: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Last {
    /// Nog niets gezien, of het volgen is net aangezet.
    #[default]
    Unknown,
    /// Bewust opnieuw begonnen (teruggezet naar het begin of naar een tijd).
    Restart,
    At(TimeCode),
}

/// Volgt de tijdcode door de cuelijst.
///
/// Loopt de tijd vooruit, dan start de laatste cue die net voorbijkwam. Springt
/// hij, dan volgt de cue die op die plek hoort te staan.
#[derive(Debug, Default)]
pub struct Chase {
    last: Last,
}

fn code_of(cues: &CueList, i: usize) -> Option<TimeCode> {
    match cues.cues.get(i)?.trigger {
        Trigger::Timecode { at } => Some(at),
        _ => None,
    }
}

/// De laatste cue met een tijdcode in het bereik. Bij gelijke tijden wint de
/// cue die lager in de lijst staat.
fn latest(cues: &CueList, inside: impl Fn(TimeCode) -> bool) -> Option<usize> {
    (0..cues.cues.len())
        .filter_map(|i| Some((code_of(cues, i)?, i)))
        .filter(|(at, _)| inside(*at))
        .max()
        .map(|(_, i)| i)
}

impl Chase {
    /// Vergeet waar de tijdcode was, bijvoorbeeld als het volgen aangaat.
    pub fn forget(&mut self) {
        self.last = Last::Unknown;
    }

    /// De tijd is bewust ergens anders gezet: daar opnieuw beginnen.
    pub fn restart(&mut self) {
        self.last = Last::Restart;
    }

    /// De tijdcode staat nu op `now`: welke cue moet er starten?
    pub fn step(
        &mut self,
        cues: &CueList,
        current: Option<usize>,
        now: TimeCode,
    ) -> Option<CueNumber> {
        let index = match self.last {
            // Staat de lijst al in het stuk dat bij deze tijd hoort (ook als er
            // daarna cues vanzelf volgden), dan blijft hij daar.
            Last::Unknown => latest(cues, |at| at <= now).filter(|i| {
                let here =
                    current.and_then(|c| (0..=c).rev().find(|x| code_of(cues, *x).is_some()));
                here != Some(*i)
            }),
            Last::Restart => latest(cues, |at| at <= now),
            Last::At(l) if now > l => {
                latest(cues, |at| at > l && at <= now).filter(|i| current != Some(*i))
            }
            Last::At(l) if l.secs() - now.secs() < JITTER => return None,
            Last::At(_) => latest(cues, |at| at <= now).filter(|i| current != Some(*i)),
        };
        self.last = Last::At(now);
        Some(cues.cues[index?].number)
    }
}

/// Een sprong van de klok groter dan dit telt niet als "voorbijkomen"
/// (slaapstand, klok verzet), zodat er dan geen oude cues starten.
const CLOCK_GAP: i64 = 60;
const DAY: i64 = 86_400;

/// Volgt de klok: start een cue als zijn tijdstip voorbijkomt.
#[derive(Debug, Default)]
pub struct ClockChase {
    last: Option<i64>,
}

impl ClockChase {
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// Doe alsof het `now` seconden na middernacht was: alles daarna start nog.
    pub fn resume_from(&mut self, now: u32) {
        self.last = Some(now as i64);
    }

    /// Het is nu `now` seconden na middernacht: welke cue moet er starten?
    pub fn step(&mut self, cues: &CueList, now: u32) -> Option<CueNumber> {
        let now = now as i64;
        let Some(last) = self.last else {
            self.last = Some(now);
            return None;
        };
        let mut passed = now - last;
        if passed < -DAY / 2 {
            passed += DAY; // middernacht
        } else if (-3600..0).contains(&passed) {
            // Klok een stukje teruggezet (gelijkgezet, wintertijd): wachten tot
            // hij weer voorbij is, zodat een cue niet twee keer start.
            return None;
        }
        self.last = Some(now);
        if !(1..=CLOCK_GAP).contains(&passed) {
            return None;
        }
        cues.cues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c.trigger {
                Trigger::Clock { at } => {
                    let since = (at.secs() as i64 - last).rem_euclid(DAY);
                    (since > 0 && since <= passed).then_some((since, i))
                }
                _ => None,
            })
            .max()
            .map(|(_, i)| cues.cues[i].number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cue::Cue;

    fn tc(s: &str) -> TimeCode {
        s.parse().unwrap()
    }

    fn list(triggers: &[Trigger]) -> CueList {
        let mut l = CueList::default();
        for (i, t) in triggers.iter().enumerate() {
            let mut c = Cue::new(CueNumber::whole(i as u32 + 1));
            c.trigger = *t;
            l.cues.push(c);
        }
        l
    }

    fn at(s: &str) -> Trigger {
        Trigger::Timecode { at: tc(s) }
    }

    fn cue(n: u32) -> Option<CueNumber> {
        Some(CueNumber::whole(n))
    }

    #[test]
    fn tijden_lezen_en_schrijven() {
        assert_eq!(tc("1:02:03:12").to_string(), "01:02:03:12");
        assert_eq!(tc("2:03").to_string(), "00:02:03:00");
        assert_eq!(tc("00:01:30").to_string(), "00:01:30:00");
        for bad in ["", "90", "1:60", "24:00:00:00", "0:0:0:30", "a:b", "1::2", "-1:00", "1:300"] {
            assert!(bad.parse::<TimeCode>().is_err(), "{bad}");
        }
        let d: DayTime = "19:45".parse().unwrap();
        assert_eq!((d.to_string().as_str(), d.secs()), ("19:45:00", 71_100));
        assert!("25:00".parse::<DayTime>().is_err());
        let t: Trigger = serde_json::from_str(r#"{"kind":"timecode","at":"00:01:02:03"}"#).unwrap();
        assert_eq!(t, at("0:1:2:3"));
        assert_eq!(
            serde_json::to_string(&Trigger::Clock { at: d }).unwrap(),
            r#"{"kind":"clock","at":"19:45:00"}"#
        );
    }

    #[test]
    fn beelden_heen_en_terug() {
        for rate in [Rate::Fps24, Rate::Fps25, Rate::Drop30, Rate::Fps30] {
            for f in (0..rate.frames_per_day()).step_by(997).chain(0..40_000) {
                assert_eq!(TimeCode::from_frames(f, rate).frames(rate), f, "{rate:?} {f}");
            }
            assert_eq!(TimeCode::from_frames(rate.frames_per_day(), rate), TimeCode::default());
        }
        // Drop-frame: na 00:00:59:29 komt 00:01:00:02, maar minuut 10 slaat niets over.
        assert_eq!(TimeCode::from_frames(1800, Rate::Drop30), tc("0:1:0:2"));
        assert_eq!(TimeCode::from_frames(17_982, Rate::Drop30), tc("0:10:0:0"));
        assert_eq!(tc("0:0:59:24").plus(1.0, Rate::Fps25), tc("0:1:0:24"));
    }

    #[test]
    fn cues_starten_als_de_tijdcode_voorbijkomt() {
        let l = list(&[at("0:05"), Trigger::Go, at("0:10"), at("0:20")]);
        let mut c = Chase::default();
        assert_eq!(c.step(&l, None, tc("0:0:0:0")), None);
        assert_eq!(c.step(&l, None, tc("0:0:4:24")), None);
        assert_eq!(c.step(&l, None, tc("0:0:5:1")), cue(1), "ook als het beeld zelf ontbreekt");
        assert_eq!(c.step(&l, Some(0), tc("0:0:5:2")), None, "maar één keer");
        assert_eq!(c.step(&l, Some(0), tc("0:0:5:0")), None, "ruis terug telt niet");
        assert_eq!(c.step(&l, Some(0), tc("0:0:5:3")), None);
        // Al met de hand gestart: niet nog eens.
        assert_eq!(c.step(&l, Some(2), tc("0:0:10:0")), None);
        // Twee cues in één stap: de laatste.
        let mut c = Chase::default();
        c.step(&l, None, tc("0:01"));
        assert_eq!(c.step(&l, None, tc("0:12")), cue(3));
    }

    #[test]
    fn springen_in_de_tijd() {
        let l = list(&[at("0:05"), Trigger::Follow, at("0:10"), at("0:20")]);
        // Halverwege aanhaken: de cue die daar hoort.
        let mut c = Chase::default();
        assert_eq!(c.step(&l, None, tc("0:15")), cue(3));
        // Terugspoelen.
        assert_eq!(c.step(&l, Some(2), tc("0:06")), cue(1));
        assert_eq!(c.step(&l, Some(0), tc("0:02")), None, "voor de eerste cue: laten staan");
        // Na herstel van Sterklicht staat de lijst al goed, ook na een Follow-cue.
        c.forget();
        assert_eq!(c.step(&l, Some(1), tc("0:07")), None);
        // Bewust opnieuw beginnen start wel.
        c.restart();
        assert_eq!(c.step(&l, Some(0), tc("0:05")), cue(1));
    }

    #[test]
    fn cues_op_een_tijdstip() {
        let clock = |s: &str| Trigger::Clock { at: s.parse().unwrap() };
        let l = list(&[clock("19:45"), clock("23:59:59"), clock("0:00")]);
        let mut c = ClockChase::default();
        let t = |s: &str| s.parse::<DayTime>().unwrap().secs();
        assert_eq!(c.step(&l, t("20:00")), None, "later gestart: geen oude cue");
        c.forget();
        assert_eq!(c.step(&l, t("19:44:59")), None);
        assert_eq!(c.step(&l, t("19:45")), cue(1));
        assert_eq!(c.step(&l, t("19:44:58")), None, "klok gelijkgezet");
        assert_eq!(c.step(&l, t("19:45")), None, "niet dubbel");
        assert_eq!(c.step(&l, t("19:45:01")), None);
        assert_eq!(c.step(&l, t("23:59:58")), None, "sprong: niets starten");
        assert_eq!(c.step(&l, t("23:59:59")), cue(2));
        assert_eq!(c.step(&l, t("0:00")), cue(3), "over middernacht");
        assert_eq!(c.step(&l, t("0:00:01")), None);
    }
}
