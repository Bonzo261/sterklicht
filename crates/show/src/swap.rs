//! Armatuur wisselen: een lamp krijgt een ander type of een andere modus,
//! en de waarden in cues, presets en submasters gaan mee.
//!
//! Waarden staan per attribuut (dimmer, rood, pan, gobo …), dus de meeste
//! blijven vanzelf kloppen. Wat hier wordt omgezet:
//! - RGB naar CMY en terug (cyaan = vol min rood, enzovoort);
//! - wit dat de nieuwe lamp niet heeft, gaat op in rood, groen en blauw;
//! - vakken op een kanaal met namen (kleurenwiel, gobo's, prisma …) gaan
//!   naar het vak met dezelfde naam (of dezelfde kleur) op de nieuwe lamp.

use std::collections::BTreeMap;

use crate::fixture::{Attribute, Mode, Range, FULL};
use crate::values::Value;

/// Wat het omzetten opleverde.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SwapStats {
    /// Waarden die zijn omgerekend (kleurmodel, wit, vakken).
    pub converted: usize,
    /// Vakwaarden zonder vak met dezelfde naam of kleur: ongewijzigd gelaten.
    pub unmatched: usize,
    /// Waarden voor iets wat de nieuwe lamp niet heeft. Ze blijven staan
    /// (terugwisselen kan), maar doen niets.
    pub unused: usize,
}

impl SwapStats {
    pub fn add(&mut self, o: SwapStats) {
        self.converted += o.converted;
        self.unmatched += o.unmatched;
        self.unused += o.unused;
    }
}

/// Een waarde zoals hij ergens is opgeslagen: direct of als verwijzing.
pub trait Slot: Copy {
    fn raw(&self) -> Option<u16>;
    fn with_raw(v: u16) -> Self;
}

impl Slot for u16 {
    fn raw(&self) -> Option<u16> {
        Some(*self)
    }
    fn with_raw(v: u16) -> Self {
        v
    }
}

impl Slot for Value {
    fn raw(&self) -> Option<u16> {
        match self {
            Value::Raw(v) => Some(*v),
            Value::Preset { .. } => None,
        }
    }
    fn with_raw(v: u16) -> Self {
        Value::Raw(v)
    }
}

const RGB: [Attribute; 3] = [Attribute::Red, Attribute::Green, Attribute::Blue];
const CMY: [Attribute; 3] = [Attribute::Cyan, Attribute::Magenta, Attribute::Yellow];

fn has_any(mode: &Mode, attrs: &[Attribute]) -> bool {
    let a = mode.attributes();
    attrs.iter().any(|x| a.contains(x))
}

/// Zet de waarden van één lamp om van modus `old` naar modus `new`.
pub fn convert<T: Slot>(map: &mut BTreeMap<Attribute, T>, old: &Mode, new: &Mode) -> SwapStats {
    let mut stats = SwapStats::default();
    let new_rgb = has_any(new, &RGB);
    let new_cmy = has_any(new, &CMY);
    let new_white = new.attributes().contains(&Attribute::White);

    // Wit dat de nieuwe lamp niet heeft: optellen bij rood, groen en blauw.
    if !new_white && (new_rgb || new_cmy) {
        if let Some(w) = map.remove(&Attribute::White) {
            stats.converted += 1;
            // Een verwijzing naar een preset valt weg: in de preset zelf
            // wordt het wit al bij de kleur opgeteld.
            if let Some(w) = w.raw() {
                for a in &RGB {
                    if let Some(v) = map.get(a).and_then(|v| v.raw()) {
                        map.insert(a.clone(), T::with_raw(v.saturating_add(w)));
                    }
                }
            }
        }
    }

    // RGB naar CMY of terug, als de nieuwe lamp alleen het andere model heeft.
    let swap_model =
        |map: &mut BTreeMap<Attribute, T>, from: &[Attribute; 3], to: &[Attribute; 3]| {
            let mut n = 0;
            for (f, t) in from.iter().zip(to) {
                if let Some(v) = map.remove(f) {
                    // Een verwijzing naar een preset blijft een verwijzing: de
                    // preset zelf wordt ook omgezet.
                    let v = match v.raw() {
                        Some(x) => T::with_raw(FULL - x),
                        None => v,
                    };
                    map.insert(t.clone(), v);
                    n += 1;
                }
            }
            n
        };
    if !new_rgb && new_cmy {
        stats.converted += swap_model(map, &RGB, &CMY);
    } else if !new_cmy && new_rgb {
        stats.converted += swap_model(map, &CMY, &RGB);
    }

    // Vakken: zelfde naam (of zelfde kleur) op de nieuwe lamp.
    let keys: Vec<Attribute> = map.keys().cloned().collect();
    for a in keys {
        let (from, to) = (old.ranges_of(&a), new.ranges_of(&a));
        if from.is_empty() || to.is_empty() || from == to {
            continue;
        }
        let Some(v) = map.get(&a).and_then(|v| v.raw()) else { continue };
        match map_range(v, from, to) {
            Some(x) => {
                if x != v {
                    stats.converted += 1;
                }
                map.insert(a, T::with_raw(x));
            }
            None => stats.unmatched += 1,
        }
    }

    let controls = new.controls();
    let pixels = new.pixel_count();
    stats.unused += map
        .keys()
        .filter(|a| !controls.contains(a.base()) || a.pixel().is_some_and(|n| n > pixels))
        .count();
    stats
}

/// Zet alle opgeslagen waarden van lamp `number` om: cues (ook die op
/// cuelijst-faders), submasters en presets.
pub fn convert_show(show: &mut crate::Show, number: u32, old: &Mode, new: &Mode) -> SwapStats {
    let mut stats = SwapStats::default();
    let mut lists: Vec<&mut crate::CueList> = vec![&mut show.cues];
    let mut subs = Vec::new();
    for s in &mut show.submasters.list {
        if let Some(m) = s.values.get_mut(&number) {
            subs.push(m);
        }
        if let Some(l) = s.cues.as_mut() {
            lists.push(l);
        }
    }
    for m in subs {
        stats.add(convert(m, old, new));
    }
    for l in lists {
        for c in &mut l.cues {
            if let Some(m) = c.values.get_mut(&number) {
                stats.add(convert(m, old, new));
            }
        }
    }
    for p in &mut show.palettes.presets {
        if let Some(m) = p.values.get_mut(&number) {
            stats.add(convert(m, old, new));
        }
    }
    if let Some(m) = show.parked.get_mut(&number) {
        stats.add(convert(m, old, new));
    }
    stats
}

/// Het vak waar een waarde in valt: het laatste dat op of onder de waarde begint.
fn range_at(v8: u8, ranges: &[Range]) -> Option<(usize, &Range)> {
    let mut sorted: Vec<(usize, &Range)> = ranges.iter().enumerate().collect();
    sorted.sort_by_key(|(_, r)| r.value);
    sorted.into_iter().rev().find(|(_, r)| r.value <= v8)
}

fn map_range(v: u16, from: &[Range], to: &[Range]) -> Option<u16> {
    let v8 = (v / 257) as u8;
    let (_, old) = range_at(v8, from)?;
    let name = old.name.trim().to_lowercase();
    let new = to.iter().find(|r| r.name.trim().to_lowercase() == name).or_else(|| {
        old.color.as_ref().and_then(|c| to.iter().find(|r| r.color.as_ref() == Some(c)))
    })?;
    // Zelfde plek binnen het vak (bijv. een snelheid), maar niet voorbij het volgende vak.
    let offset = v8 - old.value;
    let next = to.iter().map(|r| r.value).filter(|&x| x > new.value).min().unwrap_or(0);
    let mut x = new.value.saturating_add(offset);
    if next > 0 && x >= next {
        x = new.value;
    }
    Some(x as u16 * 257)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Channel;

    fn ch(a: Attribute) -> Channel {
        Channel {
            name: format!("{a:?}"),
            attribute: a,
            fine: false,
            default: 0,
            ranges: Vec::new(),
            start: 0,
        }
    }

    fn mode(attrs: Vec<Attribute>) -> Mode {
        Mode::new("m", attrs.into_iter().map(ch).collect())
    }

    fn wheel(names: &[(&str, u8)]) -> Mode {
        let mut c = ch(Attribute::Gobo);
        c.ranges = names
            .iter()
            .map(|(n, v)| Range { name: n.to_string(), value: *v, color: None })
            .collect();
        Mode::new("w", vec![ch(Attribute::Dimmer), c])
    }

    #[test]
    fn rgbw_naar_cmy() {
        use Attribute::*;
        let old = mode(vec![Dimmer, Red, Green, Blue, White]);
        let new = mode(vec![Dimmer, Cyan, Magenta, Yellow]);
        let mut m: BTreeMap<Attribute, u16> = BTreeMap::new();
        m.insert(Dimmer, FULL);
        m.insert(Red, FULL);
        m.insert(Green, 1000);
        m.insert(Blue, 0);
        m.insert(White, 500);
        let s = convert(&mut m, &old, &new);
        assert_eq!(m.get(&Red), None);
        assert_eq!(m.get(&White), None);
        assert_eq!(m[&Cyan], 0);
        assert_eq!(m[&Magenta], FULL - 1500);
        assert_eq!(m[&Yellow], FULL - 500);
        assert_eq!(m[&Dimmer], FULL);
        assert_eq!(s.converted, 4);
        assert_eq!(s.unused, 0);
        // En weer terug.
        let s = convert(&mut m, &new, &mode(vec![Red, Green, Blue]));
        assert_eq!((m[&Red], m[&Green], m[&Blue]), (FULL, 1500, 500));
        assert_eq!(s.converted, 3);
        // Dimmer is nu virtueel, dus nog bruikbaar.
        assert_eq!(s.unused, 0);
    }

    #[test]
    fn presetverwijzing_gaat_mee() {
        use Attribute::*;
        let mut m: BTreeMap<Attribute, Value> = BTreeMap::new();
        m.insert(Red, Value::Preset { preset: 4 });
        convert(&mut m, &mode(vec![Red, Green, Blue]), &mode(vec![Cyan, Magenta, Yellow]));
        assert_eq!(m[&Cyan], Value::Preset { preset: 4 });
    }

    #[test]
    fn vakken_op_naam() {
        let old = wheel(&[("Open", 0), ("Stars", 20), ("Dots", 40)]);
        let new = wheel(&[("Open", 0), ("Dots", 10), ("stars ", 30), ("Ring", 50)]);
        let mut m: BTreeMap<Attribute, u16> = BTreeMap::new();
        m.insert(Attribute::Gobo, 22 * 257);
        let s = convert(&mut m, &old, &new);
        assert_eq!(m[&Attribute::Gobo], 32 * 257);
        assert_eq!(s.converted, 1);
        // Een vak dat niet bestaat blijft staan.
        let none = wheel(&[("Open", 0), ("Ring", 50)]);
        let s = convert(&mut m, &new, &none);
        assert_eq!(s.unmatched, 1);
        assert_eq!(m[&Attribute::Gobo], 32 * 257);
    }

    #[test]
    fn niet_bruikbaar_blijft_staan() {
        use Attribute::*;
        let mut m: BTreeMap<Attribute, u16> = BTreeMap::new();
        m.insert(Dimmer, FULL);
        m.insert(Pan, 100);
        let s = convert(&mut m, &mode(vec![Dimmer, Pan]), &mode(vec![Dimmer]));
        assert_eq!(s.unused, 1);
        assert_eq!(m[&Pan], 100);
    }
}
