//! De ingebouwde testshow: een klein theater met spots, washes, LED-pars,
//! frontlicht en een hazer, met groepen, presets, cues, submasters en
//! effecten. Handig om Sterklicht te proberen zonder eigen lampen.
//!
//! De show wordt opgebouwd met dezelfde commando's als de schermen sturen,
//! zodat hij altijd past bij de huidige versie van het showbestand.

use serde_json::{json, Value as Json};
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
    run(json!({"op": "rename", "name": "Testshow"}))?;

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
    rig("Zaalbrug", "bridge", -4.0, 6.0)?; // 1
    rig("Trek 1", "bar", 2.0, 7.0)?; // 2
    rig("Trek 2", "bar", 5.0, 7.0)?; // 3
    let place = |n: u32, x: f64, y: f64, height: f64, rotation: f64, on: Option<u32>| {
        run(json!({"op": "place", "fixture": n,
            "place": {"x": x, "y": y, "height": height, "rotation": rotation, "on": on}}))
    };
    for (i, n) in FRONT.iter().enumerate() {
        place(*n, 1.5 + i as f64 * 1.8, -4.0, 6.0, 180.0, Some(1))?;
    }
    for (i, n) in WASHES.iter().enumerate() {
        place(*n, 1.5 + i as f64 * 3.0, 2.0, 7.0, 0.0, Some(2))?;
    }
    for (i, n) in SPOTS.iter().enumerate() {
        place(*n, 1.5 + i as f64 * 3.0, 5.0, 7.0, 0.0, Some(3))?;
    }
    // LED-pars op de vloer achterin, schuin over de vloer naar voren.
    for (i, n) in PARS.iter().enumerate() {
        place(*n, 0.75 + i as f64 * 1.5, 7.6, 0.3, 0.0, None)?;
    }
    place(HAZER, -1.5, 7.0, 0.3, 90.0, None)?;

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
    group(6, "Pars even", &even)?;
    run(json!({"op": "clear"}))?;

    // Kleurpresets: washes en pars mengen, spots pakken het vak van het wiel.
    let preset = |id: u32, name: &str, kind: &str| {
        run(json!({"op": "store_preset", "id": id, "name": name, "kind": kind, "merge": false}))
    };
    let colors: [(&str, [f64; 4], u16); 6] = [
        ("Wit", [0.0, 0.0, 0.0, 100.0], 5),
        ("Rood", [100.0, 0.0, 0.0, 0.0], 16),
        ("Amber", [100.0, 45.0, 0.0, 20.0], 27),
        ("Blauw", [0.0, 10.0, 100.0, 0.0], 60),
        ("Groen", [0.0, 100.0, 10.0, 0.0], 49),
        ("Paars", [60.0, 0.0, 100.0, 0.0], 82),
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
    let positions: [(&str, f64, f64); 3] =
        [("Midden", 50.0, 50.0), ("Publiek", 50.0, 30.0), ("Achterdoek", 50.0, 70.0)];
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
    set("zoom", pct(80.0))?;
    set("shutter", slot(1))?;
    sel(&movers)?;
    preset(21, "Gobo en breed", "beam")?;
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
    set("shutter", slot(1))?;
    record("1", "Vooraf", 3.0)?;
    // 2: opkomst, front en amber washes.
    cmdline("g 4 @ 80")?;
    cmdline("g 2 @ 70")?;
    apply(3)?;
    apply(11)?;
    apply(21)?;
    record("2", "Opkomst", 4.0)?;
    // 3: dialoog, spots met gobo, washes zakken. De spots komen 1 s later.
    cmdline("g 1 @ vol")?;
    apply(1)?;
    apply(11)?;
    apply(21)?;
    cmdline("g 2 @ 40")?;
    record("3", "Dialoog", 3.0)?;
    run(json!({"op": "edit_cue", "number": "3",
        "parts": [{"fixtures": SPOTS, "fade_in": 3.0, "fade_out": 3.0, "delay": 1.0}]}))?;
    // 4: alles rood in 2 s.
    let warm: Vec<u32> = SPOTS.iter().chain(&WASHES).chain(&PARS).copied().collect();
    sel(&warm)?;
    apply(2)?;
    cmdline("g 4 @ 50")?;
    record("4", "Rood", 2.0)?;
    // 5: feest met effecten; start vanzelf 4 s na cue 4.
    sel(&PARS)?;
    cmdline("g 3 @ vol")?;
    run(json!({"op": "effect_start", "preset": "rainbow"}))?;
    sel(&SPOTS)?;
    run(json!({"op": "effect_start", "preset": "circle"}))?;
    sel(&WASHES)?;
    run(json!({"op": "effect_start", "preset": "chase"}))?;
    cmdline("g 4 @ 20")?;
    record("5", "Feest", 1.0)?;
    run(json!({"op": "edit_cue", "number": "5", "trigger": {"kind": "wait", "seconds": 4.0}}))?;
    // 6: alles uit, effecten stoppen.
    cmdline("g 1 + g 2 + g 3 + g 4 @ 0")?;
    record("6", "Einde", 3.0)?;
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
    sub(2, "Pars blauw")?;
    cmdline("g 1 @ vol")?;
    apply(6)?;
    apply(12)?;
    sub(3, "Spots paars")?;
    sel(&PARS)?;
    cmdline("g 3 @ vol")?;
    run(json!({"op": "effect_start", "preset": "color_wave"}))?;
    sub(4, "Pars golf")?;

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
        assert_eq!(show.cues.cues.len(), 6);
        assert_eq!(show.cues.cues[2].parts.len(), 1);
        assert!(!show.cues.cues[4].effects.is_empty(), "cue 5 heeft effecten");
        assert_eq!(show.submasters.list.len(), 4);
        // Het bestand gaat heen en terug.
        Show::from_json(&show.to_json()).unwrap();
    }
}
