//! De show opslaan als lichtplan (MVR 1.6): lampen met profiel, nummer, adres,
//! plek en ophangpunt, om te openen in een tekenprogramma of op een andere
//! tafel. Zie [`crate::mvr`] voor het lezen.

use std::fmt::Write;

use sterklicht_lang::tr;

use crate::file::Show;
use crate::fixture::FixtureType;
use crate::gdtf_write::{self, escape, guid, mode_name, pack};
use crate::stage::Place;

/// Een gewone lamp zonder eigen kanteling hangt zo (zie [`Place::tilt`]).
const TILT: f32 = 40.0;
/// Een losse moving head hieronder staat op de vloer, met de kop omhoog.
const FLOOR: f32 = 1.5;

/// De matrix van een lamp: drie assen en de plek in millimeters. Het nulpunt is
/// het midden van de voorrand.
fn matrix(p: &Place, width: f32, moving: bool) -> String {
    let (sin, cos) = (p.rotation as f64).to_radians().sin_cos();
    // Eerst kantelen om de eigen X-as, dan draaien om de verticale as.
    let turn = |v: [f64; 3]| [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos, v[2]];
    let axes = if moving {
        let up = if p.on.is_none() && p.height < FLOOR { -1.0 } else { 1.0 };
        [[up, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, up]]
    } else {
        let (s, c) = (p.tilt.unwrap_or(TILT) as f64).to_radians().sin_cos();
        [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
    }
    .map(turn);
    let mut out = String::new();
    for a in axes {
        // `+ 0.0` maakt van -0 gewoon 0.
        let [x, y, z] = a.map(|v| (v * 1e6).round() / 1e6 + 0.0);
        let _ = write!(out, "{{{x:.6},{y:.6},{z:.6}}}");
    }
    let mm = |v: f32| (v as f64 * 1000.0).round() + 0.0;
    let _ = write!(out, "{{{:.6},{:.6},{:.6}}}", mm(p.x - width / 2.0), mm(p.y), mm(p.height));
    out
}

/// Het hele `.mvr`-bestand.
pub fn write(show: &Show) -> Result<Vec<u8>, String> {
    if show.patch.fixtures.is_empty() {
        return Err(tr(
            "er zijn nog geen lampen om op te slaan",
            "there are no fixtures to save yet",
        )
        .into());
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut specs: Vec<(&str, String)> = Vec::new();
    let mut fixtures: Vec<_> = show.patch.fixtures.iter().collect();
    fixtures.sort_by_key(|f| f.number);
    let id = |what: &str| guid(&format!("sterklicht {} {what}", show.name));
    let mut out = String::new();
    for f in fixtures {
        let Some(t) = show.patch.kind(&f.type_key) else { continue };
        let Some(mode) = mode_name(t, &f.mode) else { continue };
        let known = specs.iter().find(|s| s.0 == f.type_key).map(|s| s.1.clone());
        let spec = match known {
            Some(s) => s,
            None => {
                let s = free_name(&files, t);
                files.push((s.clone(), gdtf_write::write(t)?));
                specs.push((&f.type_key, s.clone()));
                s
            }
        };
        let place = show.stage.places.get(&f.number);
        let label = if f.label.trim().is_empty() { &t.name } else { &f.label };
        let _ = write!(
            out,
            r#"<Fixture name="{}" uuid="{}">"#,
            escape(label),
            id(&format!("lamp {}", f.number))
        );
        if let Some(p) = place {
            let _ =
                write!(out, "<Matrix>{}</Matrix>", matrix(p, show.stage.width, t.is_moving_head()));
        }
        let _ = write!(
            out,
            "<GDTFSpec>{}</GDTFSpec><GDTFMode>{}</GDTFMode>",
            escape(&spec),
            escape(&mode)
        );
        if let Some(on) = place.and_then(|p| p.on) {
            let _ = write!(out, "<Position>{}</Position>", id(&format!("ophangpunt {on}")));
        }
        let address = (f.universe as u32 - 1) * 512 + f.address as u32;
        let _ = write!(
            out,
            r#"<Addresses><Address break="0">{address}</Address></Addresses><FixtureID>{0}</FixtureID><FixtureIDNumeric>{0}</FixtureIDNumeric><UnitNumber>0</UnitNumber><CustomId>0</CustomId><CustomIdType>0</CustomIdType></Fixture>"#,
            f.number
        );
    }
    let positions: String = show
        .stage
        .positions
        .iter()
        .map(|p| {
            format!(
                r#"<Position uuid="{}" name="{}"/>"#,
                id(&format!("ophangpunt {}", p.id)),
                escape(&p.name)
            )
        })
        .collect();
    let scene = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Sterklicht" providerVersion="1"><UserData/><Scene><AUXData>{positions}</AUXData><Layers><Layer name="{}" uuid="{}"><ChildList>{out}</ChildList></Layer></Layers></Scene></GeneralSceneDescription>
"#,
        escape(if show.name.trim().is_empty() { "Sterklicht" } else { &show.name }),
        id("laag")
    );
    files.insert(0, ("GeneralSceneDescription.xml".into(), scene.into_bytes()));
    pack(&files)
}

/// Twee profielen met dezelfde naam krijgen elk hun eigen bestand.
fn free_name(files: &[(String, Vec<u8>)], t: &FixtureType) -> String {
    let wanted = gdtf_write::file_name(t);
    let plain = wanted.trim_end_matches(".gdtf");
    let mut out = wanted.clone();
    let mut i = 2;
    while files.iter().any(|f| f.0.eq_ignore_ascii_case(&out)) {
        out = format!("{plain}@{i}.gdtf");
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gdtf;
    use crate::library::Library;
    use crate::mvr::{self, Options};
    use crate::patch::PatchedFixture;
    use crate::stage::{RigKind, RigPosition};
    use crate::{Attribute, Channel};

    /// Attribuut, fijn, waarden van de standen, begin.
    type Shape = (String, bool, Vec<u8>, u8);

    /// Wat er na opslaan en inlezen gelijk moet zijn: per modus het attribuut, de
    /// waarden van de standen en het begin van elk kanaal.
    fn shape(t: &FixtureType) -> Vec<(String, Vec<Shape>)> {
        let channel = |c: &Channel| {
            let mut values: Vec<u8> = c.ranges.iter().map(|r| r.value).collect();
            values.sort_unstable();
            values.dedup();
            // Onder het begin van het kanaal staat de functie uit.
            values.retain(|v| *v >= c.start);
            // Met één stand valt er niets te kiezen; die laat het inlezen weg.
            if values.len() < 2
                || matches!(c.attribute.base(), Attribute::Shutter | Attribute::GoboRotation)
                || c.attribute.is_color_mix()
                || matches!(
                    c.attribute.base(),
                    Attribute::Dimmer
                        | Attribute::Pan
                        | Attribute::Tilt
                        | Attribute::Zoom
                        | Attribute::Focus
                        | Attribute::Iris
                )
            {
                values.clear();
            }
            let what = match c.attribute.base() {
                Attribute::Other(_) => "other".to_string(),
                a => a.key(),
            };
            (what, c.fine, values, c.start)
        };
        t.modes.iter().map(|m| (m.name.clone(), m.channels.iter().map(channel).collect())).collect()
    }

    const SPOT: &str = "cameo/nanospot-120";

    fn library(key: &str) -> FixtureType {
        Library::bundled().fixture(key).unwrap()
    }

    #[test]
    fn profiel_heen_en_terug() {
        let lib = Library::bundled();
        let mut list = crate::fixture::builtin_types();
        // ALLES=1 doet de hele bibliotheek.
        let step = std::env::var("ALLES").map_or(12, |_| 1);
        list.extend(
            lib.index()
                .entries
                .iter()
                .filter(|e| e.same_as.is_none())
                .step_by(step)
                .map(|e| lib.fixture(&e.key).unwrap()),
        );
        let mut wrong: Vec<String> = Vec::new();
        for t in &list {
            let mut check = |ok: bool, what: String| {
                if !ok {
                    wrong.push(format!("{}: {what}", t.key));
                }
            };
            let back = match gdtf::parse(&gdtf_write::write(t).unwrap()) {
                Ok(b) => b,
                Err(e) => {
                    check(false, e);
                    continue;
                }
            };
            let u = &back.fixture_type;
            check(!back.placeholder && !back.tilt_back, "soort profiel".into());
            for (a, b) in shape(t).iter().zip(&shape(u)) {
                check(a.1.len() == b.1.len(), format!("{} kanalen", a.0));
                for (i, (x, y)) in a.1.iter().zip(&b.1).enumerate() {
                    // Eén kleur op een pixel én op de hele lamp kan GDTF niet zo kwijt.
                    let odd = t.key == "mega-lite/pan-t-bot" && x.0 != "shutter";
                    check(odd || x == y, format!("{} kanaal {}: {x:?} {y:?}", a.0, i + 1));
                }
            }
            check(t.modes.len() == u.modes.len(), "modi".into());
            // Onbekende hoeken staan er met onze gewone waarde in.
            let same = |a: u16, b: u16, unknown: u16| a == b || (a == 0 && b == unknown);
            check(same(t.optics.pan, u.optics.pan, 540), "pan".into());
            check(same(t.optics.tilt, u.optics.tilt, 270), "tilt".into());
            check(t.is_moving_head() == u.is_moving_head(), "moving head".into());
            for (m, n) in t.modes.iter().zip(&u.modes) {
                // Pixels die onderling verschillen, zijn in GDTF losse kanalen.
                let odd = ["mega-lite/pan-t-bot", "empire-lighting/8x-3w-led-spider-effect"];
                let odd = odd.contains(&t.key.as_str()) || t.key.starts_with("astera/fp");
                check(odd || m.pixel_count() == n.pixel_count(), format!("{} pixels", m.name));
            }
            // Nog een keer opslaan geeft dezelfde sleutel.
            let again = gdtf::parse(&gdtf_write::write(u).unwrap()).unwrap();
            check(again.fixture_type.key == u.key, "sleutel".into());
        }
        assert!(
            wrong.is_empty(),
            "{} fout, bijv.\n{}",
            wrong.len(),
            wrong[..wrong.len().min(60)].join("\n")
        );
    }

    #[test]
    fn lichtplan_heen_en_terug() {
        let mut show = Show { name: "Proef & <test>".into(), ..Show::default() };
        let spot = library(SPOT);
        let mode = spot.modes[0].name.clone();
        show.patch.add_type(spot.clone()).unwrap();
        let bar = show
            .stage
            .add_position(RigPosition {
                id: 0,
                name: "Trek 1".into(),
                kind: RigKind::Bar,
                x1: 1.0,
                y1: 3.0,
                x2: 9.0,
                y2: 3.0,
                height: 5.0,
            })
            .unwrap();
        let mut add = |number, key: &str, mode: &str, universe, address, place| {
            let f = PatchedFixture {
                number,
                label: format!("L{number}"),
                type_key: key.into(),
                mode: mode.into(),
                universe,
                address,
                options: Default::default(),
            };
            show.patch.add(f, 16).unwrap();
            if let Some(p) = place {
                show.stage.place(number, p).unwrap();
            }
        };
        let at =
            |x, y, height, rotation, tilt, on| Some(Place { x, y, height, rotation, tilt, on });
        let par = crate::fixture::builtin_types().into_iter().find(|t| t.key == "sterklicht/rgbw");
        let par = par.unwrap();
        add(1, &spot.key, &mode, 1, 1, at(2.0, 3.0, 5.0, 90.0, None, Some(bar)));
        add(2, &spot.key, &mode, 3, 40, at(8.0, 3.0, 5.0, 0.0, None, Some(bar)));
        add(3, &spot.key, &mode, 1, 100, at(5.0, 6.0, 0.0, 180.0, None, None));
        add(4, &par.key, &par.modes[0].name, 2, 1, at(4.0, -3.0, 6.0, 210.0, Some(55.0), None));
        add(5, &par.key, &par.modes[0].name, 2, 5, at(6.0, 1.0, 4.0, 0.0, None, None));
        add(6, &par.key, &par.modes[0].name, 2, 9, None);

        let plan = mvr::parse(&write(&show).unwrap()).unwrap();
        let mut back = Show::default();
        back.stage.width = show.stage.width;
        let r = plan
            .import(&mut back, Options { update: false, places: true, origin: None }, 2)
            .unwrap();
        assert_eq!((r.done, r.problems.len()), (6, 0), "{:?}", r.problems);
        for f in &show.patch.fixtures {
            let g = &back.patch.get(f.number).unwrap().fixture;
            assert_eq!((g.universe, g.address, &g.label), (f.universe, f.address, &f.label));
            assert_eq!(g.mode, f.mode);
            let (Some(p), q) = (show.stage.places.get(&f.number), back.stage.places.get(&f.number))
            else {
                assert!(!back.stage.places.contains_key(&f.number));
                continue;
            };
            let q = q.unwrap();
            assert_eq!((p.x, p.y, p.height, p.rotation), (q.x, q.y, q.height, q.rotation));
            let tilt = (f.number > 3).then(|| p.tilt.unwrap_or(TILT));
            assert_eq!(q.tilt, tilt, "lamp {}", f.number);
            assert_eq!(p.on.is_some(), q.on.is_some());
        }
        assert_eq!(back.stage.positions[0].name, "Trek 1");
        assert!(write(&Show::default()).is_err());
    }
}
