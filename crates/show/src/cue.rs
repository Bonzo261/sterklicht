//! De cuelijst, met tracking.
//!
//! Een cue bewaart alleen wat hij verandert. Een waarde loopt door ("trackt")
//! tot een latere cue hem verandert. Wil je dat een wijziging alleen in één cue
//! geldt, dan sla je hem "alleen deze cue" op: de volgende cue krijgt dan de
//! oude waarde terug.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;
use sterklicht_lang::tr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::effect::Effect;
use crate::fixture::Attribute;
use crate::values::{merge, Value, Values};

/// Cuenummer met maximaal 3 decimalen, zoals 1, 2.5 of 10.25.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueNumber(u32);

impl CueNumber {
    pub fn whole(n: u32) -> Self {
        CueNumber(n * 1000)
    }

    /// Het eerstvolgende hele nummer na dit nummer.
    pub fn next_whole(self) -> Self {
        CueNumber((self.0 / 1000 + 1) * 1000)
    }
}

impl fmt::Display for CueNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0 / 1000;
        let frac = self.0 % 1000;
        if frac == 0 {
            write!(f, "{whole}")
        } else {
            let s = format!("{frac:03}");
            write!(f, "{whole}.{}", s.trim_end_matches('0'))
        }
    }
}

impl FromStr for CueNumber {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim().replace(',', ".");
        let err = || tr!("\"{s}\" is geen geldig cuenummer (bijv. 5 of 2.5)" => "\"{s}\" is not a valid cue number (e.g. 5 or 2.5)");
        let (w, f) = s.split_once('.').unwrap_or((&s, ""));
        if w.is_empty()
            || f.len() > 3
            || !w.bytes().all(|b| b.is_ascii_digit())
            || !f.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(err());
        }
        let whole: u32 = w.parse().map_err(|_| err())?;
        let frac: u32 =
            if f.is_empty() { 0 } else { format!("{f:0<3}").parse().map_err(|_| err())? };
        if whole > 99_999 || (whole == 0 && frac == 0) {
            return Err(tr(
                "cuenummers gaan van 0.001 tot 99999",
                "cue numbers go from 0.001 to 99999",
            )
            .into());
        }
        Ok(CueNumber(whole * 1000 + frac))
    }
}

impl Serialize for CueNumber {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for CueNumber {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

fn default_fade() -> f64 {
    3.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub number: CueNumber,
    #[serde(default)]
    pub label: String,
    /// Fade-tijd in seconden voor wat omhoog gaat (en voor kleur en positie).
    #[serde(default = "default_fade")]
    pub fade_in: f64,
    /// Fade-tijd in seconden voor intensiteit die omlaag gaat.
    #[serde(default = "default_fade")]
    pub fade_out: f64,
    /// Wachttijd in seconden voordat de fade begint.
    #[serde(default)]
    pub delay: f64,
    /// Alleen de wijzigingen van deze cue.
    #[serde(default)]
    pub values: Values,
    /// Effecten die in deze cue beginnen (of een eerder effect met hetzelfde
    /// id aanpassen). Ze lopen door ("tracken") in de volgende cues.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    /// Stopt de effecten van eerdere cues.
    #[serde(default, skip_serializing_if = "is_false")]
    pub effects_off: bool,
    /// Rookstoot of haze-timer bij GO naar deze cue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smoke: Option<crate::smoke::CueSmoke>,
    /// Hoe deze cue start: met GO, of vanzelf na de vorige cue.
    #[serde(default, skip_serializing_if = "Trigger::is_go")]
    pub trigger: Trigger,
    /// Eigen tijden voor kleur, positie en beam (leeg = de fade in van de cue).
    #[serde(default, skip_serializing_if = "GroupTimes::is_empty")]
    pub times: GroupTimes,
    /// Part cues: lampen met eigen fade in, fade uit en delay binnen deze cue.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// Scènekop: begint hier een nieuwe scène, dan staat die naam boven de cue.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scene: String,
    /// Notitie voor de operator, bijv. "wacht op de deur".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Een deel van een cue: deze lampen krijgen eigen tijden (in plaats van die
/// van de cue). Eigen tijden voor kleur, positie en beam gelden ook hier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub fixtures: Vec<u32>,
    pub fade_in: f64,
    pub fade_out: f64,
    #[serde(default)]
    pub delay: f64,
}

/// Controleert de delen: geldige tijden, en geen lamp in twee delen.
pub fn check_parts(parts: &[Part]) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for (i, p) in parts.iter().enumerate() {
        if p.fixtures.is_empty() {
            return Err(tr!("deel {} heeft geen lampen" => "part {} has no fixtures", i + 1));
        }
        for x in [p.fade_in, p.fade_out, p.delay] {
            if !(0.0..=3600.0).contains(&x) || x.is_nan() {
                return Err(tr(
                    "tijden gaan van 0 tot 3600 seconden",
                    "times go from 0 to 3600 seconds",
                )
                .into());
            }
        }
        for f in &p.fixtures {
            if !seen.insert(*f) {
                return Err(tr!("lamp {f} staat in twee delen" => "fixture {f} is in two parts"));
            }
        }
    }
    Ok(())
}

/// Hoe een cue start.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    /// Met GO (gewoon).
    #[default]
    Go,
    /// Vanzelf zodra de vorige cue helemaal klaar is (fade en delay).
    Follow,
    /// Vanzelf, een aantal seconden nadat de vorige cue begon.
    Wait { seconds: f64 },
    /// Als de tijdcode dit punt passeert.
    Timecode { at: crate::timecode::TimeCode },
    /// Elke dag op dit tijdstip.
    Clock { at: crate::timecode::DayTime },
}

impl Trigger {
    pub fn is_go(&self) -> bool {
        *self == Trigger::Go
    }

    /// Start deze cue door de tijd (tijdcode of klok), los van de vorige cue?
    pub fn is_timed(&self) -> bool {
        matches!(self, Trigger::Timecode { .. } | Trigger::Clock { .. })
    }
}

/// Fade en delay voor één soort eigenschappen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub fade: f64,
    #[serde(default)]
    pub delay: f64,
}

/// Eigen tijden per soort. Intensiteit volgt altijd fade in/uit en delay van de cue.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct GroupTimes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Timing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Timing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam: Option<Timing>,
}

impl GroupTimes {
    pub fn is_empty(&self) -> bool {
        self.color.is_none() && self.position.is_none() && self.beam.is_none()
    }

    /// De eigen tijd voor de soort van dit attribuut, als die er is.
    pub fn of(&self, attr: &crate::fixture::Attribute) -> Option<Timing> {
        match attr.group() {
            crate::fixture::Group::Color => self.color,
            crate::fixture::Group::Position => self.position,
            crate::fixture::Group::Beam => self.beam,
            _ => None,
        }
    }

    /// Klopt elke tijd (0 tot 3600 s)?
    pub fn check(&self) -> Result<(), String> {
        for t in [self.color, self.position, self.beam].into_iter().flatten() {
            for x in [t.fade, t.delay] {
                if !(0.0..=3600.0).contains(&x) || x.is_nan() {
                    return Err(tr(
                        "tijden gaan van 0 tot 3600 seconden",
                        "times go from 0 to 3600 seconds",
                    )
                    .into());
                }
            }
        }
        Ok(())
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Zet effecten in een lijst: hetzelfde id vervangt, een nieuw id komt erbij.
pub fn merge_effects(list: &mut Vec<Effect>, extra: &[Effect]) {
    for e in extra {
        match list.iter_mut().find(|x| x.id == e.id) {
            Some(x) => *x = e.clone(),
            None => list.push(e.clone()),
        }
    }
}

impl Cue {
    pub fn new(number: CueNumber) -> Self {
        Cue {
            number,
            label: String::new(),
            fade_in: 3.0,
            fade_out: 3.0,
            delay: 0.0,
            values: Values::new(),
            effects: Vec::new(),
            effects_off: false,
            smoke: None,
            trigger: Trigger::Go,
            times: GroupTimes::default(),
            parts: Vec::new(),
            scene: String::new(),
            note: String::new(),
        }
    }
}

/// Hoe een opname met de bestaande cues omgaat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordMode {
    /// Gewoon: de wijziging trackt door naar volgende cues.
    Track,
    /// Alleen deze cue: de volgende cue zet de oude waarde terug.
    CueOnly,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CueList {
    #[serde(default)]
    pub cues: Vec<Cue>,
}

impl CueList {
    pub fn index_of(&self, number: CueNumber) -> Option<usize> {
        self.cues.iter().position(|c| c.number == number)
    }

    /// Alle waarden zoals ze gelden in cue `index` (tracking), zonder beginwaarden.
    pub fn tracked(&self, index: usize) -> Values {
        let mut state = Values::new();
        for c in self.cues.iter().take(index + 1) {
            merge(&mut state, &c.values);
        }
        state
    }

    /// De effecten die in cue `index` lopen (tracking).
    pub fn tracked_effects(&self, index: usize) -> Vec<Effect> {
        let mut list = Vec::new();
        for c in self.cues.iter().take(index + 1) {
            if c.effects_off {
                list.clear();
            }
            merge_effects(&mut list, &c.effects);
        }
        list
    }

    /// Effecten opnemen in cue `index` (bij een bestaand id: vervangen).
    pub fn add_effects(&mut self, index: usize, effects: &[Effect]) {
        if let Some(c) = self.cues.get_mut(index) {
            merge_effects(&mut c.effects, effects);
        }
    }

    /// Hoogste effect-id in de cuelijst (nieuwe effecten krijgen een hoger id).
    pub fn max_effect_id(&self) -> u32 {
        self.cues.iter().flat_map(|c| c.effects.iter().map(|e| e.id)).max().unwrap_or(0)
    }

    /// Volgend vrij heel nummer na de laatste cue.
    pub fn next_number(&self) -> CueNumber {
        self.cues.last().map_or(CueNumber::whole(1), |c| c.number.next_whole())
    }

    /// Nummer voor een nieuwe cue direct na `after` (bijv. 2 → 3, of 2.5 als 3 al bestaat).
    pub fn number_after(&self, after: Option<CueNumber>) -> CueNumber {
        let Some(after) = after else { return self.next_number() };
        let next = self.cues.iter().map(|c| c.number).find(|n| *n > after);
        let candidate = after.next_whole();
        match next {
            None => candidate,
            Some(n) if candidate < n => candidate,
            Some(n) => {
                let mid = CueNumber((after.0 + n.0) / 2);
                if mid == after {
                    CueNumber(after.0 + 1)
                } else {
                    mid
                }
            }
        }
    }

    /// Maakt een nieuwe cue met deze waarden. Bestaat het nummer al, dan is dat een fout.
    /// `default` geeft de beginwaarde van een attribuut (nodig voor "alleen deze cue").
    pub fn record(
        &mut self,
        number: CueNumber,
        values: Values,
        mode: RecordMode,
        default: &dyn Fn(u32, &Attribute) -> u16,
    ) -> Result<usize, String> {
        if self.index_of(number).is_some() {
            return Err(
                tr!("cue {number} bestaat al; kies Bijwerken of een ander nummer" => "cue {number} already exists; choose Update or another number"),
            );
        }
        let index = self.cues.iter().position(|c| c.number > number).unwrap_or(self.cues.len());
        let mut cue = Cue::new(number);
        // Fade-tijden van de vorige cue overnemen, dat is meestal wat je wilt.
        if let Some(prev) = index.checked_sub(1).and_then(|i| self.cues.get(i)) {
            cue.fade_in = prev.fade_in;
            cue.fade_out = prev.fade_out;
        }
        self.cues.insert(index, cue);
        self.write(index, values, mode, default);
        Ok(index)
    }

    /// Kopieert cue `from` naar een nieuwe cue `to`: met precies hetzelfde beeld
    /// (alle getrackte waarden), label en tijden. De cues erna blijven zoals ze
    /// waren ("alleen deze cue").
    pub fn copy(
        &mut self,
        from: CueNumber,
        to: CueNumber,
        default: &dyn Fn(u32, &Attribute) -> u16,
    ) -> Result<usize, String> {
        let src = self
            .index_of(from)
            .ok_or_else(|| tr!("cue {from} bestaat niet" => "cue {from} does not exist"))?;
        let (label, times) = {
            let c = &self.cues[src];
            (c.label.clone(), (c.fade_in, c.fade_out, c.delay))
        };
        let mut values = self.tracked(src);
        // Wat op de nieuwe plek nog aan staat maar in de bron niet: terug naar beginwaarde.
        let at = self.cues.iter().position(|c| c.number > to).unwrap_or(self.cues.len());
        if let Some(prev) = at.checked_sub(1) {
            for (f, attrs) in self.tracked(prev) {
                for a in attrs.into_keys() {
                    // Een pixel met een eigen kleur: de lamp als geheel terugzetten
                    // is genoeg, dat wist de pixels.
                    let a = if a.is_color_mix() { a.base().clone() } else { a };
                    let d = default(f, &a);
                    values.entry(f).or_default().entry(a).or_insert(Value::Raw(d));
                }
            }
        }
        let effects = self.tracked_effects(src);
        let index = self.record(to, values, RecordMode::CueOnly, default)?;
        let c = &mut self.cues[index];
        // Precies dezelfde effecten: eerst alles uit, dan die van de bron.
        c.effects = effects;
        c.effects_off = true;
        c.label = label;
        (c.fade_in, c.fade_out, c.delay) = times;
        Ok(index)
    }

    /// Voegt waarden toe aan een bestaande cue.
    pub fn update(
        &mut self,
        number: CueNumber,
        values: Values,
        mode: RecordMode,
        default: &dyn Fn(u32, &Attribute) -> u16,
    ) -> Result<usize, String> {
        let index = self
            .index_of(number)
            .ok_or_else(|| tr!("cue {number} bestaat niet" => "cue {number} does not exist"))?;
        self.write(index, values, mode, default);
        Ok(index)
    }

    fn write(
        &mut self,
        index: usize,
        values: Values,
        mode: RecordMode,
        default: &dyn Fn(u32, &Attribute) -> u16,
    ) {
        if mode == RecordMode::CueOnly && index + 1 < self.cues.len() {
            // De volgende cue zet de waarde van vóór deze cue terug, tenzij hij
            // zelf al iets voor dat attribuut heeft.
            let state = self.tracked(index);
            let mut restore = Values::new();
            for (f, attrs) in &values {
                for a in attrs.keys() {
                    let next = self.cues[index + 1].values.get(f);
                    let sets = |a: &Attribute| next.is_some_and(|m| m.contains_key(a));
                    if sets(a) || (a.is_color_mix() && sets(a.base())) {
                        continue;
                    }
                    // Wat gold er in deze cue vóór de wijziging? Anders de beginwaarde.
                    let was = state.get(f);
                    let get = |a: &Attribute| was.and_then(|m| m.get(a)).copied();
                    let old = get(a)
                        .or_else(|| if a.is_color_mix() { get(a.base()) } else { None })
                        .unwrap_or_else(|| Value::Raw(default(*f, a)));
                    let back = restore.entry(*f).or_default();
                    back.insert(a.clone(), old);
                    // Een kleur voor de hele lamp wiste de eigen kleur van pixels.
                    if a.pixel().is_none() && a.is_color_mix() {
                        for (k, v) in was.into_iter().flatten() {
                            if k.pixel().is_some() && k.base() == a && !sets(k) {
                                back.insert(k.clone(), *v);
                            }
                        }
                    }
                }
            }
            // Wat de volgende cue zelf zet, gaat voor.
            merge(&mut restore, &self.cues[index + 1].values);
            self.cues[index + 1].values = restore;
        }
        merge(&mut self.cues[index].values, &values);
    }

    pub fn delete(&mut self, number: CueNumber) -> Result<(), String> {
        let index = self
            .index_of(number)
            .ok_or_else(|| tr!("cue {number} bestaat niet" => "cue {number} does not exist"))?;
        // Wat deze cue veranderde en de volgende niet, loopt nu niet meer door;
        // dat is bij tracking de bedoeling.
        self.cues.remove(index);
        Ok(())
    }

    /// Wijzigt nummer, label of tijden van een cue.
    pub fn edit(
        &mut self,
        number: CueNumber,
        new_number: Option<CueNumber>,
        label: Option<String>,
        times: (Option<f64>, Option<f64>, Option<f64>),
    ) -> Result<(), String> {
        let index = self
            .index_of(number)
            .ok_or_else(|| tr!("cue {number} bestaat niet" => "cue {number} does not exist"))?;
        for t in [times.0, times.1, times.2].into_iter().flatten() {
            if !(0.0..=3600.0).contains(&t) || t.is_nan() {
                return Err(tr(
                    "tijden gaan van 0 tot 3600 seconden",
                    "times go from 0 to 3600 seconds",
                )
                .into());
            }
        }
        if let Some(n) = new_number {
            if n != number && self.index_of(n).is_some() {
                return Err(tr!("cue {n} bestaat al" => "cue {n} already exists"));
            }
        }
        let c = &mut self.cues[index];
        if let Some(l) = label {
            c.label = l;
        }
        if let Some(t) = times.0 {
            c.fade_in = t;
        }
        if let Some(t) = times.1 {
            c.fade_out = t;
        }
        if let Some(t) = times.2 {
            c.delay = t;
        }
        if let Some(n) = new_number {
            c.number = n;
            self.cues.sort_by_key(|a| a.number);
        }
        Ok(())
    }

    /// Wordt preset `id` nog in een cue gebruikt?
    pub fn uses_preset(&self, id: u32) -> Option<CueNumber> {
        self.cues
            .iter()
            .find(|c| {
                c.values.values().any(|m| m.values().any(|v| *v == Value::Preset { preset: id }))
            })
            .map(|c| c.number)
    }
}

impl PartialOrd for Cue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.number.partial_cmp(&other.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> CueNumber {
        s.parse().unwrap()
    }

    fn vals(list: &[(u32, Attribute, u16)]) -> Values {
        let mut v = Values::new();
        for (f, a, x) in list {
            v.entry(*f).or_default().insert(a.clone(), Value::Raw(*x));
        }
        v
    }

    fn get(v: &Values, f: u32, a: Attribute) -> Option<u16> {
        match v.get(&f)?.get(&a)? {
            Value::Raw(x) => Some(*x),
            _ => None,
        }
    }

    #[test]
    fn effecten_tracken_tot_effecten_uit() {
        use crate::effect::{Effect, Preset};
        let d = |_: u32, _: &Attribute| 0;
        let mut l = CueList::default();
        for i in 1..=4 {
            l.record(CueNumber::whole(i), Values::new(), RecordMode::Track, &d).unwrap();
        }
        let mut chase = Effect::new(7, vec![1, 2], Preset::Chase);
        l.add_effects(0, std::slice::from_ref(&chase));
        chase.bpm = 200.0;
        l.add_effects(1, &[chase, Effect::new(8, vec![3], Preset::Rainbow)]);
        l.cues[3].effects_off = true;
        let ids = |l: &CueList, i| {
            l.tracked_effects(i).iter().map(|e| (e.id, e.bpm as u32)).collect::<Vec<_>>()
        };
        assert_eq!(ids(&l, 0), [(7, 60)]);
        assert_eq!(ids(&l, 1), [(7, 200), (8, 6)], "zelfde id vervangt, nieuw komt erbij");
        assert_eq!(ids(&l, 2), ids(&l, 1), "trackt door");
        assert!(ids(&l, 3).is_empty(), "effecten uit");
        assert_eq!(l.max_effect_id(), 8);
        // Kopie heeft precies dezelfde effecten, ook als er eerder andere liepen.
        l.copy(CueNumber::whole(2), CueNumber::whole(9), &d).unwrap();
        assert_eq!(ids(&l, 4), ids(&l, 1));
    }

    #[test]
    fn cuenummers() {
        assert_eq!(n("2.5").to_string(), "2.5");
        assert_eq!(n("2,50").to_string(), "2.5");
        assert_eq!(n("10").to_string(), "10");
        assert_eq!(n("1.125").to_string(), "1.125");
        assert!(n("1.5") < n("2"));
        assert!("1.2345".parse::<CueNumber>().is_err());
        assert!("abc".parse::<CueNumber>().is_err());
        assert!("0".parse::<CueNumber>().is_err());
        assert_eq!(serde_json::to_string(&n("3.5")).unwrap(), r#""3.5""#);
    }

    #[test]
    fn tracking_loopt_door() {
        use Attribute::Dimmer;
        let mut l = CueList::default();
        l.record(n("1"), vals(&[(1, Dimmer, 100), (2, Dimmer, 50)]), RecordMode::Track, &|_, _| 0)
            .unwrap();
        l.record(n("2"), vals(&[(1, Dimmer, 0)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.record(n("3"), vals(&[(3, Dimmer, 70)]), RecordMode::Track, &|_, _| 0).unwrap();
        let s = l.tracked(2);
        assert_eq!(get(&s, 1, Dimmer), Some(0));
        assert_eq!(get(&s, 2, Dimmer), Some(50), "2 loopt door vanaf cue 1");
        assert_eq!(get(&s, 3, Dimmer), Some(70));
        // Bijwerken van cue 1 trackt door naar 3, behalve waar cue 2 iets zet.
        l.update(n("1"), vals(&[(2, Dimmer, 99), (1, Dimmer, 10)]), RecordMode::Track, &|_, _| 0)
            .unwrap();
        let s = l.tracked(2);
        assert_eq!(get(&s, 2, Dimmer), Some(99));
        assert_eq!(get(&s, 1, Dimmer), Some(0));
    }

    #[test]
    fn cue_kopieren_geeft_hetzelfde_beeld() {
        use Attribute::Dimmer;
        let mut l = CueList::default();
        l.record(n("1"), vals(&[(1, Dimmer, 100)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.record(n("2"), vals(&[(1, Dimmer, 0), (2, Dimmer, 50)]), RecordMode::Track, &|_, _| 0)
            .unwrap();
        l.record(n("3"), vals(&[(3, Dimmer, 70)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.cues[0].label = "Opening".into();
        l.cues[0].fade_in = 5.0;
        let i = l.copy(n("1"), n("2.5"), &|_, _| 0).unwrap();
        assert_eq!(l.cues[i].label, "Opening");
        assert_eq!(l.cues[i].fade_in, 5.0);
        let s = l.tracked(i);
        assert_eq!(get(&s, 1, Dimmer), Some(100));
        assert_eq!(get(&s, 2, Dimmer), Some(0), "wat in cue 1 uit was, is uit");
        // Cue 3 ziet er hetzelfde uit als vóór het kopiëren.
        let s3 = l.tracked(i + 1);
        assert_eq!(get(&s3, 1, Dimmer), Some(0));
        assert_eq!(get(&s3, 2, Dimmer), Some(50));
        assert_eq!(get(&s3, 3, Dimmer), Some(70));
        assert!(l.copy(n("9"), n("10"), &|_, _| 0).is_err());
        assert!(l.copy(n("1"), n("2"), &|_, _| 0).is_err(), "bestaat al");
    }

    #[test]
    fn alleen_deze_cue() {
        use Attribute::Dimmer;
        let mut l = CueList::default();
        l.record(n("1"), vals(&[(1, Dimmer, 100)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.record(n("2"), vals(&[(2, Dimmer, 100)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.record(n("3"), vals(&[(3, Dimmer, 100)]), RecordMode::Track, &|_, _| 0).unwrap();
        l.update(n("2"), vals(&[(1, Dimmer, 20), (4, Dimmer, 80)]), RecordMode::CueOnly, &|_, _| 0)
            .unwrap();
        assert_eq!(get(&l.tracked(1), 1, Dimmer), Some(20));
        assert_eq!(get(&l.tracked(1), 4, Dimmer), Some(80));
        let s3 = l.tracked(2);
        assert_eq!(get(&s3, 1, Dimmer), Some(100), "cue 3 zet de oude waarde terug");
        assert_eq!(get(&s3, 4, Dimmer), Some(0), "4 stond eerst uit");
    }

    #[test]
    fn invoegen_en_nummeren() {
        let mut l = CueList::default();
        assert_eq!(l.next_number(), n("1"));
        l.record(n("1"), Values::new(), RecordMode::Track, &|_, _| 0).unwrap();
        l.record(n("2"), Values::new(), RecordMode::Track, &|_, _| 0).unwrap();
        assert_eq!(l.number_after(Some(n("1"))), n("1.5"));
        assert_eq!(l.number_after(Some(n("2"))), n("3"));
        assert_eq!(l.number_after(None), n("3"));
        let i = l.record(n("1.5"), Values::new(), RecordMode::Track, &|_, _| 0).unwrap();
        assert_eq!(i, 1);
        assert!(l.record(n("2"), Values::new(), RecordMode::Track, &|_, _| 0).is_err());
        l.edit(n("1.5"), Some(n("5")), Some("Slot".into()), (Some(1.0), None, Some(2.0))).unwrap();
        assert_eq!(l.cues[2].number, n("5"));
        assert_eq!(l.cues[2].label, "Slot");
        assert_eq!(l.cues[2].fade_in, 1.0);
        assert!(l.edit(n("5"), Some(n("1")), None, (None, None, None)).is_err());
        assert!(l.edit(n("5"), None, None, (Some(-1.0), None, None)).is_err());
        l.delete(n("5")).unwrap();
        assert_eq!(l.cues.len(), 2);
    }
}
