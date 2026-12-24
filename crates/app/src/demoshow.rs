//! De ingebouwde demoshow: een concertpodium dat laat zien wat Sterklicht kan.
//! Een ledwand met foto's en GIF's, decor en gerichte spots voor 3D, effecten
//! op de maat, een lichtshow op tijdcode, macro's, rook en alle soorten faders.
//!
//! Anders dan de testshow (klein, om snel lampen te proberen) is deze bedoeld
//! om te bekijken. Hij gebruikt 3 universes. De beelden komen uit
//! `tools/demobeelden.py`.

use serde_json::{json, Value as Json};
use sterklicht_lang::tr;
use sterklicht_show::effect::{Area, Effect, Kind, Motion, Order, StepMode, View};
use sterklicht_show::media::decode;
use sterklicht_show::{FixtureType, Show};

use crate::show::{ShowCmd, ShowControl};
use crate::testshow::{SPOT, WASH};

/// Lampnummers.
const SPOTS: [u32; 6] = [1, 2, 3, 4, 5, 6];
const WASHES: [u32; 6] = [11, 12, 13, 14, 15, 16];
const PARS: [u32; 8] = [21, 22, 23, 24, 25, 26, 27, 28];
const FRONT: [u32; 6] = [31, 32, 33, 34, 35, 36];
const HAZER: u32 = 41;
/// De ledwand, van onder naar boven.
const STRIPS: [u32; 8] = [51, 52, 53, 54, 55, 56, 57, 58];

/// Shutter van de washes open: 0–3 is open, vanaf 4 knippert hij.
const OPEN: u16 = 2 * 257;

/// Spots op de vloer achter de band, met de kop omhoog.
const FLOOR: [u32; 8] = [61, 62, 63, 64, 65, 66, 67, 68];
/// Een ring van ledpars boven de band.
const RING: [u32; 12] = [71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82];
const BLINDERS: [u32; 4] = [91, 92, 93, 94];

/// Kleurpresets.
const WHITE: u32 = 1;
const RED: u32 = 2;
const AMBER: u32 = 3;
const BLUE: u32 = 4;
const CYAN: u32 = 5;
const PURPLE: u32 = 6;
/// Positiepresets.
const SINGER: u32 = 11;
const DRUMMER: u32 = 12;
const BAND: u32 = 13;
const AUDIENCE: u32 = 14;
const FANNED: u32 = 15;
/// Beampresets.
const NO_GOBO: u32 = 21;
const GOBO: u32 = 22;

/// Beelden, in de volgorde van toevoegen.
const SUNSET: u32 = 1;
const FIRE: u32 = 2;
const TEXT: u32 = 3;

/// Procent naar een 16-bits waarde.
fn pct(p: f64) -> u16 {
    (p / 100.0 * 65535.0).round() as u16
}

/// Een vak van een wiel (OFL geeft 8-bits beginwaarden): iets voorbij het begin.
fn slot(v8: u16) -> u16 {
    (v8 + 4) * 257
}

/// Pan en tilt (16 bits) waarmee een moving head op `from` naar `to` schijnt;
/// `standing` als hij op de vloer staat in plaats van hangt. Zelfde rekenwerk als `aimAt` in `static/js/view3d.js`.
fn aim(from: [f64; 3], to: [f64; 3], standing: bool, range: (f64, f64)) -> (u16, u16) {
    let [dx, dy, dz] = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let length = (dx * dx + dy * dy + dz * dz).sqrt();
    let up = if standing { -1.0 } else { 1.0 };
    let tilt = (-dz * up / length).clamp(-1.0, 1.0).acos().to_degrees();
    let pan = up * dx.atan2(-dy).to_degrees();
    // Naar achteren wijzen kan ook met een omgekeerde tilt: dan hoeft pan minder ver.
    let (pan, tilt) =
        if pan.abs() > 90.0 { (pan - 180.0 * pan.signum(), -tilt) } else { (pan, tilt) };
    let raw = |v: f64, range: f64| pct(((v / range + 0.5) * 100.0).clamp(0.0, 100.0));
    (raw(pan, range.0), raw(tilt, range.1))
}

/// Bouwt de demoshow. `fixture` haalt een profiel uit de bibliotheek.
pub fn build(fixture: &dyn Fn(&str) -> Result<FixtureType, String>) -> Result<Show, String> {
    let c = ShowControl::new(Show::default(), None, 3);
    let run = |v: Json| -> Result<(), String> {
        let text = v.to_string();
        let cmd: ShowCmd =
            serde_json::from_value(v).map_err(|e| format!("demoshow: {e} in {text}"))?;
        c.apply(cmd).map(|_| ()).map_err(|e| format!("demoshow: {e} in {text}"))
    };
    let set = |attr: &str, value: u16| run(json!({"op": "set", "attr": attr, "value": value}));
    let sel = |list: &[u32]| run(json!({"op": "select", "fixtures": list}));
    let cmdline = |text: &str| run(json!({"op": "command", "text": text}));
    let clear = || run(json!({"op": "clear"}));

    let mut ranges = Vec::new();
    for key in [SPOT, WASH] {
        let t = fixture(key)?;
        let or = |v: u16, normal: f64| if v == 0 { normal } else { v as f64 };
        ranges.push((or(t.optics.pan, 540.0), or(t.optics.tilt, 270.0)));
        c.apply(ShowCmd::AddLibraryType { fixture_type: t })?;
    }
    run(json!({"op": "add_strip", "pixels": 32, "order": "GRB", "length_cm": 600}))?;
    run(json!({"op": "rename", "name": tr("Demoshow", "Showcase")}))?;

    // Patch.
    let patch = |first: u32, count: u32, label: &str, key: &str, mode: &str, at: (u16, u16)| {
        run(json!({"op": "patch_add", "count": count, "fixture": {
            "number": first, "label": label, "type_key": key, "mode": mode,
            "universe": at.0, "address": at.1}}))
    };
    patch(1, 6, "Spot", SPOT, "11-channel", (1, 1))?;
    patch(11, 6, "Wash", WASH, "15-channel", (1, 67))?;
    patch(21, 8, "Par", "sterklicht/rgbw", "4-kanaals", (1, 157))?;
    patch(31, 6, "Front", "sterklicht/dimmer", "1-kanaals", (1, 189))?;
    patch(HAZER, 1, "Hazer", "sterklicht/hazer-2", "2-kanaals", (1, 195))?;
    patch(51, 3, tr("Ledwand", "LED wall"), "strip/32-grb-600", "96-kanaals", (1, 201))?;
    patch(54, 5, tr("Ledwand", "LED wall"), "strip/32-grb-600", "96-kanaals", (2, 1))?;

    patch(61, 8, tr("Vloerspot", "Floor spot"), SPOT, "11-channel", (3, 1))?;
    patch(71, 12, "Ring", "sterklicht/rgbw", "4-kanaals", (3, 89))?;
    patch(91, 4, "Blinder", "sterklicht/dimmer", "1-kanaals", (3, 137))?;

    // Toneel van 14 x 9 m met een zaalbrug, twee trekken en twee torens.
    run(json!({"op": "stage_size", "width": 14, "depth": 9, "audience": 8, "wings": 3}))?;
    let rig = |name: &str, kind: &str, from: [f64; 2], to: [f64; 2], height: f64| {
        run(json!({"op": "rig_add", "position": {"name": name, "kind": kind,
            "x1": from[0], "y1": from[1], "x2": to[0], "y2": to[1], "height": height}}))
    };
    rig(tr("Zaalbrug", "FOH bridge"), "bridge", [1.0, -4.0], [13.0, -4.0], 6.0)?; // 1
    rig(tr("Trek 1", "Bar 1"), "bar", [0.5, 1.5], [13.5, 1.5], 7.0)?; // 2
    rig(tr("Trek 2", "Bar 2"), "bar", [0.5, 4.5], [13.5, 4.5], 7.0)?; // 3
    rig(tr("Toren links", "Tower left"), "tower", [0.5, 4.0], [0.5, 4.0], 4.0)?; // 4
    rig(tr("Toren rechts", "Tower right"), "tower", [13.5, 4.0], [13.5, 4.0], 4.0)?; // 5
    let mut heads = Vec::new();
    let place = |n: u32, at: [f64; 3], rotation: f64, tilt: Option<f64>, on: Option<u32>| {
        run(json!({"op": "place", "fixture": n, "place": {"x": at[0], "y": at[1],
            "height": at[2], "rotation": rotation, "tilt": tilt, "on": on}}))
    };
    for (i, n) in FRONT.iter().enumerate() {
        place(*n, [2.0 + i as f64 * 2.0, -4.0, 6.0], 180.0, Some(52.0), Some(1))?;
    }
    for (list, y, on, range) in [(WASHES, 1.5, 2, ranges[1]), (SPOTS, 4.5, 3, ranges[0])] {
        for (i, n) in list.iter().enumerate() {
            let at = [1.5 + i as f64 * 2.2, y, 7.0];
            place(*n, at, 0.0, None, Some(on))?;
            // De kop hangt een eindje onder de trek.
            heads.push((*n, i, [at[0], at[1], at[2] - 0.45], false, range));
        }
    }
    for (i, n) in FLOOR.iter().enumerate() {
        let at = [0.9 + i as f64 * 12.2 / 7.0, 5.35, 0.1];
        place(*n, at, 0.0, None, None)?;
        heads.push((*n, i, [at[0], at[1], at[2] + 0.45], true, ranges[0]));
    }
    // De ring schijnt schuin naar buiten, als een kroonluchter.
    for (i, n) in RING.iter().enumerate() {
        let turn = i as f64 * 30.0;
        let (sin, cos) = turn.to_radians().sin_cos();
        let at = [7.0 + 1.4 * sin, 3.1 - 1.4 * cos, 5.8];
        place(*n, at, turn, Some(25.0), None)?;
    }
    for (i, n) in BLINDERS.iter().enumerate() {
        place(*n, [[2.6, 4.8, 9.2, 11.4][i], 1.5, 7.0], 0.0, Some(60.0), Some(2))?;
    }
    // Vier pars per toren, naar het midden.
    for (i, n) in PARS.iter().enumerate() {
        let (x, rotation, on) = if i < 4 { (0.5, 80.0, 4) } else { (13.5, 280.0, 5) };
        place(*n, [x, 4.0, 1.0 + (i % 4) as f64], rotation, Some(85.0), Some(on))?;
    }
    place(HAZER, [-1.5, 7.0, 0.3], 90.0, None, None)?;
    // De ledwand loopt schuin omhoog, als een trap: zo zie je het beeld op de
    // plattegrond én vanuit de zaal.
    for (i, n) in STRIPS.iter().enumerate() {
        let i = i as f64;
        place(*n, [7.0, 5.6 + i * 0.4, 1.0 + i * 0.45], 0.0, Some(90.0), None)?;
    }

    // Decor: de band.
    let decor = |name: &str, kind: &str, at: [f64; 4], size: [f64; 3], color: &str| {
        run(json!({"op": "decor_add", "decor": {"name": name, "kind": kind,
            "x": at[0], "y": at[1], "z": at[2], "rotation": at[3],
            "width": size[0], "depth": size[1], "height": size[2], "color": color}}))
    };
    let person = [0.5, 0.4, 1.75];
    decor(
        tr("Drumpodium", "Drum riser"),
        "block",
        [7.0, 4.2, 0.0, 0.0],
        [3.0, 2.0, 0.5],
        "#6f675c",
    )?;
    decor(tr("Zanger", "Singer"), "person", [7.0, 1.4, 0.0, 0.0], person, "#a5a7b0")?;
    decor("Drummer", "person", [7.0, 4.4, 0.5, 0.0], [0.5, 0.4, 1.4], "#8d8f99")?;
    decor(tr("Trom", "Bass drum"), "column", [7.0, 3.7, 0.5, 0.0], [0.7, 0.7, 0.6], "#a03030")?;
    decor(tr("Gitarist", "Guitarist"), "person", [4.2, 2.2, 0.0, 0.0], person, "#8d8f99")?;
    decor(tr("Bassist", "Bass player"), "person", [9.8, 2.2, 0.0, 0.0], person, "#8d8f99")?;
    decor(
        tr("Versterker links", "Amplifier left"),
        "block",
        [3.0, 4.2, 0.0, 10.0],
        [1.2, 0.6, 1.2],
        "#4a4a50",
    )?;
    decor(
        tr("Versterker rechts", "Amplifier right"),
        "block",
        [11.0, 4.2, 0.0, 350.0],
        [1.2, 0.6, 1.2],
        "#4a4a50",
    )?;

    // Groepen.
    let join = |lists: &[&[u32]]| -> Vec<u32> { lists.concat() };
    let movers = join(&[&SPOTS, &WASHES, &FLOOR]);
    let color = join(&[&SPOTS, &WASHES, &PARS, &STRIPS, &FLOOR, &RING]);
    let mix = join(&[&WASHES, &PARS, &STRIPS, &RING]);
    let group = |id: u32, name: &str, list: &[u32]| -> Result<(), String> {
        sel(list)?;
        run(json!({"op": "store_group", "id": id, "name": name}))
    };
    group(1, "Spots", &SPOTS)?;
    group(2, "Washes", &WASHES)?;
    group(3, "Pars", &PARS)?;
    group(4, "Front", &FRONT)?;
    group(5, tr("Ledwand", "LED wall"), &STRIPS)?;
    group(6, "Moving heads", &movers)?;
    group(7, tr("Alle kleur", "All colour"), &color)?;
    group(8, tr("Vloerspots", "Floor spots"), &FLOOR)?;
    group(9, "Ring", &RING)?;
    group(10, "Blinders", &BLINDERS)?;
    clear()?;

    // Kleurpresets: de spots pakken het vak van het wiel, de rest mengt.
    let preset = |id: u32, name: &str, kind: &str| -> Result<(), String> {
        run(json!({"op": "store_preset", "id": id, "name": name, "kind": kind, "merge": false}))?;
        clear()
    };
    let colors: [(u32, &str, [f64; 3], u16); 6] = [
        (WHITE, tr("Wit", "White"), [100.0, 90.0, 75.0], 5),
        (RED, tr("Rood", "Red"), [100.0, 0.0, 0.0], 16),
        (AMBER, "Amber", [100.0, 45.0, 0.0], 27),
        (BLUE, tr("Blauw", "Blue"), [0.0, 10.0, 100.0], 60),
        (CYAN, tr("Cyaan", "Cyan"), [0.0, 80.0, 100.0], 71),
        (PURPLE, tr("Paars", "Purple"), [60.0, 0.0, 100.0], 82),
    ];
    for (id, name, [r, g, b], wheel) in colors {
        sel(&mix)?;
        set("red", pct(r))?;
        set("green", pct(g))?;
        set("blue", pct(b))?;
        sel(&join(&[&WASHES, &PARS, &RING]))?;
        set("white", if id == WHITE { pct(100.0) } else { 0 })?;
        sel(&join(&[&SPOTS, &FLOOR]))?;
        set("color_wheel", slot(wheel))?;
        sel(&color)?;
        preset(id, name, "color")?;
    }
    // Positiepresets: elke moving head gericht op een punt, zoals met Richten in
    // 3D. `up` is voor de spots op de vloer.
    type Points<'a> = &'a dyn Fn(usize) -> [f64; 3];
    let point = |id: u32, name: &str, to: Points, up: Points| -> Result<(), String> {
        let aims: Vec<Json> = heads
            .iter()
            .map(|(n, i, from, standing, range)| {
                let target = if *standing { up(*i) } else { to(*i) };
                let (pan, tilt) = aim(*from, target, *standing, *range);
                json!({"fixture": n, "pan": pan, "tilt": tilt})
            })
            .collect();
        sel(&movers)?;
        run(json!({"op": "aim", "aims": aims}))?;
        preset(id, name, "position")
    };
    let singer = |_| [7.0, 1.4, 1.2];
    let drummer = |_| [7.0, 4.4, 1.4];
    let band = |i| [[4.2, 2.2, 1.0], [7.0, 1.4, 1.0], [9.8, 2.2, 1.0]][i / 2];
    let audience = |i| [1.0 + i as f64 * 2.4, -5.0, 1.0];
    let fanned = |i| [-2.0 + i as f64 * 3.6, 0.5, 0.0];
    point(SINGER, tr("Zanger", "Singer"), &singer, &singer)?;
    point(DRUMMER, "Drummer", &drummer, &drummer)?;
    // Bij Band kruisen de vloerspots elkaar in de ring.
    point(BAND, "Band", &band, &|_| [7.0, 3.1, 5.8])?;
    point(AUDIENCE, tr("Publiek", "Audience"), &audience, &|i| [1.0 + i as f64 * 1.7, -5.0, 7.0])?;
    point(FANNED, tr("Waaier", "Fan-out"), &fanned, &|i| [-6.0 + i as f64 * 26.0 / 7.0, 3.5, 9.0])?;
    // Beam: gobo in of uit, washes open en breed.
    for (id, name, gobo) in [(NO_GOBO, "Open", 0), (GOBO, "Gobo", slot(70))] {
        sel(&join(&[&SPOTS, &FLOOR]))?;
        set("gobo", gobo)?;
        sel(&WASHES)?;
        set("zoom", pct(10.0))?; // dit profiel loopt van breed (0) naar smal
        set("shutter", OPEN)?;
        sel(&movers)?;
        preset(id, name, "beam")?;
    }

    // Beelden voor de ledwand.
    for (name, bytes) in [
        (tr("Zonsondergang", "Sunset"), &include_bytes!("demoshow/zonsondergang.png")[..]),
        (tr("Vuur", "Fire"), &include_bytes!("demoshow/vuur.gif")[..]),
        ("Sterklicht", &include_bytes!("demoshow/tekst.gif")[..]),
    ] {
        let frames = std::sync::Arc::new(decode(bytes)?);
        c.apply(ShowCmd::MediaAdd { name: name.into(), frames })?;
    }

    // Een groep op een stand, met presets.
    let look = |group: u32, level: u32, presets: &[u32]| -> Result<(), String> {
        cmdline(&format!("g {group} @ {level}"))?;
        presets.iter().try_for_each(|p| run(json!({"op": "apply_preset", "id": p})))
    };
    // Het net gestarte effect aanpassen.
    let tune = |change: &dyn Fn(&mut Effect)| -> Result<(), String> {
        let mut effect = c.programmer().effects.last().cloned().ok_or("demoshow: geen effect")?;
        change(&mut effect);
        c.apply(ShowCmd::EffectEdit { effect }).map(|_| ())
    };
    let fx = |list: &[u32], preset: &str, change: &dyn Fn(&mut Effect)| -> Result<(), String> {
        sel(list)?;
        run(json!({"op": "effect_start", "preset": preset}))?;
        tune(change)
    };
    let image = |list: &[u32], id: u32, slide: Motion, bpm: Option<f64>| -> Result<(), String> {
        sel(list)?;
        run(json!({"op": "effect_media", "media": id}))?;
        tune(&|e| {
            if let Kind::Media { area, view, motion, .. } = &mut e.kind {
                (*area, *view, *motion) = (Area::Lamps, View::Front, slide);
            }
            e.bpm = bpm.unwrap_or(e.bpm);
        })
    };
    let beats = |n: f64| move |e: &mut Effect| e.beats = Some(n);
    // Elke cue begint met alles uit en stopt de effecten van de vorige, zodat
    // je ook midden in de lijst kunt beginnen.
    let dark = || cmdline("g 7 + g 4 + g 10 @ 0");
    let record = |number: u32, label: &str, fade: f64, more: Json| -> Result<(), String> {
        let number = number.to_string();
        run(json!({"op": "record", "number": number, "mode": "track"}))?;
        let mut edit = json!({"op": "edit_cue", "number": number, "label": label,
            "fade_in": fade, "fade_out": fade, "effects_off": true});
        if let (Some(e), Json::Object(m)) = (edit.as_object_mut(), more) {
            e.extend(m);
        }
        run(edit)
    };
    let smoke = |number: u32, smoke: Json| {
        run(json!({"op": "cue_smoke", "number": number.to_string(), "smoke": smoke}))
    };

    // --- Inloop ---
    dark()?;
    look(6, 0, &[BAND, GOBO])?;
    look(2, 25, &[AMBER])?;
    look(5, 60, &[WHITE])?;
    image(&STRIPS, SUNSET, Motion::Left, Some(1.0))?;
    look(8, 20, &[BLUE, FANNED, NO_GOBO])?;
    look(9, 35, &[AMBER])?;
    record(
        1,
        tr("Zaal open", "Doors open"),
        5.0,
        json!({"scene": tr("Inloop", "Pre-show"),
        "note": tr("De foto schuift over de ledwand. De haze-timer loopt vanaf hier.", "The photo slides across the LED wall. The haze timer runs from here.")}),
    )?;
    smoke(1, json!({"timer": {"level": 30.0, "on": 4.0, "every": 60.0}}))?;

    dark()?;
    look(4, 40, &[])?;
    look(2, 50, &[AMBER])?;
    look(3, 40, &[BLUE])?;
    look(5, 30, &[WHITE])?;
    image(&STRIPS, SUNSET, Motion::Still, None)?;
    look(9, 50, &[AMBER])?;
    record(2, tr("Band komt op", "Band enters"), 4.0, json!({}))?;

    // --- Op de maat ---
    dark()?;
    look(1, 100, &[WHITE, DRUMMER, GOBO])?;
    look(5, 80, &[BLUE])?;
    fx(&STRIPS, "chase", &|e| {
        (e.beats, e.order, e.groups) = (Some(4.0), Order::LeftRight, 16);
    })?;
    look(8, 90, &[BLUE, FANNED, NO_GOBO])?;
    look(9, 80, &[CYAN])?;
    fx(&RING, "chase", &|e| (e.beats, e.groups) = (Some(4.0), 6))?;
    record(
        3,
        "Intro",
        1.0,
        json!({"scene": tr("Nummer 1: op de maat", "Song 1: on the beat"),
        "note": tr("Zet Meeluisteren aan in Beheer › Muziek, of tik de maat mee.", "Turn on Listen in Settings › Music, or tap along."),
        "parts": [{"fixtures": SPOTS, "fade_in": 2.0, "fade_out": 2.0, "delay": 1.0}]}),
    )?;

    dark()?;
    look(4, 45, &[])?;
    look(1, 80, &[CYAN, SINGER, NO_GOBO])?;
    look(2, 70, &[PURPLE, BAND])?;
    look(5, 80, &[PURPLE])?;
    fx(&WASHES, "pulse", &beats(4.0))?;
    fx(&STRIPS, "color_wave", &beats(8.0))?;
    look(8, 60, &[CYAN, BAND, NO_GOBO])?;
    look(9, 70, &[PURPLE])?;
    fx(&RING, "pulse", &beats(4.0))?;
    record(4, tr("Couplet", "Verse"), 2.0, json!({}))?;

    dark()?;
    look(4, 60, &[])?;
    look(1, 100, &[AMBER, FANNED, GOBO])?;
    look(2, 100, &[RED, BAND])?;
    look(3, 100, &[AMBER])?;
    look(5, 100, &[WHITE])?;
    fx(&SPOTS, "circle", &beats(8.0))?;
    fx(&WASHES, "chase", &|e| (e.beats, e.groups) = (Some(2.0), 2))?;
    fx(&PARS, "hit", &beats(1.0))?;
    image(&STRIPS, FIRE, Motion::Still, None)?;
    look(8, 100, &[AMBER, FANNED, NO_GOBO])?;
    look(9, 100, &[AMBER])?;
    fx(&FLOOR, "tilt_swing", &beats(4.0))?;
    fx(&RING, "chase", &|e| (e.beats, e.groups) = (Some(2.0), 4))?;
    record(5, tr("Refrein", "Chorus"), 0.5, json!({}))?;

    dark()?;
    look(4, 100, &[])?;
    look(1, 100, &[WHITE, AUDIENCE, NO_GOBO])?;
    look(2, 100, &[WHITE, AUDIENCE])?;
    look(3, 100, &[WHITE])?;
    look(5, 100, &[WHITE])?;
    look(8, 100, &[WHITE, AUDIENCE, NO_GOBO])?;
    look(9, 100, &[WHITE])?;
    look(10, 100, &[])?;
    record(
        6,
        tr("Slotklap", "Final hit"),
        0.0,
        json!({"note": tr("Met een rookstoot. Cue 7 komt vanzelf.", "With a smoke burst. Cue 7 follows by itself.")}),
    )?;
    smoke(6, json!({"burst": {"level": 80.0, "seconds": 2.0}}))?;

    dark()?;
    record(7, tr("Donker", "Dark"), 2.0, json!({"trigger": {"kind": "wait", "seconds": 1.5}}))?;

    // --- Ballade ---
    dark()?;
    sel(&SPOTS[2..4])?;
    set("dimmer", pct(90.0))?;
    look(4, 15, &[])?;
    sel(&SPOTS)?;
    for p in [WHITE, SINGER, NO_GOBO] {
        run(json!({"op": "apply_preset", "id": p}))?;
    }
    look(3, 30, &[BLUE])?;
    look(5, 35, &[AMBER])?;
    fx(&STRIPS, "flicker", &|e| e.bpm = 30.0)?;
    look(9, 15, &[BLUE])?;
    record(
        8,
        tr("Alleen de zanger", "Singer only"),
        6.0,
        json!({"scene": tr("Ballade", "Ballad"),
        "note": tr("De spots zijn in het donker al gedraaid: Move in Black.", "The spots have already turned in the dark: Move in Black.")}),
    )?;

    dark()?;
    look(4, 30, &[])?;
    look(2, 50, &[AMBER, BAND])?;
    look(3, 50, &[AMBER])?;
    look(5, 80, &[WHITE])?;
    image(&STRIPS, SUNSET, Motion::Still, None)?;
    look(8, 40, &[AMBER, FANNED, NO_GOBO])?;
    look(9, 60, &[AMBER])?;
    record(
        9,
        tr("Zon komt op", "Sunrise"),
        10.0,
        json!({"trigger": {"kind": "follow"}, "note": tr("Komt vanzelf na cue 8.", "Follows cue 8 by itself."),
        "times": {"color": {"fade": 4.0}}}),
    )?;

    // --- Lichtshow op tijdcode: elke 8 seconden een cue (16 tellen op 120 BPM) ---
    let at = |secs: u32| json!({"kind": "timecode", "at": format!("00:{:02}:{:02}:00", secs / 60, secs % 60)});
    dark()?;
    look(1, 0, &[FANNED, GOBO, BLUE])?;
    look(5, 100, &[WHITE])?;
    image(&STRIPS, TEXT, Motion::Still, None)?;
    look(8, 0, &[BLUE, FANNED, NO_GOBO])?;
    record(
        10,
        tr("Tekst", "Text"),
        1.0,
        json!({"scene": tr("Lichtshow op tijdcode", "Light show on timecode"), "trigger": at(0),
        "note": tr("Druk op Tijdcode en start de klok: cue 10 t/m 17 gaan vanzelf. Met GO kan ook.", "Press Timecode and start the clock: cues 10 to 17 run by themselves. GO works too.")}),
    )?;

    dark()?;
    look(1, 100, &[BLUE, FANNED, GOBO])?;
    look(5, 60, &[BLUE])?;
    fx(&SPOTS, "tilt_swing", &|e| (e.beats, e.spread) = (Some(8.0), 100.0))?;
    fx(&STRIPS, "pulse", &|e| (e.beats, e.order) = (Some(4.0), Order::InsideOut))?;
    look(8, 100, &[CYAN, FANNED, NO_GOBO])?;
    look(9, 50, &[BLUE])?;
    fx(&FLOOR, "tilt_swing", &|e| (e.beats, e.spread) = (Some(8.0), 100.0))?;
    record(11, tr("Waaier", "Fan-out"), 1.0, json!({"trigger": at(8)}))?;

    dark()?;
    look(1, 80, &[WHITE, DRUMMER, GOBO])?;
    look(2, 80, &[WHITE, BAND])?;
    look(3, 100, &[WHITE])?;
    look(5, 100, &[WHITE])?;
    look(8, 80, &[WHITE, FANNED, NO_GOBO])?;
    look(9, 100, &[WHITE])?;
    fx(&mix, "rainbow", &|e| (e.beats, e.order) = (Some(8.0), Order::LeftRight))?;
    record(12, tr("Regenboog", "Rainbow"), 1.0, json!({"trigger": at(16)}))?;

    dark()?;
    look(1, 100, &[PURPLE, AUDIENCE, GOBO])?;
    look(3, 100, &[])?;
    fx(&SPOTS, "eight", &beats(8.0))?;
    // Een stappen-chase over de pars: elke tel twee andere lampen.
    let steps = |list: &[u32]| -> Result<(), String> {
        fx(list, "steps", &|e| {
            e.beats = Some(1.0);
            if let Kind::Steps { mode, crossfade, .. } = &mut e.kind {
                (*mode, *crossfade) = (StepMode::Bounce, 30.0);
            }
        })?;
        let id = c.programmer().effects.last().map(|e| e.id).unwrap_or(0);
        for i in 0..4usize {
            for (n, par) in list.iter().enumerate() {
                let on = n % 4 == i;
                sel(&[*par])?;
                set("dimmer", if on { pct(100.0) } else { 0 })?;
                run(json!({"op": "apply_preset", "id": if n < 4 { CYAN } else { PURPLE }}))?;
            }
            run(json!({"op": "effect_add_step", "id": id}))?;
        }
        Ok(())
    };
    steps(&PARS)?;
    look(5, 50, &[PURPLE])?;
    fx(&STRIPS, "color_switch", &beats(2.0))?;
    look(8, 70, &[PURPLE, BAND, NO_GOBO])?;
    look(9, 100, &[CYAN])?;
    fx(&RING, "chase", &|e| (e.beats, e.groups) = (Some(2.0), 6))?;
    record(13, tr("Stappen", "Steps"), 0.5, json!({"trigger": at(24)}))?;

    dark()?;
    look(1, 100, &[RED, BAND, GOBO])?;
    look(2, 80, &[RED, FANNED])?;
    look(3, 80, &[RED])?;
    look(5, 100, &[WHITE])?;
    fx(&PARS, "flicker", &|_| ())?;
    image(&STRIPS, FIRE, Motion::Still, None)?;
    look(8, 90, &[RED, BAND, NO_GOBO])?;
    look(9, 80, &[RED])?;
    fx(&RING, "flicker", &|_| ())?;
    record(14, tr("Vuur", "Fire"), 1.0, json!({"trigger": at(32)}))?;

    dark()?;
    look(1, 100, &[WHITE, SINGER, NO_GOBO])?;
    look(2, 40, &[BLUE, BAND])?;
    look(5, 40, &[CYAN])?;
    fx(&STRIPS, "pulse", &|e| (e.beats, e.order) = (Some(8.0), Order::LeftRight))?;
    look(8, 50, &[CYAN, BAND, NO_GOBO])?;
    look(9, 40, &[BLUE])?;
    record(15, tr("Rust", "Calm"), 2.0, json!({"trigger": at(40)}))?;

    dark()?;
    look(1, 100, &[CYAN, FANNED, GOBO])?;
    look(2, 100, &[PURPLE, AUDIENCE])?;
    look(3, 100, &[WHITE])?;
    look(5, 100, &[WHITE])?;
    // Zonder wegzakken, want hierna moet het in één klap donker zijn.
    fx(&SPOTS, "circle", &|e| (e.beats, e.spread, e.fade) = (Some(4.0), 100.0, 0.0))?;
    fx(&WASHES, "hit", &|e| (e.beats, e.fade) = (Some(2.0), 0.0))?;
    fx(&PARS, "rainbow", &|e| (e.beats, e.fade) = (Some(4.0), 0.0))?;
    image(&STRIPS, TEXT, Motion::Still, None)?;
    tune(&|e| e.fade = 0.0)?;
    look(8, 100, &[WHITE, FANNED, NO_GOBO])?;
    look(9, 100, &[WHITE])?;
    look(10, 60, &[])?;
    fx(&FLOOR, "tilt_swing", &|e| (e.beats, e.fade) = (Some(4.0), 0.0))?;
    fx(&RING, "rainbow", &|e| (e.beats, e.fade) = (Some(4.0), 0.0))?;
    fx(&BLINDERS, "hit", &|e| (e.beats, e.fade) = (Some(4.0), 0.0))?;
    record(16, tr("Alles tegelijk", "Everything at once"), 0.5, json!({"trigger": at(48)}))?;

    dark()?;
    record(17, tr("Zwart", "Black"), 0.0, json!({"trigger": at(56)}))?;

    // --- Slot ---
    dark()?;
    look(4, 90, &[])?;
    look(1, 60, &[WHITE, BAND, NO_GOBO])?;
    look(2, 80, &[AMBER, BAND])?;
    look(3, 60, &[AMBER])?;
    look(5, 100, &[WHITE])?;
    image(&STRIPS, TEXT, Motion::Still, None)?;
    look(8, 60, &[AMBER, FANNED, NO_GOBO])?;
    look(9, 70, &[AMBER])?;
    record(18, tr("Applaus", "Applause"), 2.0, json!({"scene": tr("Slot", "Finish")}))?;

    dark()?;
    record(
        19,
        tr("Einde", "End"),
        4.0,
        json!({"note": tr("De haze-timer stopt hier.", "The haze timer stops here.")}),
    )?;
    smoke(19, json!({"timer_off": true}))?;

    // Lampen die uit staan alvast klaarzetten voor de volgende cue.
    run(json!({"op": "move_in_black", "on": true, "delay": 0.5, "fade": 1.5}))?;

    // --- Faders ---
    run(json!({"op": "reset"}))?;
    clear()?;
    let sub = |id: u32, name: &str| -> Result<(), String> {
        run(json!({"op": "store_sub", "id": id, "name": name, "merge": false}))?;
        clear()
    };
    look(4, 80, &[])?;
    sub(1, "Front")?;
    run(json!({"op": "sub_group", "id": 2, "group": 5, "name": tr("Ledwand", "LED wall")}))?;
    look(3, 100, &[WHITE])?;
    look(2, 100, &[WHITE, AUDIENCE, NO_GOBO])?;
    look(10, 100, &[])?;
    sub(3, "Blinder")?;
    run(json!({"op": "sub_list", "id": 4, "name": tr("Sfeer", "Mood")}))?;
    for (label, preset) in
        [("Warm", AMBER), (tr("Koud", "Cold"), BLUE), (tr("Paars", "Purple"), PURPLE)]
    {
        look(2, 80, &[preset, BAND, NO_GOBO])?;
        look(3, 80, &[preset])?;
        run(json!({"op": "sub_record", "id": 4, "label": label}))?;
        clear()?;
    }
    look(5, 100, &[WHITE])?;
    image(&STRIPS, TEXT, Motion::Still, None)?;
    sub(5, tr("Tekst op leds", "Text on LEDs"))?;
    look(1, 100, &[CYAN, AUDIENCE, GOBO])?;
    fx(&SPOTS, "pan_swing", &|e| (e.beats, e.spread) = (Some(8.0), 50.0))?;
    sub(6, tr("Spots zwaaien", "Spots swinging"))?;
    look(3, 100, &[RED])?;
    fx(&PARS, "hit", &beats(1.0))?;
    sub(7, tr("Klap op de maat", "Hit on the beat"))?;

    // --- Macro's ---
    let make = |id: u32, name: &str, steps: Json| {
        run(json!({"op": "macro_store", "id": id, "name": name, "steps": steps}))
    };
    make(
        1,
        "Blinder",
        json!([
            {"do": "sub", "id": 3, "level": 100, "fade": 0.2},
            {"wait": 1.5, "do": "sub", "id": 3, "level": 0, "fade": 1.5}]),
    )?;
    make(
        2,
        tr("Rook en zwaaien", "Smoke and swing"),
        json!([
            {"do": "smoke_burst"},
            {"wait": 1.0, "do": "sub", "id": 6, "level": 100, "fade": 1.0},
            {"wait": 8.0, "do": "sub", "id": 6, "level": 0, "fade": 3.0}]),
    )?;
    make(
        3,
        tr("Halve snelheid", "Half speed"),
        json!([
            {"do": "fx_speed", "speed": 0.5},
            {"wait": 8.0, "do": "fx_speed", "speed": 1.0}]),
    )?;
    make(
        4,
        tr("Pauze", "Interval"),
        json!([
            {"do": "goto", "cue": "19"},
            {"wait": 5.0, "do": "goto", "cue": "1"}]),
    )?;

    // Terug naar het begin, zonder selectie of programmer.
    run(json!({"op": "reset"}))?;
    clear()?;
    let show = c.core.lock().unwrap_or_else(|p| p.into_inner()).show.clone();
    Ok(show)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use sterklicht_show::library::Library;
    use sterklicht_show::{Attribute, Trigger};

    fn demo() -> Show {
        let lib = Library::bundled();
        build(&|k| lib.fixture(k)).unwrap()
    }

    #[test]
    fn demoshow_bouwt() {
        let show = demo();
        assert_eq!(show.name, "Demoshow");
        assert_eq!(show.patch.fixtures.len(), 6 + 6 + 8 + 6 + 1 + 8 + 8 + 12 + 4);
        assert_eq!(show.stage.places.len(), show.patch.fixtures.len());
        assert!(show.patch.fixtures.iter().all(|f| f.universe <= 3), "past in 3 universes");
        assert_eq!((show.stage.positions.len(), show.stage.decor.len()), (5, 8));
        assert_eq!((show.cues.cues.len(), show.submasters.list.len()), (19, 7));
        assert_eq!((show.media.len(), show.macros.list.len()), (3, 4));
        let timed =
            show.cues.cues.iter().filter(|c| matches!(c.trigger, Trigger::Timecode { .. })).count();
        assert_eq!(timed, 8);
        assert!(show.active_cue.is_none());
        // De show wordt bij elke GO bewaard: hij moet klein blijven.
        let text = show.to_json();
        assert!(text.len() < 1_000_000, "{} bytes", text.len());
        assert_eq!(Show::from_json(&text).unwrap(), show);
    }

    /// Elke cue geeft licht (behalve de donkere), en de ledwand toont zijn beeld.
    #[test]
    fn demoshow_speelt() {
        let c = ShowControl::new(demo(), None, 3);
        let lit = |number: &str| {
            c.apply(ShowCmd::Goto { number: number.into() }).unwrap();
            let mut core = c.core.lock().unwrap();
            // Eerst de effecten van de vorige cue laten wegzakken.
            for s in 25..30 {
                core.levels(Instant::now() + Duration::from_secs(s));
            }
            let l = core.levels(Instant::now() + Duration::from_secs(30));
            l.values().filter(|a| a.get(&Attribute::Dimmer).is_some_and(|v| *v > 0)).count()
        };
        for n in 1..=19 {
            let count = lit(&n.to_string());
            assert_eq!(count == 0, [7, 17, 19].contains(&n), "cue {n}: {count} lampen aan");
        }
        lit("10");
        let l = c.core.lock().unwrap().levels(Instant::now() + Duration::from_secs(32));
        let blue = Attribute::Blue.at_pixel(1);
        assert!(l[&51].contains_key(&blue), "de pixels krijgen het beeld");
    }

    #[test]
    fn spots_wijzen_naar_het_doel() {
        // Recht vooruit en 45 graden omlaag.
        let mid = pct(50.0);
        let (pan, tilt) = aim([5.0, 5.0, 4.0], [5.0, 1.0, 0.0], false, (540.0, 270.0));
        assert_eq!((pan, tilt), (mid, pct(50.0 + 45.0 / 270.0 * 100.0)));
        // Schuin naar achteren: pan blijft klein, tilt klapt om.
        let (pan, tilt) = aim([5.0, 5.0, 4.0], [6.0, 9.0, 0.0], false, (540.0, 270.0));
        assert!(pan.abs_diff(mid) < pct(5.0) && tilt < mid);
        // Op de vloer: recht omhoog is het midden, en pan draait andersom.
        assert_eq!(aim([5.0, 5.0, 0.0], [5.0, 5.0, 4.0], true, (540.0, 270.0)).1, mid);
        let (pan, tilt) = aim([5.0, 5.0, 0.0], [6.0, 1.0, 4.0], true, (540.0, 270.0));
        assert!(pan < mid && tilt > mid);
    }
}
