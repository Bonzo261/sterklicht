//! Import van profielen uit de Open Fixture Library (OFL).
//!
//! Op <https://open-fixture-library.org> kies je een armatuur en download je
//! hem als "Open Fixture Library JSON". Dat bestand lees je hier in. We
//! ondersteunen de gangbare onderdelen: kanalen, fijn-kanalen, modi, wielen
//! (kleur en gobo), benoemde bereiken, kanalen die van functie wisselen
//! (`switchChannels`) en matrix-armaturen (ledbars en pixelparren): elke pixel
//! krijgt zijn eigen kleur en plek.

use std::collections::HashMap;
use sterklicht_lang::tr;

use serde_json::Value;

use crate::fixture::{Attribute, Channel, FixtureType, Mode, Optics, Range, Zone, ZoneKind, FULL};

/// Lees een OFL-profiel. `fallback_key` wordt gebruikt als het bestand zelf
/// geen fabrikant/naam-sleutel heeft (bijv. de bestandsnaam).
pub fn parse(json: &str, fallback_key: &str) -> Result<FixtureType, String> {
    let v: Value = serde_json::from_str(json)
        .map_err(|e| tr!("geen geldig JSON-bestand: {e}" => "not a valid JSON file: {e}"))?;
    let name = v["name"]
        .as_str()
        .ok_or(tr(
            "dit is geen OFL-profiel (naam ontbreekt)",
            "this is not an OFL profile (name missing)",
        ))?
        .to_string();
    if !v["availableChannels"].is_object() && !v["templateChannels"].is_object() {
        return Err(tr(
            "dit is geen OFL-profiel (kanalen ontbreken)",
            "this is not an OFL profile (channels missing)",
        )
        .into());
    }
    let modes_json = v["modes"].as_array().ok_or(tr(
        "dit is geen OFL-profiel (modi ontbreken)",
        "this is not an OFL profile (modes missing)",
    ))?;
    let matrix = Matrix::of(&v);
    let all_channels = expand_channels(&v, &matrix);
    let channels = &all_channels;

    let manufacturer = v["manufacturerKey"]
        .as_str()
        .or_else(|| v["manufacturer"].as_str())
        .or_else(|| v["manufacturer"]["name"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| fallback_key.split('/').next().unwrap_or("").to_string());
    let manufacturer = pretty(&manufacturer);
    let key = match (v["manufacturerKey"].as_str(), v["fixtureKey"].as_str()) {
        (Some(m), Some(f)) => format!("{m}/{f}"),
        _ if !fallback_key.is_empty() => fallback_key.to_string(),
        _ => format!("ofl/{}", slug(&name)),
    };
    let categories: Vec<String> = v["categories"]
        .as_array()
        .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let wheels = v["wheels"].as_object();
    let smoke = categories.iter().any(|c: &String| c == "Smoke" || c == "Hazer");

    // Fijn-kanaal-namen verwijzen naar hun hoofdkanaal.
    let mut fine_of: HashMap<&str, (&str, usize)> = HashMap::new();
    for (ch_name, ch) in channels {
        if let Some(aliases) = ch["fineChannelAliases"].as_array() {
            for (i, a) in aliases.iter().enumerate() {
                if let Some(a) = a.as_str() {
                    fine_of.insert(a, (ch_name.as_str(), i + 1));
                }
            }
        }
    }
    // Een wisselkanaal kan ook naar een fijn-kanaal wijzen.
    for ch in channels.values() {
        for cap in capabilities(ch) {
            for (alias, target) in cap["switchChannels"].as_object().into_iter().flatten() {
                let to = target.as_str().and_then(|t| fine_of.get(t).copied());
                if let (Some(to), false) = (to, channels.contains_key(alias)) {
                    fine_of.entry(alias.as_str()).or_insert(to);
                }
            }
        }
    }

    // Breedte in mm; de plek van de pixels volgt daaruit.
    let width_cm = v["physical"]["dimensions"][0]
        .as_f64()
        .map_or(0, |w| (w / 10.0).round().clamp(0.0, 10_000.0) as u16);

    let mut modes = Vec::new();
    for m in modes_json {
        let mode_name = m["name"].as_str().unwrap_or("Modus").to_string();
        let mut out: Vec<Channel> = Vec::new();
        let names = matrix.mode_channels(m);
        let pixels = Pixels::of(&names, &matrix, &v, &|n| {
            channels.get(n).map(|ch| attribute_of(n, ch, wheels, smoke))
        });
        for entry in &names {
            let Some(ch_name) = entry.as_deref() else {
                // `null` = ongebruikt kanaal.
                out.push(Channel {
                    name: "Ongebruikt".into(),
                    attribute: Attribute::Other(format!("Ongebruikt {}", out.len() + 1)),
                    fine: false,
                    default: 0,
                    ranges: Vec::new(),
                    start: 0,
                });
                continue;
            };
            if let Some((parent, level)) = fine_of.get(ch_name) {
                let parent_attr = out
                    .iter()
                    .find(|c| c.name == *parent && !c.fine)
                    .map(|c| c.attribute.clone())
                    .unwrap_or_else(|| attribute_of(parent, &channels[*parent], wheels, smoke));
                let attribute =
                    if *level == 1 { parent_attr } else { Attribute::Other(ch_name.into()) };
                out.push(Channel {
                    name: ch_name.into(),
                    attribute,
                    fine: *level == 1,
                    default: 0,
                    ranges: Vec::new(),
                    start: 0,
                });
                continue;
            }
            let Some(ch) = channels.get(ch_name) else {
                return Err(tr!(
                    "modus \"{mode_name}\" gebruikt onbekend kanaal \"{ch_name}\"" => "mode \"{mode_name}\" uses unknown channel \"{ch_name}\""
                ));
            };
            let mut attribute = attribute_of(ch_name, ch, wheels, smoke);
            if let (Some(n), true) = (pixels.number.get(ch_name), attribute.per_pixel()) {
                attribute = attribute.at_pixel(*n);
            }
            // Twee rookkanalen (bijv. aan/uit en hoeveelheid) mogen allebei
            // rook zijn: ze krijgen dezelfde waarde.
            if attribute != Attribute::Fog
                && out.iter().any(|c| c.attribute == attribute && !c.fine)
            {
                attribute = Attribute::Other(ch_name.into());
            }
            let bits = resolution(ch);
            let default = default_value(ch, &attribute, bits);
            let ranges = ranges(ch, wheels, ch_name, bits);
            let start = if attribute == Attribute::Fog { fog_start(ch) } else { 0 };
            out.push(Channel {
                name: ch_name.into(),
                attribute,
                fine: false,
                default,
                ranges,
                start,
            });
        }
        // Het fijn-kanaal neemt het attribuut van zijn hoofdkanaal over, ook als
        // dat hoofdkanaal later in de lijst staat.
        let coarse: Vec<(String, Attribute)> =
            out.iter().filter(|c| !c.fine).map(|c| (c.name.clone(), c.attribute.clone())).collect();
        for c in out.iter_mut().filter(|c| c.fine) {
            if let Some((parent, _)) = fine_of.get(c.name.as_str()) {
                if let Some((_, a)) = coarse.iter().find(|(n, _)| n == parent) {
                    c.attribute = a.clone();
                }
            }
        }
        let mut mode = Mode::new(mode_name, out);
        if mode.pixel_count() > 0 {
            mode.width_cm = width_cm;
            if mode.pixel_count() as usize == pixels.cells.len() {
                mode.cells = pixels.cells;
            }
        }
        modes.push(mode);
    }
    if modes.is_empty() {
        return Err(tr("het profiel heeft geen modi", "the profile has no modes").into());
    }
    let optics = optics(&v, channels, wheels, smoke);
    Ok(FixtureType { key, manufacturer, name, categories, modes, optics })
}

/// "530deg" → 530, "59.8deg" → 60; iets anders (percentages, "wide") → None.
fn degrees(v: &Value) -> Option<u16> {
    let n: f64 = v.as_str()?.strip_suffix("deg")?.trim().parse().ok()?;
    Some(n.abs().round().min(3600.0) as u16)
}

/// Pan-, tilt- en bundelhoeken, en wat de shutter en de goborotatie waar doen.
fn optics(
    v: &Value,
    channels: &serde_json::Map<String, Value>,
    wheels: Option<&serde_json::Map<String, Value>>,
    smoke: bool,
) -> Optics {
    let mut o = Optics::default();
    let lens = &v["physical"]["lens"]["degreesMinMax"];
    if let (Some(a), Some(b)) = (lens[0].as_f64(), lens[1].as_f64()) {
        o.beam = [a, b].map(|x| x.round().clamp(0.0, 180.0) as u16);
    }
    for (name, ch) in channels {
        let attr = attribute_of(name, ch, wheels, smoke);
        let bits = resolution(ch);
        // Bij meer kanalen met dezelfde functie telt het eerste.
        let (shutter, rotation) = (o.shutter.is_empty(), o.gobo_rotation.is_empty());
        for cap in capabilities(ch) {
            let (start, end) = (&cap["angleStart"], &cap["angleEnd"]);
            // Hele kanaal (geen dmxRange) of een stuk ervan.
            let (from, to) = match (cap["dmxRange"][0].as_u64(), cap["dmxRange"][1].as_u64()) {
                (Some(a), Some(b)) => (to8(a, bits), to8(b, bits)),
                _ => (0, 255),
            };
            let speed = cap["speed"].as_str().or(cap["speedStart"].as_str()).unwrap_or("");
            match (&attr, cap["type"].as_str().unwrap_or("")) {
                (Attribute::Pan, "Pan") | (Attribute::Tilt, "Tilt") => {
                    if let (Some(a), Some(b)) = (degrees(start), degrees(end)) {
                        let old = if attr == Attribute::Pan { &mut o.pan } else { &mut o.tilt };
                        *old = (*old).max(a.abs_diff(b));
                    }
                }
                (Attribute::Zoom, "Zoom") => {
                    let angle = |x: &Value| match x.as_str() {
                        Some("narrow") => Some(o.beam[0]),
                        Some("wide") => Some(o.beam[1]),
                        _ => degrees(x),
                    };
                    if let (Some(a), Some(b)) = (angle(start), angle(end)) {
                        // "0 tot 360 graden" is de stand van de zoomring, geen bundel.
                        if a != b && a.max(b) <= 180 {
                            o.zoom = [a, b];
                        }
                    }
                }
                (Attribute::Shutter, "ShutterStrobe") if shutter => {
                    let what = match cap["shutterEffect"].as_str().unwrap_or("") {
                        "Open" => ZoneKind::Open,
                        "Closed" => ZoneKind::Closed,
                        _ => ZoneKind::Strobe,
                    };
                    o.shutter.push(Zone { from, to, what });
                }
                (Attribute::GoboRotation, "WheelRotation" | "WheelSlotRotation") if rotation => {
                    let what = if start.is_string() || cap["angle"].is_string() {
                        ZoneKind::Index
                    } else if speed.contains("CCW") {
                        ZoneKind::Ccw
                    } else if speed.contains("CW") {
                        ZoneKind::Cw
                    } else {
                        ZoneKind::Stop
                    };
                    o.gobo_rotation.push(Zone { from, to, what });
                }
                _ => {}
            }
        }
    }
    o
}

/// Welke kanalen van een modus bij welke pixel horen, en waar die pixel zit.
#[derive(Default)]
struct Pixels {
    /// Kanaalnaam → pixelnummer (vanaf 1).
    number: HashMap<String, u16>,
    /// Per pixel (kolom, rij) in tienden van een pixel; leeg = op een rij.
    cells: Vec<[u16; 2]>,
}

impl Pixels {
    fn of(
        names: &[Option<String>],
        matrix: &Matrix,
        v: &Value,
        attribute: &dyn Fn(&str) -> Option<Attribute>,
    ) -> Pixels {
        let used: Vec<&str> = names.iter().flatten().map(String::as_str).collect();
        let colors = |n: &str| attribute(n).filter(Attribute::per_pixel).map(|a| a.base().clone());
        // Matrix: de naam van elk kanaal komt uit een sjabloon met de pixelsleutel.
        let mut key_of: HashMap<String, &str> = HashMap::new();
        for t in v["templateChannels"].as_object().into_iter().flat_map(|t| t.keys()) {
            for k in matrix.pixels.iter().map(|(k, _)| k).chain(&matrix.groups) {
                key_of.insert(t.replace("$pixelKey", k), k);
            }
        }
        let keys: Vec<&str> = used
            .iter()
            .filter(|n| colors(n).is_some())
            .filter_map(|n| key_of.get(*n).copied())
            .collect();
        let mut order: Vec<(&str, [u16; 2])> = matrix
            .pixels
            .iter()
            .filter(|(k, _)| keys.contains(&k.as_str()))
            .map(|(k, p)| (k.as_str(), [p[0] as u16 * 10, (p[1] + p[2]) as u16 * 10]))
            .collect();
        if order.is_empty() {
            // Alleen groepen van pixels (minder kanalen): elke groep telt als pixel.
            for (i, g) in matrix.groups.iter().filter(|g| keys.contains(&g.as_str())).enumerate() {
                let cell = matrix.centre(&v["matrix"]["pixelGroups"][g.as_str()]);
                order.push((g, cell.unwrap_or([i as u16 * 10, 0])));
            }
            order.sort_by_key(|(_, c)| (c[1], c[0]));
        }
        if order.len() > 1 {
            let mut out = Pixels::default();
            for (i, (k, cell)) in order.iter().enumerate() {
                out.cells.push(*cell);
                for n in used.iter().filter(|n| key_of.get(**n) == Some(k)) {
                    out.number.insert(n.to_string(), i as u16 + 1);
                }
            }
            return out;
        }
        // Zonder matrix: kanalen als "Red 1", "Green 1", "Blue 1", "Red 2", …
        let mut found: std::collections::BTreeMap<u16, Vec<(&str, Attribute)>> = Default::default();
        for n in &used {
            let digits = n.trim_end_matches(|c: char| c.is_ascii_digit());
            if let (Ok(i), Some(a)) = (n[digits.len()..].parse::<u16>(), colors(n)) {
                found.entry(i).or_default().push((n, a));
            }
        }
        found.retain(|_, l| {
            let has = |a: Attribute| l.iter().any(|(_, x)| *x == a);
            has(Attribute::Red) && has(Attribute::Green) && has(Attribute::Blue)
        });
        let mut out = Pixels::default();
        if found.len() > 1 {
            for (i, list) in found.values().enumerate() {
                for (n, _) in list {
                    out.number.insert(n.to_string(), i as u16 + 1);
                }
            }
        }
        out
    }
}

/// De pixels van een matrix-armatuur (LED-bar, pixelpar): sleutel en plek (x, y, z).
#[derive(Default)]
struct Matrix {
    pixels: Vec<(String, [usize; 3])>,
    groups: Vec<String>,
}

impl Matrix {
    fn of(v: &Value) -> Self {
        let m = &v["matrix"];
        let mut pixels = Vec::new();
        if let Some(zs) = m["pixelKeys"].as_array() {
            // pixelKeys is [z][y][x].
            for (z, ys) in zs.iter().enumerate() {
                for (y, xs) in ys.as_array().into_iter().flatten().enumerate() {
                    for (x, k) in xs.as_array().into_iter().flatten().enumerate() {
                        if let Some(k) = k.as_str() {
                            pixels.push((k.to_string(), [x, y, z]));
                        }
                    }
                }
            }
        } else if let Some(c) = m["pixelCount"].as_array() {
            let n = |i: usize| c.get(i).and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
            let (nx, ny, nz) = (n(0), n(1), n(2));
            let dims = [nx, ny, nz].iter().filter(|&&d| d > 1).count();
            for z in 0..nz {
                for y in 0..ny {
                    for x in 0..nx {
                        let key = match dims {
                            0 | 1 => (x.max(y).max(z) + 1).to_string(),
                            2 if nz == 1 => format!("({}, {})", x + 1, y + 1),
                            _ => format!("({}, {}, {})", x + 1, y + 1, z + 1),
                        };
                        pixels.push((key, [x, y, z]));
                    }
                }
            }
        }
        let groups =
            m["pixelGroups"].as_object().map(|g| g.keys().cloned().collect()).unwrap_or_default();
        Self { pixels, groups }
    }

    /// Het midden van een pixelgroep die als lijst van pixels is beschreven.
    fn centre(&self, group: &Value) -> Option<[u16; 2]> {
        let keys: Vec<&str> = group.as_array()?.iter().filter_map(Value::as_str).collect();
        let cells: Vec<_> = self
            .pixels
            .iter()
            .filter(|(k, _)| keys.contains(&k.as_str()))
            .map(|(_, p)| p)
            .collect();
        let mean = |k: usize| cells.iter().map(|p| p[k] * 10).sum::<usize>() / cells.len();
        (!cells.is_empty()).then(|| [mean(0) as u16, (mean(1) + mean(2)) as u16])
    }

    /// Pixelsleutels in de volgorde van `repeatFor`.
    fn order(&self, repeat: &Value) -> Vec<String> {
        if let Some(list) = repeat.as_array() {
            return list.iter().filter_map(|k| k.as_str().map(str::to_string)).collect();
        }
        let r = repeat.as_str().unwrap_or("eachPixelABC");
        if r == "eachPixelGroup" {
            return self.groups.clone();
        }
        let mut px = self.pixels.clone();
        if let Some(axes) = r.strip_prefix("eachPixel").filter(|a| a.len() == 3 && *a != "ABC") {
            // "XYZ": X loopt het snelst, dan Y, dan Z.
            let idx: Vec<usize> = axes
                .chars()
                .map(|c| match c {
                    'X' => 0,
                    'Y' => 1,
                    _ => 2,
                })
                .collect();
            px.sort_by_key(|(_, p)| (p[idx[2]], p[idx[1]], p[idx[0]]));
        } else {
            px.sort_by_key(|a| natural(&a.0));
        }
        px.into_iter().map(|(k, _)| k).collect()
    }

    /// De kanalen van een modus, met matrix-blokken uitgeschreven. `None` = ongebruikt.
    fn mode_channels(&self, mode: &Value) -> Vec<Option<String>> {
        let mut out = Vec::new();
        for entry in mode["channels"].as_array().into_iter().flatten() {
            if entry["insert"] == "matrixChannels" {
                let keys = self.order(&entry["repeatFor"]);
                let templates: Vec<Option<&str>> = entry["templateChannels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(Value::as_str)
                    .collect();
                let fill = |t: Option<&str>, k: &str| t.map(|t| t.replace("$pixelKey", k));
                if entry["channelOrder"] == "perChannel" {
                    for t in &templates {
                        out.extend(keys.iter().map(|k| fill(*t, k)));
                    }
                } else {
                    for k in &keys {
                        out.extend(templates.iter().map(|t| fill(*t, k)));
                    }
                }
            } else {
                out.push(entry.as_str().map(str::to_string));
            }
        }
        out
    }
}

/// "12" → (0, 12, ""), "Master" → (1, 0, "master"): getallen eerst en op volgorde.
fn natural(k: &str) -> (u8, u64, String) {
    match k.parse::<u64>() {
        Ok(n) => (0, n, String::new()),
        Err(_) => (1, 0, k.to_lowercase()),
    }
}

/// Alle kanalen op naam: de gewone, de uitgeschreven matrix-kanalen per pixel
/// en pixelgroep, en "switchChannels" (een kanaal dat van functie wisselt) als
/// kopie van het kanaal dat het standaard is.
fn expand_channels(v: &Value, matrix: &Matrix) -> serde_json::Map<String, Value> {
    let mut all = v["availableChannels"].as_object().cloned().unwrap_or_default();
    if let Some(templates) = v["templateChannels"].as_object() {
        let keys = matrix.pixels.iter().map(|(k, _)| k).chain(matrix.groups.iter());
        for key in keys {
            for (t_name, t) in templates {
                let fill = |s: &str| s.replace("$pixelKey", key);
                let ch: Value = serde_json::from_str(&fill(&t.to_string())).unwrap_or(Value::Null);
                all.entry(fill(t_name)).or_insert(ch);
            }
        }
    }
    let mut switched = Vec::new();
    for ch in all.values() {
        for cap in capabilities(ch) {
            for (alias, target) in cap["switchChannels"].as_object().into_iter().flatten() {
                if let Some(t) = target.as_str().and_then(|t| all.get(t)) {
                    switched.push((alias.clone(), t.clone()));
                }
            }
        }
    }
    for (alias, ch) in switched {
        all.entry(alias).or_insert(ch);
    }
    all
}

/// "american-dj" → "American Dj"; een lege of "ofl"-sleutel wordt "Onbekend".
fn pretty(key: &str) -> String {
    if key.is_empty() || key == "ofl" {
        return "Onbekend".into();
    }
    if key.chars().any(|c| c.is_uppercase() || c == ' ') {
        return key.to_string();
    }
    key.split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn slug(s: &str) -> String {
    s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

fn capabilities(ch: &Value) -> Vec<&Value> {
    if let Some(list) = ch["capabilities"].as_array() {
        list.iter().collect()
    } else if ch["capability"].is_object() {
        vec![&ch["capability"]]
    } else {
        Vec::new()
    }
}

fn wheel_name<'a>(cap: &'a Value, ch_name: &'a str) -> &'a str {
    cap["wheel"].as_str().unwrap_or(ch_name)
}

/// Waar de rook begint: na de bereiken die niets doen of "uit" zijn.
fn fog_start(ch: &Value) -> u8 {
    let mut start = 0u32;
    for cap in capabilities(ch) {
        let off = cap["type"] == "NoFunction"
            || cap["fogOutput"] == "off"
            || cap["comment"].as_str().is_some_and(|c| c.to_lowercase().contains("off"));
        let Some(r) = cap["dmxRange"].as_array() else { break };
        if !off {
            break;
        }
        start = r.get(1).and_then(Value::as_u64).map_or(start, |e| e as u32 + 1);
    }
    start.min(255) as u8
}

fn attribute_of(
    ch_name: &str,
    ch: &Value,
    wheels: Option<&serde_json::Map<String, Value>>,
    smoke: bool,
) -> Attribute {
    let lower = ch_name.to_lowercase();
    if smoke && ["fan", "blower", "lüfter", "ventil"].iter().any(|w| lower.contains(w)) {
        return Attribute::Fan;
    }
    let caps = capabilities(ch);
    let main = caps
        .iter()
        .find(|c| c["type"] != "NoFunction" && c["type"] != "Maintenance")
        .or(caps.first());
    let Some(cap) = main else { return Attribute::Other(ch_name.into()) };
    let other = || Attribute::Other(ch_name.into());
    match cap["type"].as_str().unwrap_or("") {
        "Intensity" => Attribute::Dimmer,
        "ColorIntensity" => match cap["color"].as_str().unwrap_or("") {
            "Red" => Attribute::Red,
            "Green" => Attribute::Green,
            "Blue" => Attribute::Blue,
            "White" => Attribute::White,
            "Amber" => Attribute::Amber,
            "UV" => Attribute::Uv,
            "Cyan" => Attribute::Cyan,
            "Magenta" => Attribute::Magenta,
            "Yellow" => Attribute::Yellow,
            _ => other(),
        },
        "Pan" => Attribute::Pan,
        "Tilt" => Attribute::Tilt,
        "WheelSlot" | "WheelShake" => {
            let w = wheel_name(cap, ch_name);
            match wheel_kind(w, wheels) {
                WheelKind::Gobo => Attribute::Gobo,
                WheelKind::Color => Attribute::ColorWheel,
                WheelKind::Other => other(),
            }
        }
        "WheelRotation" | "WheelSlotRotation" => {
            match wheel_kind(wheel_name(cap, ch_name), wheels) {
                WheelKind::Gobo => Attribute::GoboRotation,
                _ => other(),
            }
        }
        "ShutterStrobe" => Attribute::Shutter,
        "Zoom" => Attribute::Zoom,
        "Focus" => Attribute::Focus,
        "Iris" => Attribute::Iris,
        "Prism" => Attribute::Prism,
        "PanTiltSpeed" => Attribute::Speed,
        "Fog" | "FogOutput" => Attribute::Fog,
        _ => other(),
    }
}

enum WheelKind {
    Gobo,
    Color,
    Other,
}

fn wheel_kind(name: &str, wheels: Option<&serde_json::Map<String, Value>>) -> WheelKind {
    let n = name.to_lowercase();
    if n.contains("gobo") {
        return WheelKind::Gobo;
    }
    if n.contains("color") || n.contains("colour") {
        return WheelKind::Color;
    }
    let slots = wheels.and_then(|w| w.get(name)).and_then(|w| w["slots"].as_array());
    if let Some(slots) = slots {
        if slots.iter().any(|s| s["type"] == "Gobo") {
            return WheelKind::Gobo;
        }
        if slots.iter().any(|s| s["type"] == "Color") {
            return WheelKind::Color;
        }
    }
    WheelKind::Other
}

/// Resolutie van getallen in dit kanaal (8, 16 of 24 bits).
fn resolution(ch: &Value) -> u32 {
    match ch["dmxValueResolution"].as_str() {
        Some("8bit") => 8,
        Some("16bit") => 16,
        Some("24bit") => 24,
        _ => 8 * (1 + ch["fineChannelAliases"].as_array().map_or(0, |a| a.len() as u32)),
    }
}

/// Zet een DMX-getal in de resolutie van het kanaal om naar 16 bits.
fn to16(v: u64, bits: u32) -> u16 {
    match bits {
        8 => (v.min(255) as u16) * 257,
        16 => v.min(65535) as u16,
        _ => (v >> (bits - 16)).min(65535) as u16,
    }
}

fn to8(v: u64, bits: u32) -> u8 {
    (to16(v, bits) >> 8) as u8
}

fn default_value(ch: &Value, attr: &Attribute, bits: u32) -> u16 {
    // Kleurmenging staat standaard vol (wit), zodat "@ vol" altijd licht geeft.
    if attr.is_color_mix() {
        return FULL;
    }
    match &ch["defaultValue"] {
        Value::Number(n) => return to16(n.as_u64().unwrap_or(0), bits),
        Value::String(s) => {
            if let Ok(p) = s.trim_end_matches('%').trim().parse::<f64>() {
                return (p.clamp(0.0, 100.0) / 100.0 * FULL as f64).round() as u16;
            }
        }
        _ => {}
    }
    match attr {
        Attribute::Pan | Attribute::Tilt => 32768,
        Attribute::Shutter => capabilities(ch)
            .iter()
            .find(|c| c["shutterEffect"] == "Open")
            .and_then(|c| c["dmxRange"][0].as_u64())
            .map_or(0, |v| to16(v, bits)),
        _ => 0,
    }
}

fn ranges(
    ch: &Value,
    wheels: Option<&serde_json::Map<String, Value>>,
    ch_name: &str,
    bits: u32,
) -> Vec<Range> {
    let caps = capabilities(ch);
    if caps.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for cap in caps {
        let (Some(a), Some(b)) = (cap["dmxRange"][0].as_u64(), cap["dmxRange"][1].as_u64()) else {
            continue;
        };
        let name = match preset_name(cap, wheels, ch_name) {
            Some(n) => n,
            None => continue,
        };
        let color = range_color(cap, wheels, ch_name);
        out.push(Range { name, value: to8((a + b) / 2, bits), color });
    }
    unique_names(&mut out);
    out
}

/// Geeft elke stand een eigen naam.
pub(crate) fn unique_names(out: &mut Vec<Range>) {
    // Alleen het eerste "Open" bewaren; andere dubbele namen nummeren: "Strobe", "Strobe 2", ...
    let mut seen_open = false;
    out.retain(|p| p.name != "Open" || !std::mem::replace(&mut seen_open, true));
    let names: Vec<String> = out.iter().map(|p| p.name.clone()).collect();
    for (i, p) in out.iter_mut().enumerate() {
        let n = names[..i].iter().filter(|x| **x == names[i]).count();
        if n > 0 && names[i] != "Open" {
            p.name = format!("{} {}", names[i], n + 1);
        }
    }
}

/// De echte kleur van een stand, als het profiel die kent: een kleurvak van een wiel
/// ("colors" bij het vak), een open vak (wit) of een kleurpreset met "colors".
fn range_color(
    cap: &Value,
    wheels: Option<&serde_json::Map<String, Value>>,
    ch_name: &str,
) -> Option<String> {
    let first = |v: &Value| {
        v["colors"].as_array().and_then(|c| c.first()).and_then(|c| c.as_str()).and_then(hex_color)
    };
    match cap["type"].as_str().unwrap_or("") {
        "WheelSlot" => {
            let wheel = wheel_name(cap, ch_name);
            if !matches!(wheel_kind(wheel, wheels), WheelKind::Color) {
                return None;
            }
            let n = cap["slotNumber"].as_f64().unwrap_or(0.0);
            if n < 1.0 || n.fract() != 0.0 {
                return None;
            }
            let slot =
                wheels.and_then(|w| w.get(wheel))?["slots"].as_array()?.get(n as usize - 1)?;
            if slot["type"] == "Open" {
                return Some("#ffffff".into());
            }
            first(slot)
        }
        "ColorPreset" => first(cap),
        _ => None,
    }
}

/// "#FF8000" of "#f80" → "#ff8000"; iets anders → None.
fn hex_color(s: &str) -> Option<String> {
    let h = s.strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(format!("#{}", h.to_lowercase())),
        3 => Some(h.chars().flat_map(|c| [c, c]).fold("#".to_string(), |mut s, c| {
            s.push(c.to_ascii_lowercase());
            s
        })),
        _ => None,
    }
}

fn preset_name(
    cap: &Value,
    wheels: Option<&serde_json::Map<String, Value>>,
    ch_name: &str,
) -> Option<String> {
    let comment = cap["comment"].as_str().filter(|c| !c.is_empty());
    let t = cap["type"].as_str().unwrap_or("");
    let name = match t {
        "NoFunction" => return None,
        "WheelSlot" => {
            let wheel = wheel_name(cap, ch_name);
            let n = cap["slotNumber"].as_f64().unwrap_or(0.0);
            let slot =
                wheels.and_then(|w| w.get(wheel)).and_then(|w| w["slots"].as_array()).and_then(
                    |s| if n >= 1.0 && n.fract() == 0.0 { s.get(n as usize - 1) } else { None },
                );
            match slot {
                Some(s) if s["type"] == "Open" => "Open".to_string(),
                Some(s) => s["name"]
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| s["colors"].as_array().map(|_| tr!("Kleur {n}" => "Colour {n}")))
                    .unwrap_or_else(|| {
                        format!(
                            "{} {n}",
                            if s["type"] == "Gobo" { "Gobo" } else { tr("Positie", "Position") }
                        )
                    }),
                None if n.fract() != 0.0 => return None, // tussen twee slots in
                None => comment.map(str::to_string).unwrap_or_else(|| format!("Slot {n}")),
            }
        }
        "ShutterStrobe" => match cap["shutterEffect"].as_str().unwrap_or("") {
            "Open" => "Open".into(),
            "Closed" => tr("Dicht", "Closed").into(),
            "Strobe" if cap["randomTiming"] == true => {
                tr("Strobe willekeurig", "Random strobe").into()
            }
            "Strobe" => "Strobe".into(),
            "Pulse" => tr("Puls", "Pulse").into(),
            "RampUp" => tr("Oplopend", "Ramp up").into(),
            "RampDown" => tr("Aflopend", "Ramp down").into(),
            "Lightning" => tr("Bliksem", "Lightning").into(),
            other => other.to_string(),
        },
        _ => comment.map(str::to_string).unwrap_or_else(|| {
            match t {
                "WheelRotation" | "WheelSlotRotation" => tr("Draaien", "Rotation"),
                "WheelShake" => tr("Schudden", "Shake"),
                "Effect" => "Effect",
                "EffectSpeed" => tr("Effectsnelheid", "Effect speed"),
                "Maintenance" => tr("Onderhoud", "Maintenance"),
                "Prism" => tr("Prisma", "Prism"),
                "ColorPreset" => tr("Kleur", "Colour"),
                other => other,
            }
            .to_string()
        }),
    };
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVING_HEAD: &str = r#"{
      "name": "LED TMH-7",
      "categories": ["Moving Head", "Color Changer"],
      "availableChannels": {
        "Pan": {"fineChannelAliases": ["Pan fine"], "dmxValueResolution": "8bit", "defaultValue": 128,
                "capability": {"type": "Pan", "angleStart": "0deg", "angleEnd": "540deg"}},
        "Tilt": {"fineChannelAliases": ["Tilt fine"], "capability": {"type": "Tilt"}},
        "Red": {"capability": {"type": "ColorIntensity", "color": "Red"}},
        "Shutter": {"capabilities": [
          {"dmxRange": [0, 10], "type": "ShutterStrobe", "shutterEffect": "Closed"},
          {"dmxRange": [11, 20], "type": "NoFunction"},
          {"dmxRange": [21, 200], "type": "ShutterStrobe", "shutterEffect": "Strobe"},
          {"dmxRange": [201, 255], "type": "ShutterStrobe", "shutterEffect": "Open"}
        ]},
        "Gobo Wheel": {"capabilities": [
          {"dmxRange": [0, 7], "type": "WheelSlot", "slotNumber": 1},
          {"dmxRange": [8, 15], "type": "WheelSlot", "slotNumber": 2},
          {"dmxRange": [16, 23], "type": "WheelSlot", "slotNumber": 1.5}
        ]},
        "Dimmer": {"capability": {"type": "Intensity"}},
        "Macro": {"capabilities": [
          {"dmxRange": [0, 127], "type": "Effect", "comment": "Uit"},
          {"dmxRange": [128, 255], "type": "Effect", "comment": "Auto"}
        ]}
      },
      "wheels": {"Gobo Wheel": {"slots": [{"type": "Open"}, {"type": "Gobo", "name": "Ster"}]}},
      "modes": [
        {"name": "8-channel", "channels": ["Pan", "Tilt", "Red", "Shutter", "Gobo Wheel", "Dimmer", "Macro", null]},
        {"name": "10-channel", "channels": ["Pan", "Pan fine", "Tilt", "Tilt fine", "Red", "Shutter", "Gobo Wheel", "Dimmer", "Macro", null]}
      ]
    }"#;

    #[test]
    fn leest_een_moving_head() {
        let t = parse(MOVING_HEAD, "eurolite/led-tmh-7").unwrap();
        assert_eq!(t.key, "eurolite/led-tmh-7");
        assert_eq!(t.manufacturer, "Eurolite");
        assert!(t.is_moving_head());
        let m = t.mode("10-channel").unwrap();
        assert_eq!(m.footprint(), 10);
        let a: Vec<_> = m.channels.iter().map(|c| (c.attribute.key(), c.fine)).collect();
        assert_eq!(a[0], ("pan".into(), false));
        assert_eq!(a[1], ("pan".into(), true));
        assert_eq!(a[3], ("tilt".into(), true));
        assert_eq!(a[6], ("gobo".into(), false));
        assert_eq!(a[7], ("dimmer".into(), false));
        assert_eq!(a[8], ("other:Macro".into(), false));
        assert!(m.is_16bit(&Attribute::Pan));
        // Standaardwaarden.
        assert_eq!(m.default_of(&Attribute::Pan), 128 * 257);
        assert_eq!(t.optics.pan, 540);
        assert!(t.optics.shutter.iter().any(|z| z.what == ZoneKind::Open));
        assert_eq!(m.default_of(&Attribute::Tilt), 32768);
        assert_eq!(m.default_of(&Attribute::Red), FULL);
        assert_eq!(m.default_of(&Attribute::Shutter), 201 * 257);
        assert_eq!(m.default_of(&Attribute::Dimmer), 0);
    }

    #[test]
    fn benoemde_bereiken() {
        let t = parse(MOVING_HEAD, "x/y").unwrap();
        let m = &t.modes[0];
        let gobo: Vec<_> = m.ranges_of(&Attribute::Gobo).iter().map(|p| p.name.as_str()).collect();
        assert_eq!(gobo, ["Open", "Ster"]);
        let shutter: Vec<_> =
            m.ranges_of(&Attribute::Shutter).iter().map(|p| (p.name.as_str(), p.value)).collect();
        assert_eq!(shutter, [("Dicht", 5), ("Strobe", 110), ("Open", 228)]);
        let macro_ = m.ranges_of(&Attribute::Other("Macro".into()));
        assert_eq!(macro_[1].name, "Auto");
    }

    #[test]
    fn kleurenwiel_kent_de_echte_kleuren() {
        let json = r##"{"name":"Spot","availableChannels":{
          "Color Wheel":{"capabilities":[
            {"dmxRange":[0,9],"type":"WheelSlot","slotNumber":1},
            {"dmxRange":[10,19],"type":"WheelSlot","slotNumber":2},
            {"dmxRange":[20,29],"type":"WheelSlot","slotNumber":2.5},
            {"dmxRange":[30,39],"type":"WheelSlot","slotNumber":3},
            {"dmxRange":[40,255],"type":"WheelRotation","speedStart":"slow CW","speedEnd":"fast CW"}]},
          "Macro":{"capabilities":[
            {"dmxRange":[0,127],"type":"ColorPreset","colors":["#F80"],"comment":"Oranje"},
            {"dmxRange":[128,255],"type":"ColorPreset","comment":"Willekeurig"}]}},
          "wheels":{"Color Wheel":{"slots":[{"type":"Open"},{"type":"Color","name":"Red","colors":["#FF0000"]},
            {"type":"Color","name":"Congo"}]}},
          "modes":[{"name":"2ch","channels":["Color Wheel","Macro"]}]}"##;
        let t = parse(json, "x/spot").unwrap();
        let m = &t.modes[0];
        let wheel: Vec<_> = m
            .ranges_of(&Attribute::ColorWheel)
            .iter()
            .map(|r| (r.name.as_str(), r.color.as_deref()))
            .collect();
        assert_eq!(
            wheel,
            [
                ("Open", Some("#ffffff")),
                ("Red", Some("#ff0000")),
                ("Congo", None),
                ("Draaien", None)
            ]
        );
        let mac = m.ranges_of(&Attribute::Other("Macro".into()));
        assert_eq!(mac[0].color.as_deref(), Some("#ff8800"));
        assert_eq!(mac[1].color, None);
        // Zonder kleur komt er ook niets extra in het showbestand.
        assert!(!serde_json::to_string(&mac[1]).unwrap().contains("color"));
    }

    #[test]
    fn foute_bestanden_geven_een_nette_melding() {
        assert!(parse("geen json", "a/b").unwrap_err().contains("geen geldig JSON"));
        assert!(parse("{}", "a/b").unwrap_err().contains("geen OFL-profiel"));
        let onbekend =
            r#"{"name":"M","availableChannels":{},"modes":[{"name":"m","channels":["Red 1"]}]}"#;
        assert!(parse(onbekend, "a/b").unwrap_err().contains("onbekend kanaal"));
    }

    #[test]
    fn sleutel_uit_het_bestand_gaat_voor() {
        let json = r#"{"name":"Par","manufacturerKey":"cameo","fixtureKey":"par-64",
          "availableChannels":{"Dim":{"capability":{"type":"Intensity"}}},
          "modes":[{"name":"1ch","channels":["Dim"]}]}"#;
        let t = parse(json, "").unwrap();
        assert_eq!(t.key, "cameo/par-64");
        assert_eq!(t.manufacturer, "Cameo");
    }

    #[test]
    fn matrix_en_wisselkanalen() {
        let json = r#"{"name":"Bar","matrix":{"pixelKeys":[[["1","2","3"]]],"pixelGroups":{"Master":"all"}},
          "availableChannels":{"Mode":{"capabilities":[
              {"dmxRange":[0,127],"type":"NoFunction","switchChannels":{"Speed / Strobe":"Strobe"}},
              {"dmxRange":[128,255],"type":"Effect","effectName":"Auto","switchChannels":{"Speed / Strobe":"Speed"}}]},
            "Strobe":{"capability":{"type":"ShutterStrobe","shutterEffect":"Strobe"}},
            "Speed":{"capability":{"type":"EffectSpeed","speed":"slow"}}},
          "templateChannels":{"Red $pixelKey":{"capability":{"type":"ColorIntensity","color":"Red"}},
            "Green $pixelKey":{"capability":{"type":"ColorIntensity","color":"Green"}}},
          "modes":[
            {"name":"master","channels":["Red Master","Green Master","Mode","Speed / Strobe"]},
            {"name":"pixels","channels":[{"insert":"matrixChannels","repeatFor":"eachPixelXYZ","channelOrder":"perPixel","templateChannels":["Red $pixelKey","Green $pixelKey"]}]},
            {"name":"per kanaal","channels":[{"insert":"matrixChannels","repeatFor":["3","1"],"channelOrder":"perChannel","templateChannels":["Red $pixelKey",null]}]}]}"#;
        let t = parse(json, "x/bar").unwrap();
        let names =
            |i: usize| t.modes[i].channels.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(0), ["Red Master", "Green Master", "Mode", "Speed / Strobe"]);
        assert_eq!(t.modes[0].channels[0].attribute.key(), Attribute::Red.key());
        assert_eq!(names(1), ["Red 1", "Green 1", "Red 2", "Green 2", "Red 3", "Green 3"]);
        assert_eq!(names(2), ["Red 3", "Red 1", "Ongebruikt", "Ongebruikt"]);
        // Elke pixel zijn eigen kleur, van links naar rechts genummerd.
        let keys =
            |i: usize| t.modes[i].channels.iter().map(|c| c.attribute.key()).collect::<Vec<_>>();
        assert_eq!(
            keys(1),
            ["px1:red", "px1:green", "px2:red", "px2:green", "px3:red", "px3:green"]
        );
        assert_eq!(keys(2)[..2], ["px2:red", "px1:red"]);
        assert_eq!(t.modes[2].cells, [[0, 0], [20, 0]]);
        assert_eq!(t.modes[0].pixel_count(), 0, "alles samen is geen pixel");
        assert!(t.modes[1].virtual_dimmer());
    }

    #[test]
    fn genummerde_kleuren_zonder_matrix() {
        let ch = |c: &str| format!(r#"{{"capability":{{"type":"ColorIntensity","color":"{c}"}}}}"#);
        let mut list = vec![r#""Dimmer":{"capability":{"type":"Intensity"}}"#.to_string()];
        for i in 1..=2 {
            for c in ["Red", "Green", "Blue"] {
                list.push(format!(r#""{c} {i}":{}"#, ch(c)));
            }
        }
        let json = format!(
            r#"{{"name":"Bar","physical":{{"dimensions":[1060,60,60]}},"availableChannels":{{{}}},
              "modes":[{{"name":"7ch","channels":["Dimmer","Red 1","Green 1","Blue 1","Red 2","Green 2","Blue 2"]}}]}}"#,
            list.join(",")
        );
        let m = &parse(&json, "x/bar").unwrap().modes[0];
        assert_eq!((m.pixel_count(), m.width_cm), (2, 106));
        assert_eq!(m.channels[4].attribute.key(), "px2:red");
        assert_eq!(m.channels[0].attribute, Attribute::Dimmer);
    }

    #[test]
    fn rookmachines_uit_de_bibliotheek() {
        use crate::fixture::SmokeKind;
        use crate::render::fixture_dmx;
        // Zoals de MDG theONE: aan/uit + hoeveelheid + rooksoort + ventilator.
        let json = r#"{"name":"theONE","categories":["Hazer","Smoke"],"availableChannels":{
          "Fog on/off":{"capabilities":[{"dmxRange":[0,127],"type":"NoFunction"},{"dmxRange":[128,255],"type":"Fog"}]},
          "Fog output":{"capability":{"type":"FogOutput","fogOutputStart":"weak","fogOutputEnd":"strong"}},
          "Haze / Fog":{"capabilities":[{"dmxRange":[0,127],"type":"FogType","fogType":"Haze"},{"dmxRange":[128,255],"type":"FogType","fogType":"Fog"}]},
          "External Fan":{"capability":{"type":"Rotation","speedStart":"slow CW","speedEnd":"fast CW"}}},
          "modes":[{"name":"4ch","channels":["Fog on/off","Fog output","Haze / Fog","External Fan"]}]}"#;
        let t = parse(json, "ofl/theone").unwrap();
        let m = &t.modes[0];
        let attrs: Vec<String> = m.channels.iter().map(|c| c.attribute.key()).collect();
        assert_eq!(attrs, ["fog", "fog", "other:Haze / Fog", "fan"]);
        assert_eq!(m.channels[0].start, 128);
        assert_eq!(m.channels[1].start, 0);
        assert_eq!(t.smoke_kind(m), Some(SmokeKind::Both));
        let mut a = std::collections::BTreeMap::new();
        a.insert(Attribute::Fog, 0);
        assert_eq!(fixture_dmx(m, &a)[..2], [0, 0], "uit is echt uit");
        a.insert(Attribute::Fog, 257); // 1 DMX-stap
        assert_eq!(fixture_dmx(m, &a)[..2], [129, 1], "een beetje rook zet hem al aan");
        a.insert(Attribute::Fog, FULL);
        assert_eq!(fixture_dmx(m, &a)[..2], [255, 255]);

        // Een hazer met "Fan Speed" (Speed) en een geyser met "Auto Speed": alleen
        // de ventilator wordt ventilator.
        let json = r#"{"name":"Geyser","categories":["Smoke","Color Changer"],"availableChannels":{
          "Fog":{"capabilities":[{"dmxRange":[0,9],"type":"NoFunction"},{"dmxRange":[10,255],"type":"Fog"}]},
          "Auto Speed":{"capability":{"type":"Speed"}}},
          "modes":[{"name":"2ch","channels":["Fog","Auto Speed"]}]}"#;
        let t = parse(json, "ofl/geyser").unwrap();
        assert_eq!(t.modes[0].channels[0].start, 10);
        assert_eq!(t.modes[0].channels[1].attribute, Attribute::Other("Auto Speed".into()));
        assert_eq!(t.smoke_kind(&t.modes[0]), Some(SmokeKind::Smoke));
    }
}
