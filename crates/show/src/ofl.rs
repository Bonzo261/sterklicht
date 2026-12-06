//! Import van profielen uit de Open Fixture Library (OFL).
//!
//! Op <https://open-fixture-library.org> kies je een armatuur en download je
//! hem als "Open Fixture Library JSON". Dat bestand lees je hier in. We
//! ondersteunen de gangbare onderdelen: kanalen, fijn-kanalen, modi, wielen
//! (kleur en gobo) en benoemde bereiken. Matrix-armaturen (pixels) nog niet.

use std::collections::HashMap;

use serde_json::Value;

use crate::fixture::{Attribute, Channel, FixtureType, Mode, Range, FULL};

/// Lees een OFL-profiel. `fallback_key` wordt gebruikt als het bestand zelf
/// geen fabrikant/naam-sleutel heeft (bijv. de bestandsnaam).
pub fn parse(json: &str, fallback_key: &str) -> Result<FixtureType, String> {
    let v: Value =
        serde_json::from_str(json).map_err(|e| format!("geen geldig JSON-bestand: {e}"))?;
    let name = v["name"].as_str().ok_or("dit is geen OFL-profiel (naam ontbreekt)")?.to_string();
    let channels =
        v["availableChannels"].as_object().ok_or("dit is geen OFL-profiel (kanalen ontbreken)")?;
    let modes_json = v["modes"].as_array().ok_or("dit is geen OFL-profiel (modi ontbreken)")?;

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
    let categories = v["categories"]
        .as_array()
        .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let wheels = v["wheels"].as_object();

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

    let mut modes = Vec::new();
    for m in modes_json {
        let mode_name = m["name"].as_str().unwrap_or("Modus").to_string();
        let mut out: Vec<Channel> = Vec::new();
        for entry in m["channels"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let Some(ch_name) = entry.as_str() else {
                // `null` = ongebruikt kanaal; objecten (matrix) slaan we als "Overig" over.
                out.push(Channel {
                    name: "Ongebruikt".into(),
                    attribute: Attribute::Other(format!("Ongebruikt {}", out.len() + 1)),
                    fine: false,
                    default: 0,
                    ranges: Vec::new(),
                });
                continue;
            };
            if let Some((parent, level)) = fine_of.get(ch_name) {
                let parent_attr = out
                    .iter()
                    .find(|c| c.name == *parent && !c.fine)
                    .map(|c| c.attribute.clone())
                    .unwrap_or_else(|| attribute_of(parent, &channels[*parent], wheels));
                let attribute =
                    if *level == 1 { parent_attr } else { Attribute::Other(ch_name.into()) };
                out.push(Channel {
                    name: ch_name.into(),
                    attribute,
                    fine: *level == 1,
                    default: 0,
                    ranges: Vec::new(),
                });
                continue;
            }
            let Some(ch) = channels.get(ch_name) else {
                return Err(format!("modus \"{mode_name}\" gebruikt onbekend kanaal \"{ch_name}\" (matrix-armaturen worden nog niet ondersteund)"));
            };
            let mut attribute = attribute_of(ch_name, ch, wheels);
            if out.iter().any(|c| c.attribute == attribute && !c.fine) {
                attribute = Attribute::Other(ch_name.into());
            }
            let bits = resolution(ch);
            let default = default_value(ch, &attribute, bits);
            let ranges = ranges(ch, wheels, ch_name, bits);
            out.push(Channel { name: ch_name.into(), attribute, fine: false, default, ranges });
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
        modes.push(Mode { name: mode_name, channels: out });
    }
    if modes.is_empty() {
        return Err("het profiel heeft geen modi".into());
    }
    Ok(FixtureType { key, manufacturer, name, categories, modes })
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

fn attribute_of(
    ch_name: &str,
    ch: &Value,
    wheels: Option<&serde_json::Map<String, Value>>,
) -> Attribute {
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
        out.push(Range { name, value: to8((a + b) / 2, bits) });
    }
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
    out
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
                    .or_else(|| s["colors"].as_array().map(|_| format!("Kleur {n}")))
                    .unwrap_or_else(|| {
                        format!("{} {n}", if s["type"] == "Gobo" { "Gobo" } else { "Positie" })
                    }),
                None if n.fract() != 0.0 => return None, // tussen twee slots in
                None => comment.map(str::to_string).unwrap_or_else(|| format!("Slot {n}")),
            }
        }
        "ShutterStrobe" => match cap["shutterEffect"].as_str().unwrap_or("") {
            "Open" => "Open".into(),
            "Closed" => "Dicht".into(),
            "Strobe" if cap["randomTiming"] == true => "Strobe willekeurig".into(),
            "Strobe" => "Strobe".into(),
            "Pulse" => "Puls".into(),
            "RampUp" => "Oplopend".into(),
            "RampDown" => "Aflopend".into(),
            "Lightning" => "Bliksem".into(),
            other => other.to_string(),
        },
        _ => comment.map(str::to_string).unwrap_or_else(|| {
            match t {
                "WheelRotation" | "WheelSlotRotation" => "Draaien",
                "WheelShake" => "Schudden",
                "Effect" => "Effect",
                "EffectSpeed" => "Effectsnelheid",
                "Maintenance" => "Onderhoud",
                "Prism" => "Prisma",
                "ColorPreset" => "Kleur",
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
    fn foute_bestanden_geven_een_nette_melding() {
        assert!(parse("geen json", "a/b").unwrap_err().contains("geen geldig JSON"));
        assert!(parse("{}", "a/b").unwrap_err().contains("geen OFL-profiel"));
        let matrix =
            r#"{"name":"M","availableChannels":{},"modes":[{"name":"m","channels":["Red 1"]}]}"#;
        assert!(parse(matrix, "a/b").unwrap_err().contains("matrix"));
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
}
