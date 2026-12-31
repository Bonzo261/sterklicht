//! Van attribuutwaarden naar DMX-kanalen.

use std::collections::BTreeMap;

use sterklicht_core::CHANNELS;

use crate::file::Show;
use crate::fixture::{Attribute, Mode, FULL};
use crate::park::holds;
use crate::values::{has_pixels, overlay, Levels};

/// De waarden van losse pixels, per pixel bij elkaar: bij een lange strip veel
/// sneller dan elke keer zoeken in de hele map.
struct PixelValues<'a> {
    /// Per pixel (vanaf 0; pixel 0 bestaat niet) waar zijn waarden beginnen.
    start: Vec<usize>,
    values: Vec<(&'a Attribute, u16)>,
}

impl<'a> PixelValues<'a> {
    fn new(attrs: &'a BTreeMap<Attribute, u16>) -> Self {
        let mut out = PixelValues { start: Vec::new(), values: Vec::new() };
        if let Some(n) = attrs.last_key_value().and_then(|(a, _)| a.pixel()) {
            out.start.reserve(n as usize + 2);
            // Pixels staan achteraan, op nummer.
            let first = Attribute::Pixel(0, Box::new(Attribute::Dimmer));
            for (a, v) in attrs.range(first..) {
                let n = a.pixel().unwrap_or(0) as usize;
                while out.start.len() <= n {
                    out.start.push(out.values.len());
                }
                out.values.push((a.base(), *v));
            }
        }
        out.start.push(out.values.len());
        out
    }

    fn get(&self, pixel: u16, base: &Attribute) -> Option<u16> {
        let n = pixel as usize;
        let (from, to) = (*self.start.get(n)?, *self.start.get(n + 1)?);
        self.values[from..to].iter().find(|(a, _)| *a == base).map(|(_, v)| *v)
    }
}

/// De DMX-bytes van één armatuur, in de volgorde van de kanalen.
pub fn fixture_dmx(mode: &Mode, attrs: &BTreeMap<Attribute, u16>) -> Vec<u8> {
    let virtual_dim = mode.virtual_dimmer();
    let dim = attrs.get(&Attribute::Dimmer).copied().unwrap_or(0) as u32;
    let pixels = has_pixels(attrs);
    let own = PixelValues::new(attrs);
    // Intensiteit van losse pixels, binnen die van de lamp.
    let pixel_dim = |c: &Attribute| -> u32 {
        c.pixel().and_then(|n| own.get(n, &Attribute::Dimmer)).unwrap_or(FULL) as u32
    };
    let scale = |v: u32, by: u32| (v * by + FULL as u32 / 2) / FULL as u32;
    let own_dimmers: Vec<u16> = mode
        .channels
        .iter()
        .filter(|c| pixels && *c.attribute.base() == Attribute::Dimmer)
        .filter_map(|c| c.attribute.pixel())
        .collect();
    // Naast dimmers per pixel ook een hoofddimmer: die regelt de hele lamp al.
    let master = mode.channels.iter().any(|c| c.attribute == Attribute::Dimmer);
    mode.channels
        .iter()
        .map(|c| {
            let a = &c.attribute;
            let mut v = match a {
                Attribute::Pixel(_, b) if **b == Attribute::Dimmer => {
                    let p = pixel_dim(a);
                    if master {
                        p
                    } else {
                        scale(p, dim)
                    }
                }
                Attribute::Pixel(n, b) => {
                    let v = own.get(*n, b).or_else(|| attrs.get(b).copied());
                    let v = v.unwrap_or(c.default) as u32;
                    // Een pixel met een eigen dimmerkanaal regelt het daar.
                    if pixels && !own_dimmers.contains(n) {
                        scale(v, pixel_dim(a))
                    } else {
                        v
                    }
                }
                a => attrs.get(a).copied().unwrap_or(c.default) as u32,
            };
            if virtual_dim && c.attribute.is_color_mix() {
                v = scale(v, dim);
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

/// De kleur van elke pixel (#rrggbb) voor op het scherm, met zijn eigen
/// intensiteit maar zonder die van de lamp. `None` als er geen losse pixels
/// zijn gezet: dan heeft de hele lamp één kleur.
pub fn pixel_colors(mode: &Mode, attrs: &BTreeMap<Attribute, u16>) -> Option<Vec<String>> {
    if !has_pixels(attrs) {
        return None;
    }
    let own = PixelValues::new(attrs);
    let controls = mode.controls();
    let cmy = controls.contains(&Attribute::Cyan) && !controls.contains(&Attribute::Red);
    let color = |n: u16| {
        let get = |a: Attribute| {
            if !controls.contains(&a) {
                return 0.0;
            }
            own.get(n, &a).or_else(|| attrs.get(&a).copied()).unwrap_or(0) as f64 / FULL as f64
        };
        let white = get(Attribute::White) * 0.6 + get(Attribute::Amber) * 0.3;
        let rgb = if cmy {
            [
                1.0 - get(Attribute::Cyan),
                1.0 - get(Attribute::Magenta),
                1.0 - get(Attribute::Yellow),
            ]
        } else if controls.iter().any(|a| a.is_color_mix()) {
            [get(Attribute::Red), get(Attribute::Green), get(Attribute::Blue)]
        } else {
            [1.0, 0.95, 0.79]
        };
        let dim = own.get(n, &Attribute::Dimmer).unwrap_or(FULL) as f64 / FULL as f64;
        let byte = |c: f64, w: f64| ((c + white * w).min(1.0) * dim * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", byte(rgb[0], 1.0), byte(rgb[1], 0.9), byte(rgb[2], 0.7))
    };
    Some((1..=mode.pixel_count()).map(color).collect())
}

/// Combineert de cuelijst met de programmer (programmer gaat voor).
pub fn combine(playback: &Levels, programmer: &Levels) -> Levels {
    let mut out = playback.clone();
    for (f, attrs) in programmer {
        overlay(out.entry(*f).or_default(), attrs);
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
        let held = show.parked.get(&r.fixture.number);
        for (i, byte) in fixture_dmx(r.mode, attrs).into_iter().enumerate() {
            let ch = r.fixture.address as usize - 1 + i;
            if ch < CHANNELS {
                // Een geparkeerde lamp staat vast, ook voor de losse kanaalfaders.
                let fixed = held.is_some_and(|h| holds(h, &r.mode.channels[i].attribute));
                data[ch] = if fixed { byte } else { data[ch].max(byte) };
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
    fn pixels_volgen_de_lamp_of_hun_eigen_kleur() {
        let t = crate::fixture::strip_type(3, "RGB", 100).unwrap();
        let mut a = BTreeMap::new();
        a.insert(Attribute::Dimmer, FULL);
        a.insert(Attribute::Red, FULL);
        a.insert(Attribute::Green, 0);
        a.insert(Attribute::Blue, 0);
        assert_eq!(fixture_dmx(&t.modes[0], &a), [255, 0, 0, 255, 0, 0, 255, 0, 0]);
        a.insert(Attribute::Red.at_pixel(2), 0);
        a.insert(Attribute::Blue.at_pixel(2), FULL);
        a.insert(Attribute::Dimmer.at_pixel(3), 0);
        assert_eq!(fixture_dmx(&t.modes[0], &a), [255, 0, 0, 0, 0, 255, 0, 0, 0]);
        let colors = pixel_colors(&t.modes[0], &a).unwrap();
        assert_eq!(colors, ["#ff0000", "#0000ff", "#000000"]);
        a.insert(Attribute::Dimmer, FULL / 2 + 1);
        assert_eq!(fixture_dmx(&t.modes[0], &a), [128, 0, 0, 0, 0, 128, 0, 0, 0]);
        // Een kleur voor de hele lamp wist de eigen kleur, niet de intensiteit.
        let mut prog = Levels::new();
        prog.entry(1).or_default().insert(Attribute::Blue, 0);
        let out = combine(&Levels::from([(1, a)]), &prog);
        assert!(!out[&1].contains_key(&Attribute::Blue.at_pixel(2)));
        assert!(out[&1].contains_key(&Attribute::Red.at_pixel(2)));
        assert_eq!(out[&1][&Attribute::Dimmer.at_pixel(3)], 0);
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
