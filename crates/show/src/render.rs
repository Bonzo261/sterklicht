//! Van attribuutwaarden naar DMX-kanalen.

use std::collections::BTreeMap;

use sterklicht_core::CHANNELS;

use crate::file::Show;
use crate::fixture::{Attribute, Mode, FULL};
use crate::values::Levels;

/// De DMX-bytes van één armatuur, in de volgorde van de kanalen.
pub fn fixture_dmx(mode: &Mode, attrs: &BTreeMap<Attribute, u16>) -> Vec<u8> {
    let virtual_dim = mode.virtual_dimmer();
    let dim = attrs.get(&Attribute::Dimmer).copied().unwrap_or(0) as u32;
    mode.channels
        .iter()
        .map(|c| {
            let mut v = attrs.get(&c.attribute).copied().unwrap_or(c.default) as u32;
            if virtual_dim && c.attribute.is_color_mix() {
                v = (v * dim + FULL as u32 / 2) / FULL as u32;
            }
            if c.fine {
                (v & 0xff) as u8
            } else if c.start > 0 && v > 0 {
                // Rook: alles boven 0 in het werkende bereik (start..=255).
                let s = c.start as u32;
                (s + ((v >> 8) * (255 - s)).div_ceil(255)).min(255) as u8
            } else {
                (v >> 8) as u8
            }
        })
        .collect()
}

/// Combineert de cuelijst met de programmer (programmer gaat voor).
pub fn combine(playback: &Levels, programmer: &Levels) -> Levels {
    let mut out = playback.clone();
    for (f, attrs) in programmer {
        let entry = out.entry(*f).or_default();
        for (a, v) in attrs {
            entry.insert(a.clone(), *v);
        }
    }
    out
}

/// Schrijft alle armaturen in de frames. Bestaande waarden (van de losse
/// kanaalfaders) blijven staan als ze hoger zijn ("HTP").
pub fn render(show: &Show, levels: &Levels, frames: &mut [(u16, [u8; CHANNELS])]) {
    for r in show.patch.resolved() {
        let Some((_, data)) = frames.iter_mut().find(|(u, _)| *u == r.fixture.universe) else {
            continue;
        };
        let empty = BTreeMap::new();
        let attrs = levels.get(&r.fixture.number).unwrap_or(&empty);
        let opts = r.fixture.options;
        let changed;
        let attrs = if opts.is_default() {
            attrs
        } else {
            changed = opts.apply(attrs);
            &changed
        };
        for (i, byte) in fixture_dmx(r.mode, attrs).into_iter().enumerate() {
            let ch = r.fixture.address as usize - 1 + i;
            if ch < CHANNELS {
                data[ch] = data[ch].max(byte);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ofl;

    #[test]
    fn virtuele_dimmer_schaalt_de_kleur() {
        let show = crate::programmer::tests::test_show();
        let rgb = show.patch.get(5).unwrap().mode.clone();
        let mut a = BTreeMap::new();
        a.insert(Attribute::Dimmer, FULL / 2 + 1);
        a.insert(Attribute::Green, 0);
        assert_eq!(fixture_dmx(&rgb, &a), [128, 0, 128]);
    }

    #[test]
    fn zestien_bits_pan() {
        let json = r#"{"name":"MH","availableChannels":{
          "Pan":{"fineChannelAliases":["Pan fine"],"capability":{"type":"Pan"}},
          "Dimmer":{"capability":{"type":"Intensity"}}},
          "modes":[{"name":"3ch","channels":["Pan","Pan fine","Dimmer"]}]}"#;
        let t = ofl::parse(json, "x/mh").unwrap();
        let mut a = BTreeMap::new();
        a.insert(Attribute::Pan, 0x1234);
        assert_eq!(fixture_dmx(&t.modes[0], &a), [0x12, 0x34, 0]);
        // Zonder waarde: beginwaarde (pan in het midden).
        assert_eq!(fixture_dmx(&t.modes[0], &BTreeMap::new()), [0x80, 0x00, 0]);
    }

    #[test]
    fn htp_met_losse_kanalen() {
        let show = crate::programmer::tests::test_show();
        let mut levels = Levels::new();
        levels.entry(1).or_default().insert(Attribute::Dimmer, FULL);
        levels.entry(2).or_default().insert(Attribute::Dimmer, 0);
        let mut frames = vec![(1u16, [0u8; CHANNELS])];
        frames[0].1[1] = 77;
        render(&show, &levels, &mut frames);
        assert_eq!(frames[0].1[0], 255);
        assert_eq!(frames[0].1[1], 77, "hogere losse waarde blijft");
        // RGB 5 op adres 10 zonder dimmer: uit.
        assert_eq!(&frames[0].1[9..12], &[0, 0, 0]);
    }

    #[test]
    fn omkeren_wisselen_en_grens() {
        use crate::patch::FixtureOptions;
        let mut a = BTreeMap::new();
        a.insert(Attribute::Pan, 1000);
        a.insert(Attribute::Tilt, 3000);
        a.insert(Attribute::Dimmer, FULL);
        let o = FixtureOptions { invert_pan: true, ..Default::default() };
        assert_eq!(o.apply(&a)[&Attribute::Pan], FULL - 1000);
        assert_eq!(o.apply(&a)[&Attribute::Tilt], 3000);
        let o = FixtureOptions { swap_pan_tilt: true, invert_tilt: true, ..Default::default() };
        let b = o.apply(&a);
        assert_eq!(b[&Attribute::Pan], 3000);
        assert_eq!(b[&Attribute::Tilt], FULL - 1000, "eerst wisselen, dan omkeren");
        let o = FixtureOptions { max_level: 50, ..Default::default() };
        assert_eq!(o.apply(&a)[&Attribute::Dimmer], FULL / 2);
        assert!(FixtureOptions { max_level: 0, ..Default::default() }.check().is_err());
        // In het showbestand alleen als er iets is ingesteld.
        let show = crate::programmer::tests::test_show();
        assert!(!show.to_json().contains("options"));
        let mut show = show;
        show.patch.fixtures[0].options.max_level = 80;
        let back = Show::from_json(&show.to_json()).unwrap();
        assert_eq!(back.patch.fixtures[0].options.max_level, 80);
        // En de DMX-uitvoer houdt zich eraan.
        let mut levels = Levels::new();
        levels.entry(show.patch.fixtures[0].number).or_default().insert(Attribute::Dimmer, FULL);
        let mut frames = vec![(show.patch.fixtures[0].universe, [0u8; CHANNELS])];
        render(&show, &levels, &mut frames);
        let ch = show.patch.fixtures[0].address as usize - 1;
        assert_eq!(frames[0].1[ch], 204);
    }

    #[test]
    fn programmer_gaat_voor() {
        let mut p = Levels::new();
        p.entry(1).or_default().insert(Attribute::Dimmer, 10);
        p.entry(1).or_default().insert(Attribute::Pan, 5);
        let mut q = Levels::new();
        q.entry(1).or_default().insert(Attribute::Dimmer, 99);
        let c = combine(&p, &q);
        assert_eq!(c[&1][&Attribute::Dimmer], 99);
        assert_eq!(c[&1][&Attribute::Pan], 5);
    }
}
