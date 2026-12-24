//! De ingebouwde testshow: een klein theater met spots, washes, LED-pars,
//! frontlicht en een hazer, met groepen, presets, cues, submasters en
//! effecten. Handig om Sterklicht te proberen zonder eigen lampen.
//!
//! De show wordt opgebouwd met dezelfde commando's als de schermen sturen,
//! zodat hij altijd past bij de huidige versie van het showbestand.

use serde_json::{json, Value as Json};
use sterklicht_lang::tr;
use sterklicht_show::{FixtureType, Show};

use crate::show::{ShowCmd, ShowControl};

/// Profielen uit de ingebouwde bibliotheek die de testshow gebruikt.
pub const SPOT: &str = "cameo/nanospot-120";
pub const WASH: &str = "eurolite/led-tmh-w36";

/// Lampnummers.
const SPOTS: [u32; 4] = [1, 2, 3, 4];
const WASHES: [u32; 4] = [11, 12, 13, 14];
const PARS: [u32; 8] = [21, 22, 23, 24, 25, 26, 27, 28];
const FRONT: [u32; 6] = [31, 32, 33, 34, 35, 36];
const HAZER: u32 = 41;

/// Shutter van de washes open: 0–3 is open, vanaf 4 knippert hij.
const OPEN: u16 = 2 * 257;

/// Procent naar een 16-bits waarde.
fn pct(p: f64) -> u16 {
    (p / 100.0 * 65535.0).round() as u16
}

/// Een vak van een wiel (OFL geeft 8-bits beginwaarden): iets voorbij het begin.
fn slot(v8: u16) -> u16 {
    (v8 + 4) * 257
}

/// Bouwt de testshow. `fixture` haalt een profiel uit de bibliotheek.
pub fn build(fixture: &dyn Fn(&str) -> Result<FixtureType, String>) -> Result<Show, String> {
    let c = ShowControl::new(Show::default(), None, 1);
    let run = |v: Json| -> Result<(), String> {
        let text = v.to_string();
        let cmd: ShowCmd =
            serde_json::from_value(v).map_err(|e| format!("testshow: {e} in {text}"))?;
        c.apply(cmd).map(|_| ()).map_err(|e| format!("testshow: {e} in {text}"))
    };
    let set = |attr: &str, value: u16| run(json!({"op": "set", "attr": attr, "value": value}));
    let sel = |list: &[u32]| run(json!({"op": "select", "fixtures": list}));
    let rgbw = |r: f64, g: f64, b: f64, w: f64| -> Result<(), String> {
        set("red", pct(r))?;
        set("green", pct(g))?;
        set("blue", pct(b))?;
        set("white", pct(w))
    };

    for key in [SPOT, WASH] {
        c.apply(ShowCmd::AddLibraryType { fixture_type: fixture(key)? })?;
    }
    run(json!({"op": "rename", "name": tr("Testshow", "Test show")}))?;

    // Patch: alles op universe 1.
    let patch = |first: u32, count: u32, label: &str, key: &str, mode: &str, address: u16| {
        run(json!({"op": "patch_add", "count": count, "fixture": {
            "number": first, "label": label, "type_key": key, "mode": mode,
            "universe": 1, "address": address}}))
    };
    patch(1, 4, "Spot", SPOT, "11-channel", 1)?;
    patch(11, 4, "Wash", WASH, "15-channel", 61)?;
    patch(21, 8, "Par", "sterklicht/rgbw", "4-kanaals", 141)?;
    patch(31, 6, "Front", "sterklicht/dimmer", "1-kanaals", 181)?;
    patch(HAZER, 1, "Hazer", "sterklicht/hazer-2", "2-kanaals", 201)?;

    // Toneel van 12 x 8 m met een zaalbrug en twee trekken.
    run(json!({"op": "stage_size", "width": 12, "depth": 8, "audience": 8, "wings": 3}))?;
    let rig = |name: &str, kind: &str, y: f64, height: f64| {
        run(json!({"op": "rig_add", "position": {"name": name, "kind": kind,
            "x1": 0.5, "y1": y, "x2": 11.5, "y2": y, "height": height}}))
    };
    rig(tr("Zaalbrug", "FOH bridge"), "bridge", -4.0, 6.0)?; // 1
    rig(tr("Trek 1", "Bar 1"), "bar", 2.0, 7.0)?; // 2
    rig(tr("Trek 2", "Bar 2"), "bar", 5.0, 7.0)?; // 3
    let place = |n: u32, x: f64, y: f64, height: f64, rotation: f64, on: Option<u32>| {
        run(json!({"op": "place", "fixture": n,
            "place": {"x": x, "y": y, "height": height, "rotation": rotation, "on": on}}))
    };
    for (i, n) in FRONT.iter().enumerate() {
        run(json!({"op": "place", "fixture": n, "place": {"x": 1.5 + i as f64 * 1.8,
            "y": -4.0, "height": 6.0, "rotation": 180.0, "tilt": 52.0, "on": 1}}))?;
    }
    for (i, n) in WASHES.iter().enumerate() {
        place(*n, 1.5 + i as f64 * 3.0, 2.0, 7.0, 0.0, Some(2))?;
    }
    for (i, n) in SPOTS.iter().enumerate() {
        place(*n, 1.5 + i as f64 * 3.0, 5.0, 7.0, 0.0, Some(3))?;
    }
    // LED-pars op de vloer achterin, schuin omhoog tegen het achterdoek.
    for (i, n) in PARS.iter().enumerate() {
        run(json!({"op": "place", "fixture": n, "place": {"x": 0.75 + i as f64 * 1.5,
            "y": 7.6, "height": 0.3, "rotation": 180.0, "tilt": 125.0, "on": null}}))?;
    }
    place(HAZER, -1.5, 7.0, 0.3, 90.0, None)?;

    // Decor: een praktikabel, een wand, een zuil en twee mensen.
    let decor = |name: &str, kind: &str, at: [f64; 4], size: [f64; 3], color: &str| {
        run(json!({"op": "decor_add", "decor": {"name": name, "kind": kind,
            "x": at[0], "y": at[1], "z": at[2], "rotation": at[3],
            "width": size[0], "depth": size[1], "height": size[2], "color": color}}))
    };
    decor(tr("Praktikabel", "Riser"), "block", [9.0, 4.2, 0.0, 0.0], [3.0, 2.0, 0.4], "#8a7f72")?;
    decor(tr("Wand", "Wall"), "block", [2.2, 5.6, 0.0, 340.0], [2.4, 0.1, 2.6], "#b9b2a4")?;
    decor(tr("Zuil", "Column"), "column", [4.4, 4.0, 0.0, 0.0], [0.5, 0.5, 2.2], "#c8c4ba")?;
    decor(
        tr("Poppetje 1", "Figure 1"),
        "person",
        [6.0, 2.0, 0.0, 0.0],
        [0.5, 0.4, 1.75],
        "#8d8f99",
    )?;
    decor(
        tr("Poppetje 2", "Figure 2"),
        "person",
        [9.0, 4.2, 0.4, 0.0],
        [0.5, 0.4, 1.7],
        "#8d8f99",
    )?;

    // Groepen.
    let group = |id: u32, name: &str, list: &[u32]| -> Result<(), String> {
        sel(list)?;
        run(json!({"op": "store_group", "id": id, "name": name}))
    };
    group(1, "Spots", &SPOTS)?;
    group(2, "Washes", &WASHES)?;
    group(3, "Pars", &PARS)?;
    group(4, "Front", &FRONT)?;
    let movers: Vec<u32> = SPOTS.iter().chain(&WASHES).copied().collect();
    group(5, "Moving heads", &movers)?;
    let even: Vec<u32> = PARS.iter().copied().filter(|n| n % 2 == 0).collect();
    group(6, tr("Pars even", "Pars even"), &even)?;
    run(json!({"op": "clear"}))?;

    // Kleurpresets: washes en pars mengen, spots pakken het vak van het wiel.
    let preset = |id: u32, name: &str, kind: &str| {
        run(json!({"op": "store_preset", "id": id, "name": name, "kind": kind, "merge": false}))
    };
    let colors: [(&str, [f64; 4], u16); 6] = [
        (tr("Wit", "White"), [0.0, 0.0, 0.0, 100.0], 5),
        (tr("Rood", "Red"), [100.0, 0.0, 0.0, 0.0], 16),
        ("Amber", [100.0, 45.0, 0.0, 20.0], 27),
        (tr("Blauw", "Blue"), [0.0, 10.0, 100.0, 0.0], 60),
        (tr("Groen", "Green"), [0.0, 100.0, 10.0, 0.0], 49),
        (tr("Paars", "Purple"), [60.0, 0.0, 100.0, 0.0], 82),
    ];
    for (i, (name, [r, g, b, w], wheel)) in colors.iter().enumerate() {
        let washes_pars: Vec<u32> = WASHES.iter().chain(&PARS).copied().collect();
        sel(&washes_pars)?;
        rgbw(*r, *g, *b, *w)?;
        sel(&SPOTS)?;
        set("color_wheel", slot(*wheel))?;
        let all: Vec<u32> = SPOTS.iter().chain(&WASHES).chain(&PARS).copied().collect();
        sel(&all)?;
        preset(i as u32 + 1, name, "color")?;
        run(json!({"op": "clear"}))?;
    }
    // Positiepresets voor de moving heads.
    let positions: [(&str, f64, f64); 3] = [
        (tr("Midden", "Centre"), 50.0, 50.0),
        (tr("Publiek", "Audience"), 50.0, 70.0),
        (tr("Achterdoek", "Backdrop"), 50.0, 30.0),
    ];
    for (i, (name, pan, tilt)) in positions.iter().enumerate() {
        sel(&movers)?;
        set("pan", pct(*pan))?;
        set("tilt", pct(*tilt))?;
        preset(11 + i as u32, name, "position")?;
        run(json!({"op": "clear"}))?;
    }
    // Beam: gobo in de spots, washes breed.
    sel(&SPOTS)?;
    set("gobo", slot(70))?;
    sel(&WASHES)?;
    set("zoom", pct(10.0))?; // dit profiel loopt van breed (0) naar smal
    set("shutter", OPEN)?;
    sel(&movers)?;
    preset(21, tr("Gobo en breed", "Gobo and wide"), "beam")?;
    run(json!({"op": "clear"}))?;

    // Cues. Na opnemen is de programmer weer leeg.
    let cmdline = |text: &str| run(json!({"op": "command", "text": text}));
    let apply = |id: u32| run(json!({"op": "apply_preset", "id": id}));
    let record = |number: &str, label: &str, fade: f64| -> Result<(), String> {
        run(json!({"op": "record", "number": number, "mode": "track"}))?;
        run(json!({"op": "edit_cue", "number": number, "label": label,
            "fade_in": fade, "fade_out": fade}))
    };
    // 1: zaal in, achterdoek blauw.
    cmdline("g 3 @ 40")?;
    apply(4)?;
    cmdline("g 2")?;
    set("shutter", OPEN)?;
    record("1", tr("Vooraf", "Preshow"), 3.0)?;
    // 2: opkomst, front en amber washes.
    cmdline("g 4 @ 80")?;
    cmdline("g 2 @ 70")?;
    apply(3)?;
    apply(11)?;
    apply(21)?;
    record("2", tr("Opkomst", "Entrance"), 4.0)?;
    // 3: dialoog, spots met gobo, washes zakken. De spots komen 1 s later.
    cmdline("g 1 @ vol")?;
    apply(1)?;
    apply(11)?;
    apply(21)?;
    cmdline("g 2 @ 40")?;
    record("3", tr("Dialoog", "Dialogue"), 3.0)?;
    run(json!({"op": "edit_cue", "number": "3",
        "parts": [{"fixtures": SPOTS, "fade_in": 3.0, "fade_out": 3.0, "delay": 1.0}]}))?;
    // 4: alles rood in 2 s.
    let warm: Vec<u32> = SPOTS.iter().chain(&WASHES).chain(&PARS).copied().collect();
    sel(&warm)?;
    apply(2)?;
    cmdline("g 4 @ 50")?;
    record("4", tr("Rood", "Red"), 2.0)?;
    // 5: feest met effecten; start vanzelf 4 s na cue 4.
    sel(&PARS)?;
    cmdline("g 3 @ vol")?;
    run(json!({"op": "effect_start", "preset": "rainbow"}))?;
    sel(&SPOTS)?;
    run(json!({"op": "effect_start", "preset": "circle"}))?;
    sel(&WASHES)?;
    run(json!({"op": "effect_start", "preset": "chase"}))?;
    cmdline("g 4 @ 20")?;
    record("5", tr("Feest", "Party"), 1.0)?;
    run(json!({"op": "edit_cue", "number": "5", "trigger": {"kind": "wait", "seconds": 4.0}}))?;
    // 6: alles uit, effecten stoppen.
    cmdline("g 1 + g 2 + g 3 + g 4 @ 0")?;
    record("6", tr("Einde", "End"), 3.0)?;
    run(json!({"op": "edit_cue", "number": "6", "effects_off": true}))?;

    // Submasters.
    let sub = |id: u32, name: &str| -> Result<(), String> {
        run(json!({"op": "store_sub", "id": id, "name": name, "merge": false}))?;
        run(json!({"op": "clear"}))
    };
    cmdline("g 4 @ 70")?;
    sub(1, "Front")?;
    cmdline("g 3 @ vol")?;
    apply(4)?;
    sub(2, tr("Pars blauw", "Pars blue"))?;
    cmdline("g 1 @ vol")?;
    apply(6)?;
    apply(12)?;
    sub(3, tr("Spots paars", "Spots purple"))?;
    sel(&PARS)?;
    cmdline("g 3 @ vol")?;
    run(json!({"op": "effect_start", "preset": "color_wave"}))?;
    sub(4, tr("Pars golf", "Pars wave"))?;

    // Macro's.
    run(json!({"op": "macro_store", "id": 1, "name": tr("Pauze", "Interval"), "steps": [
        {"do": "goto", "cue": "6"},
        {"wait": 3.0, "do": "goto", "cue": "1"},
        {"do": "sub", "id": 1, "level": 50, "fade": 5.0}]}))?;
    run(json!({"op": "macro_store", "id": 2, "name": tr("Applaus", "Applause"), "steps": [
        {"do": "sub", "id": 1, "level": 100, "fade": 1.0},
        {"do": "sub", "id": 4, "level": 100, "fade": 1.0},
        {"wait": 8.0, "do": "sub", "id": 4, "level": 0, "fade": 4.0},
        {"do": "sub", "id": 1, "level": 0, "fade": 4.0}]}))?;

    // Terug naar het begin, zonder selectie of programmer.
    run(json!({"op": "reset"}))?;
    run(json!({"op": "clear"}))?;
    let show = c.core.lock().unwrap_or_else(|p| p.into_inner()).show.clone();
    Ok(show)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sterklicht_show::library::Library;

    #[test]
    fn testshow_bouwt() {
        let lib = Library::bundled();
        let show = build(&|k| lib.fixture(k)).unwrap();
        assert_eq!(show.name, "Testshow");
        assert_eq!(show.patch.fixtures.len(), 4 + 4 + 8 + 6 + 1);
        assert_eq!(show.stage.places.len(), 23);
        assert_eq!(show.stage.decor.len(), 5);
        // De spots kennen hun hoeken uit het profiel.
        assert!(show.patch.types.iter().any(|t| t.optics.pan > 0));
        assert_eq!(show.cues.cues.len(), 6);
        assert_eq!(show.cues.cues[2].parts.len(), 1);
        assert!(!show.cues.cues[4].effects.is_empty(), "cue 5 heeft effecten");
        assert_eq!(show.submasters.list.len(), 4);
        assert_eq!(show.macros.list.len(), 2);
        // Richten vanuit 3D: alles of niets, en met Oops weer weg.
        let c = ShowControl::new(show.clone(), None, 1);
        let aim = |text: &str| c.apply(serde_json::from_str(text).unwrap());
        assert!(aim(r#"{"op":"aim","aims":[{"fixture":1,"pan":100,"tilt":200},{"fixture":31,"pan":1,"tilt":1}]}"#).is_err());
        assert!(c.programmer().values.is_empty(), "31 is een dimmer: ook lamp 1 blijft staan");
        aim(r#"{"op":"aim","aims":[{"fixture":1,"pan":100,"tilt":200},{"fixture":2,"pan":300,"tilt":400}]}"#).unwrap();
        assert_eq!(c.programmer().values.len(), 2);
        aim(r#"{"op":"undo"}"#).unwrap();
        assert!(c.programmer().values.is_empty());
        // Het bestand gaat heen en terug.
        Show::from_json(&show.to_json()).unwrap();
    }
}

/// Een grote show voor de meting van de systeemeisen: per universe 8 spots,
/// 8 washes, 40 LED-pars en 100 dimmers (468 kanalen), met in cue 1 alles aan
/// en op elke lamp een lopend effect. Zie `docs/ontwikkelen.md`.
#[cfg(test)]
pub fn build_large(
    universes: u16,
    fixture: &dyn Fn(&str) -> Result<FixtureType, String>,
) -> Result<Show, String> {
    let c = ShowControl::new(Show::default(), None, universes);
    let run = |v: Json| -> Result<(), String> {
        let text = v.to_string();
        let cmd: ShowCmd =
            serde_json::from_value(v).map_err(|e| format!("meetshow: {e} in {text}"))?;
        c.apply(cmd).map(|_| ()).map_err(|e| format!("meetshow: {e} in {text}"))
    };
    for key in [SPOT, WASH] {
        c.apply(ShowCmd::AddLibraryType { fixture_type: fixture(key)? })?;
    }
    run(json!({"op": "rename", "name": format!("Meetshow {universes} universes")}))?;
    let mut spots = vec![];
    let mut washes = vec![];
    let mut pars = vec![];
    let mut dimmers = vec![];
    for u in 1..=universes as u32 {
        let base = u * 1000;
        let patch = |first: u32, count: u32, label: &str, key: &str, mode: &str, address: u16| {
            run(json!({"op": "patch_add", "count": count, "fixture": {
                "number": base + first, "label": label, "type_key": key, "mode": mode,
                "universe": u, "address": address}}))
        };
        patch(1, 8, "Spot", SPOT, "11-channel", 1)?;
        patch(11, 8, "Wash", WASH, "15-channel", 89)?;
        patch(101, 40, "Par", "sterklicht/rgbw", "4-kanaals", 209)?;
        patch(201, 100, "Dimmer", "sterklicht/dimmer", "1-kanaals", 369)?;
        spots.extend((1..=8).map(|i| base + i));
        washes.extend((11..=18).map(|i| base + i));
        pars.extend((101..=140).map(|i| base + i));
        dimmers.extend((201..=300).map(|i| base + i));
    }
    // Alles op het toneel (16 x 10 m), in rijen, zodat Live licht iets te tekenen heeft.
    run(json!({"op": "stage_size", "width": 16, "depth": 10, "audience": 8, "wings": 3}))?;
    let all: Vec<u32> = spots.iter().chain(&washes).chain(&pars).chain(&dimmers).copied().collect();
    let cols = 40;
    for (i, n) in all.iter().enumerate() {
        let (x, y) = ((i % cols) as f64 * 0.4 + 0.2, (i / cols) as f64 * 10.0 / 32.0);
        run(json!({"op": "place", "fixture": n,
            "place": {"x": x, "y": y.min(9.9), "height": 7.0, "rotation": 0.0, "on": null}}))?;
    }
    let sel = |list: &[u32]| run(json!({"op": "select", "fixtures": list}));
    let at = |list: &[u32], pct: u32| -> Result<(), String> {
        sel(list)?;
        run(json!({"op": "set", "attr": "dimmer", "value": pct * 65535 / 100}))
    };
    at(&spots, 100)?;
    run(json!({"op": "effect_start", "preset": "circle"}))?;
    at(&washes, 80)?;
    run(json!({"op": "effect_start", "preset": "chase"}))?;
    at(&pars, 100)?;
    run(json!({"op": "effect_start", "preset": "rainbow"}))?;
    at(&dimmers, 70)?;
    run(json!({"op": "effect_start", "preset": "chase"}))?;
    run(json!({"op": "record", "number": "1", "mode": "track"}))?;
    run(json!({"op": "edit_cue", "number": "1", "label": "Alles met effecten",
        "fade_in": 2.0, "fade_out": 2.0}))?;
    run(json!({"op": "reset"}))?;
    run(json!({"op": "clear"}))?;
    let show = c.core.lock().unwrap_or_else(|p| p.into_inner()).show.clone();
    Ok(show)
}

#[cfg(test)]
mod meetshow {
    use super::*;
    use sterklicht_show::library::Library;

    /// Schrijft meetshow-2.json, -4, -8 en -16 naar `MEETSHOW_DIR` (standaard
    /// target/), en ter vergelijking de gewone testshow als meetshow-1.json, de
    /// demoshow (bij het refrein) en 16 universes met losse pixels.
    #[test]
    #[ignore]
    fn meetshows_schrijven() {
        let lib = Library::bundled();
        let dir = std::env::var("MEETSHOW_DIR").unwrap_or_else(|_| "../../target".into());
        let small = build(&|k| lib.fixture(k)).unwrap();
        std::fs::write(format!("{dir}/meetshow-1.json"), small.to_json()).unwrap();
        let mut demo = crate::demoshow::build(&|k| lib.fixture(k)).unwrap();
        // Klaar om met GO de drukste cue te starten.
        let busy = demo.cues.cues.iter().enumerate().max_by_key(|(_, c)| c.effects.len()).unwrap();
        demo.active_cue = demo.cues.cues.get(busy.0.wrapping_sub(1)).map(|c| c.number);
        std::fs::write(format!("{dir}/meetshow-demo.json"), demo.to_json()).unwrap();
        std::fs::write(format!("{dir}/meetshow-pixels.json"), pixels().to_json()).unwrap();
        for n in [2u16, 4, 8, 16] {
            let show = build_large(n, &|k| lib.fixture(k)).unwrap();
            assert_eq!(show.patch.fixtures.len(), 156 * n as usize);
            assert!(!show.cues.cues[0].effects.is_empty());
            std::fs::write(format!("{dir}/meetshow-{n}.json"), show.to_json()).unwrap();
        }
    }

    /// 16 universes vol ledstrips (170 pixels), met een regenboog over alle pixels.
    fn pixels() -> Show {
        let c = ShowControl::new(Show::default(), None, 16);
        let run = |v: Json| c.apply(serde_json::from_value(v).unwrap()).unwrap();
        run(json!({"op": "add_strip", "pixels": 170, "order": "RGB", "length_cm": 500}));
        let (key, mode) = {
            let core = c.core.lock().unwrap();
            let t = core.show.patch.types.iter().find(|t| t.modes[0].pixel_count() == 170).unwrap();
            (t.key.clone(), t.modes[0].name.clone())
        };
        for u in 1..=16 {
            run(json!({"op": "patch_add", "count": 1, "fixture": {"number": u, "label": "Strip",
                "type_key": key, "mode": mode, "universe": u, "address": 1}}));
            run(json!({"op": "place", "fixture": u, "place": {"x": 5.0, "y": u as f64 * 0.4,
                "height": 5.0, "rotation": 0.0, "on": null}}));
        }
        run(json!({"op": "select", "fixtures": (1..=16).collect::<Vec<_>>()}));
        run(json!({"op": "set", "attr": "dimmer", "value": 65535}));
        run(json!({"op": "effect_start", "preset": "rainbow"}));
        run(json!({"op": "record", "number": "1", "mode": "track"}));
        run(json!({"op": "reset"}));
        run(json!({"op": "clear"}));
        let core = c.core.lock().unwrap();
        core.show.clone()
    }

    /// Hoe lang één frame rekenen duurt, zonder netwerk en scherm:
    /// `cargo test --release -p sterklicht rekentijd -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn rekentijd() {
        use sterklicht_core::{Renderer, CHANNELS};
        let lib = Library::bundled();
        let get = |k: &str| lib.fixture(k);
        let shows = [
            ("demoshow", crate::demoshow::build(&get).unwrap()),
            ("8 universes", build_large(8, &get).unwrap()),
            ("16 universes", build_large(16, &get).unwrap()),
            ("16 universes pixels", pixels()),
        ];
        for (name, show) in shows {
            let last = show.cues.cues.iter().enumerate().max_by_key(|(_, c)| c.effects.len());
            let number = last.unwrap().1.number.to_string();
            let c = ShowControl::new(show, None, 16);
            c.apply(serde_json::from_value(json!({"op": "goto", "number": number})).unwrap())
                .unwrap();
            let r = c.renderer();
            let mut frames: Vec<(u16, [u8; CHANNELS])> =
                (1..=16).map(|u| (u, [0; CHANNELS])).collect();
            let start = std::time::Instant::now();
            let n = 300;
            for i in 0..n {
                frames.iter_mut().for_each(|f| f.1 = [0; CHANNELS]);
                r.render(start + std::time::Duration::from_millis(10_000 + i * 23), &mut frames);
            }
            let us = start.elapsed().as_micros() as f64 / n as f64;
            println!("{name}: {us:.0} µs per frame ({:.1}% van een kern)", us * 44.0 / 1e4);
        }
    }
}
