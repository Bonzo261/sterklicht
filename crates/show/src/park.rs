//! Parkeren en solo.
//!
//! - Een **geparkeerde** lamp staat vast zoals hij stond toen je hem parkeerde.
//!   Niets verandert hem: geen cue, fader, programmer, grandmaster of blackout.
//!   Hij staat in het show-bestand, dus ook na een herstart staat hij nog vast.
//! - Bij **solo** branden alleen de gekozen lampen; de rest gaat tijdelijk uit.
//!
//! Rook valt buiten het parkeren: de noodstop en de maximale duur moeten altijd
//! blijven werken.

use std::collections::BTreeMap;

use crate::fixture::Attribute;
use crate::values::Levels;

/// Kan deze waarde vastgezet worden?
fn can_park(a: &Attribute) -> bool {
    !matches!(a.base(), Attribute::Fog | Attribute::Fan)
}

/// De waarden om lamp `n` op vast te zetten, uit wat er nu naar buiten gaat.
/// `None` als er niets vast te zetten is (een rookmachine).
pub fn hold(out: &Levels, n: u32) -> Option<BTreeMap<Attribute, u16>> {
    let v: BTreeMap<_, _> =
        out.get(&n)?.iter().filter(|(a, _)| can_park(a)).map(|(a, v)| (a.clone(), *v)).collect();
    (!v.is_empty()).then_some(v)
}

/// Zet de geparkeerde lampen over de uitvoer.
pub fn apply(out: &mut Levels, parked: &Levels) {
    for (n, held) in parked {
        let entry = out.entry(*n).or_default();
        // Ook losse pixels die er later bij zijn gekomen, gaan weg.
        entry.retain(|a, _| !can_park(a));
        entry.extend(held.iter().map(|(a, v)| (a.clone(), *v)));
    }
}

/// Houdt geparkeerde waarde `a` dit kanaal vast?
pub fn holds(held: &BTreeMap<Attribute, u16>, a: &Attribute) -> bool {
    can_park(a) && (held.contains_key(a) || held.contains_key(a.base()))
}

/// Alle lampen behalve `keep` uit. Kleur en positie blijven staan. Is er niets
/// gekozen, dan verandert er niets.
pub fn solo(out: &mut Levels, keep: &[u32]) {
    if keep.is_empty() {
        return;
    }
    for (n, attrs) in out.iter_mut() {
        if !keep.contains(n) {
            if let Some(d) = attrs.get_mut(&Attribute::Dimmer) {
                *d = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::FULL;

    #[test]
    fn rook_wordt_nooit_vastgezet() {
        let mut out = Levels::from([(1, BTreeMap::from([(Attribute::Fog, FULL)]))]);
        assert_eq!(hold(&out, 1), None);
        assert_eq!(hold(&out, 2), None, "onbekende lamp");
        out.get_mut(&1).unwrap().insert(Attribute::Dimmer, FULL);
        let parked = Levels::from([(1, hold(&out, 1).unwrap())]);
        let mut later =
            Levels::from([(1, BTreeMap::from([(Attribute::Fog, 0), (Attribute::Dimmer, 0)]))]);
        apply(&mut later, &parked);
        assert_eq!(later[&1][&Attribute::Fog], 0);
        assert_eq!(later[&1][&Attribute::Dimmer], FULL);
    }

    #[test]
    fn losse_pixels_van_later_doen_niet_mee() {
        let red = Attribute::Red;
        let parked = Levels::from([(1, BTreeMap::from([(red.clone(), FULL)]))]);
        let mut out = Levels::from([(1, BTreeMap::from([(red.at_pixel(2), 0)]))]);
        apply(&mut out, &parked);
        assert_eq!(out, parked);
        assert!(holds(&parked[&1], &red.at_pixel(2)));
    }

    #[test]
    fn solo_zonder_keuze_doet_niets() {
        let full = || BTreeMap::from([(Attribute::Dimmer, FULL)]);
        let mut out = Levels::from([(1, full()), (2, full())]);
        solo(&mut out, &[]);
        assert_eq!(out[&1][&Attribute::Dimmer], FULL);
        solo(&mut out, &[2]);
        assert_eq!(out[&1][&Attribute::Dimmer], 0);
        assert_eq!(out[&2][&Attribute::Dimmer], FULL);
    }
}
