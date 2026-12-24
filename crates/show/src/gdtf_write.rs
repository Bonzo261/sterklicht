//! Een profiel opslaan als GDTF (versie 1.2), zodat het in andere programma's en
//! op andere computers te gebruiken is. Zie [`crate::gdtf`] voor het lezen.
//!
//! We schrijven alleen wat we weten: modi, kanalen, standen, hoeken en de plek van
//! de pixels. Een 3D-model hoort er niet bij; andere programma's tekenen dan een
//! eenvoudige vorm.

use std::fmt::Write;

use crate::fixture::{Attribute, Channel, FixtureType, Mode, Optics, Range, ZoneKind};

/// Een GDTF-attribuut: naam, korte naam, onderdeel, groep die samen geactiveerd wordt.
type Known = (&'static str, &'static str, &'static str, &'static str);

fn known(a: &Attribute) -> Option<Known> {
    use Attribute::*;
    Some(match a {
        Dimmer => ("Dimmer", "Dim", "Dimmer.Dimmer", ""),
        Red => ("ColorAdd_R", "R", "Color.RGB", "ColorRGB"),
        Green => ("ColorAdd_G", "G", "Color.RGB", "ColorRGB"),
        Blue => ("ColorAdd_B", "B", "Color.RGB", "ColorRGB"),
        White => ("ColorAdd_W", "W", "Color.RGB", "ColorRGB"),
        Amber => ("ColorAdd_RY", "RY", "Color.RGB", "ColorRGB"),
        Uv => ("ColorAdd_UV", "UV", "Color.RGB", "ColorRGB"),
        Cyan => ("ColorSub_C", "C", "Color.RGB", "ColorRGB"),
        Magenta => ("ColorSub_M", "M", "Color.RGB", "ColorRGB"),
        Yellow => ("ColorSub_Y", "Y", "Color.RGB", "ColorRGB"),
        ColorWheel => ("Color1", "C1", "Color.Color", ""),
        Pan => ("Pan", "P", "Position.PanTilt", "PanTilt"),
        Tilt => ("Tilt", "T", "Position.PanTilt", "PanTilt"),
        Gobo => ("Gobo1", "G1", "Gobo.Gobo", "Gobo1"),
        GoboRotation => ("Gobo1Pos", "G1 <>", "Gobo.Gobo", "Gobo1Pos"),
        Shutter => ("Shutter1", "Sh1", "Beam.Beam", ""),
        Zoom => ("Zoom", "Zoom", "Focus.Focus", ""),
        Focus => ("Focus1", "Focus1", "Focus.Focus", ""),
        Iris => ("Iris", "Iris", "Beam.Beam", ""),
        Prism => ("Prism1", "Prism1", "Beam.Beam", "Prism"),
        Speed => ("PositionMSpeed", "P MSpeed", "Control.Control", ""),
        Fog => ("Fog1", "Fog1", "Beam.Beam", ""),
        Fan => ("Fan1", "Fan1", "Control.Control", ""),
        Other(_) | Pixel(..) => return None,
    })
}

const STROBE: Known = ("Shutter1Strobe", "Strobe1", "Beam.Beam", "");
const ROTATE: Known = ("Gobo1PosRotate", "Rotate G1", "Gobo.Gobo", "Gobo1Pos");
const HAZE: Known = ("Haze1", "Haze1", "Beam.Beam", "");

pub(crate) fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Andere stuurtekens mogen niet in XML.
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Een naam die in een GDTF-bestand mag: een punt scheidt daar de delen van een
/// verwijzing, en een paar andere tekens zijn ook bezet.
fn name(s: &str) -> String {
    let ok = |c: char| c.is_alphanumeric() || " \"#%'()*+-/:;<=>@_`".contains(c);
    s.trim()
        .chars()
        .map(|c| match c {
            '.' | ',' => '-',
            '×' => 'x',
            c if ok(c) => c,
            _ => '_',
        })
        .collect()
}

/// Een naam die nog niet voorkomt; anders met een nummer erachter.
fn unique(used: &mut Vec<String>, wanted: String) -> String {
    let mut out = wanted.clone();
    let mut i = 2;
    while used.contains(&out) {
        out = format!("{wanted} {i}");
        i += 1;
    }
    used.push(out.clone());
    out
}

/// Vast nummer dat bij `text` hoort, in de vorm van een GUID. Hetzelfde profiel
/// krijgt zo bij elke keer opslaan hetzelfde nummer.
pub(crate) fn guid(text: &str) -> String {
    // FNV-1a, twee keer met een ander begin: verspreid genoeg, en altijd gelijk.
    let hash = |start: u64| {
        text.bytes().fold(start, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
    };
    let (a, b) = (hash(0xcbf2_9ce4_8422_2325), hash(0x9e37_79b9_7f4a_7c15));
    let h = format!("{a:016X}{b:016X}");
    format!("{}-{}-4{}-8{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..])
}

/// Het nummer van een profiel. Kwam het uit een GDTF-bestand, dan staat het begin
/// daarvan in de sleutel, en dat blijft gelijk.
fn type_id(t: &FixtureType) -> String {
    let id = guid(&t.key);
    let old = t.key.strip_prefix("gdtf/").and_then(|k| k.rsplit_once('-')).map(|(_, x)| x);
    match old.filter(|x| x.len() == 8 && x.chars().all(|c| c.is_ascii_hexdigit())) {
        Some(old) => format!("{}{}", old.to_uppercase(), &id[8..]),
        None => id,
    }
}

/// "#rrggbb" → "x,y,Y" (CIE 1931).
fn cie(color: &str) -> Option<String> {
    let v = u32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    let [r, g, b] = [v >> 16 & 255, v >> 8 & 255, v & 255].map(|c| {
        let c = c as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let x = 0.4124 * r + 0.3576 * g + 0.1805 * b;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = 0.0193 * r + 0.1192 * g + 0.9505 * b;
    let sum = x + y + z;
    (sum > 0.0).then(|| format!("{:.6},{:.6},{:.6}", x / sum, y / sum, y * 100.0))
}

/// Een stuk van een kanaal (8 bits, grenzen erbij) met de stand die erop zit.
struct Piece<'a> {
    from: u8,
    range: Option<(usize, &'a Range)>,
}

/// Verdeelt `from..=to` over de standen. Wij kennen van elke stand alleen de
/// waarde om te gebruiken; het stuk komt er zo omheen dat die in het midden ligt.
/// Wat overblijft krijgt geen naam.
fn pieces<'a>(ranges: &[(usize, &'a Range)], from: u8, to: u8) -> Vec<Piece<'a>> {
    let mut list: Vec<(usize, &Range)> =
        ranges.iter().copied().filter(|r| (from..=to).contains(&r.1.value)).collect();
    list.sort_by_key(|r| r.1.value);
    list.dedup_by_key(|r| r.1.value);
    let mut out = Vec::new();
    let mut next = from as i32;
    for (i, r) in list.iter().enumerate() {
        let v = r.1.value as i32;
        let last = list.get(i + 1).map_or(to as i32, |n| n.1.value as i32 - 1);
        let mut low = next;
        let mut high = 2 * v - low;
        if high > last {
            high = last.min(v + (last - v + 1) / 2);
            low = 2 * v - high;
        }
        if low > next {
            out.push(Piece { from: next as u8, range: None });
        }
        out.push(Piece { from: low as u8, range: Some(*r) });
        next = high + 1;
    }
    if next <= to as i32 {
        out.push(Piece { from: next as u8, range: None });
    }
    out
}

struct Writer<'a> {
    t: &'a FixtureType,
    /// Gebruikte attributen: naam, korte naam, onderdeel, groep.
    attributes: Vec<[String; 4]>,
    /// Naam en vakken (XML).
    wheels: Vec<(String, String)>,
    wheel_names: Vec<String>,
}

/// Een functie van een kanaal, met de standen als `ChannelSet`.
struct Function {
    attribute: String,
    name: String,
    from: u8,
    physical: Option<(f64, f64)>,
    wheel: Option<String>,
    sets: String,
}

impl Writer<'_> {
    fn attribute(&mut self, k: Known) -> String {
        if !self.attributes.iter().any(|a| a[0] == k.0) {
            self.attributes.push([k.0.into(), k.1.into(), k.2.into(), k.3.into()]);
        }
        k.0.into()
    }

    /// Een functie zonder vaste naam in GDTF houdt zijn eigen naam.
    fn own_attribute(&mut self, wanted: &str) -> String {
        let mut n = name(wanted);
        if n.is_empty() {
            n = "Other".into();
        }
        // Geen naam die in GDTF al iets anders betekent.
        if crate::gdtf::is_known(&n) {
            n.insert_str(0, "Extra ");
        }
        if !self.attributes.iter().any(|a| a[0] == n) {
            self.attributes.push([n.clone(), n.clone(), "Control.Control".into(), String::new()]);
        }
        n
    }

    fn sets(&self, pieces: &[Piece], wheel: bool) -> String {
        let mut out = String::new();
        if pieces.iter().all(|p| p.range.is_none()) {
            return out;
        }
        for p in pieces {
            let label = p.range.map_or(String::new(), |(_, r)| escape(&name(&r.name)));
            let slot = match p.range {
                Some((i, _)) if wheel => format!(r#" WheelSlotIndex="{}""#, i + 1),
                _ => String::new(),
            };
            let _ = write!(out, r#"<ChannelSet Name="{label}" DMXFrom="{}/1"{slot}/>"#, p.from);
        }
        out
    }

    /// Kleurenwiel of gobowiel: elke stand is een vak.
    fn wheel(&mut self, title: &str, ranges: &[Range]) -> Option<String> {
        if ranges.is_empty() {
            return None;
        }
        let mut slots = Vec::new();
        let mut inside = String::new();
        for r in ranges {
            // Zonder kleur (een gobo, regenboog) hoort er in GDTF wit te staan;
            // strenge lezers weigeren een vak zonder.
            let color = r.color.as_deref().and_then(cie);
            let color = color.unwrap_or_else(|| "0.312700,0.329000,100.000000".into());
            let slot = escape(&unique(&mut slots, name(&r.name)));
            let _ = write!(inside, r#"<Slot Name="{slot}" Color="{color}"/>"#);
        }
        // Meestal is het in elke modus hetzelfde wiel.
        let same = |w: &&(String, String)| w.0.starts_with(title) && w.1 == inside;
        if let Some((known, _)) = self.wheels.iter().find(same) {
            return Some(known.clone());
        }
        let title = unique(&mut self.wheel_names, title.to_string());
        self.wheels.push((title.clone(), inside));
        Some(title)
    }

    fn functions(&mut self, c: &Channel, optics: &Optics, attribute: &str) -> Vec<Function> {
        let ranges: Vec<(usize, &Range)> = c.ranges.iter().enumerate().collect();
        let base = c.attribute.base();
        let zones = match base {
            Attribute::Shutter => &optics.shutter[..],
            Attribute::GoboRotation => &optics.gobo_rotation[..],
            _ => &[],
        };
        let mut names = Vec::new();
        if !zones.is_empty() {
            let mut out = Vec::new();
            for z in zones {
                let (known, label, physical) = match z.what {
                    ZoneKind::Open => (None, "Open", Some((1.0, 1.0))),
                    ZoneKind::Closed => (None, "Closed", Some((0.0, 0.0))),
                    ZoneKind::Strobe => (Some(STROBE), "Strobe", None),
                    ZoneKind::Index => (None, "Index", None),
                    ZoneKind::Stop => (Some(ROTATE), "Stop", Some((0.0, 0.0))),
                    ZoneKind::Cw => (Some(ROTATE), "CW", Some((1.0, 1.0))),
                    ZoneKind::Ccw => (Some(ROTATE), "CCW", Some((-1.0, -1.0))),
                };
                let attribute = known.map_or(attribute.to_string(), |k| self.attribute(k));
                let p = pieces(&ranges, z.from, z.to);
                let mut within = p.iter().filter_map(|p| p.range);
                // Eén stand: dan heet de functie zo.
                let label = match (within.next(), within.next()) {
                    (Some((_, r)), None) => name(&r.name),
                    _ => label.to_string(),
                };
                out.push(Function {
                    attribute,
                    name: unique(&mut names, label),
                    from: z.from,
                    physical,
                    wheel: None,
                    sets: self.sets(&p, false),
                });
            }
            if out[0].from > 0 {
                out.insert(0, Function { from: 0, ..nothing() });
            }
            return out;
        }
        let half = |v: u16| v as f64 / 2.0;
        // Onbekend: dezelfde hoeken als in onze eigen 3D-weergave.
        let or = |v: u16, unknown: u16| if v > 0 { v } else { unknown };
        let (pan, tilt) = (or(optics.pan, 540), or(optics.tilt, 270));
        let physical = match base {
            Attribute::Pan => Some((-half(pan), half(pan))),
            // Een hogere waarde gaat bij ons naar waar de lamp heen wijst.
            Attribute::Tilt => Some((half(tilt), -half(tilt))),
            Attribute::Zoom if optics.zoom != [0, 0] => {
                Some((optics.zoom[0] as f64, optics.zoom[1] as f64))
            }
            _ => None,
        };
        let title = match base {
            Attribute::ColorWheel => Some("Color wheel"),
            Attribute::Gobo => Some("Gobo wheel"),
            _ => None,
        };
        let wheel = title.and_then(|t| self.wheel(t, &c.ranges));
        let mut out = Vec::new();
        if c.start > 0 {
            out.push(nothing());
        }
        let label = if c.name.trim().is_empty() { attribute.into() } else { name(&c.name) };
        out.push(Function {
            attribute: attribute.to_string(),
            name: label,
            from: c.start,
            physical,
            sets: self.sets(&pieces(&ranges, c.start, 255), wheel.is_some()),
            wheel,
        });
        out
    }

    /// Een modus: het onderdeel met zijn pixels, en de kanalen.
    fn mode(&mut self, m: &Mode, base: &str, mode_name: &str) -> (String, String) {
        let optics = &self.t.optics;
        let angle = match optics.beam {
            [_, max] if max > 0 => max,
            _ => 25,
        };
        let has = |a: Attribute| m.channels.iter().any(|c| c.attribute == a);
        let (yoke, head) = (has(Attribute::Pan), has(Attribute::Tilt));
        let place = |x: f32, y: f32, z: f32| {
            format!("{{1,0,0,{x:.6}}}{{0,1,0,{y:.6}}}{{0,0,1,{z:.6}}}{{0,0,0,1}}")
        };
        let flat = place(0.0, 0.0, 0.0);
        let beam = |n: &str, at: String| {
            format!(
                r#"<Beam Name="{n}" Position="{at}" BeamAngle="{angle}" FieldAngle="{angle}" BeamRadius="0.02" BeamType="Wash" LampType="LED" LuminousFlux="1000" PowerConsumption="0" ColorTemperature="6000" ColorRenderingIndex="100"/>"#
            )
        };
        let mut inside = if m.pixel_count() == 0 {
            beam(&format!("{base} Beam"), flat.clone())
        } else {
            let each = m.pixel_offsets().into_iter().enumerate();
            each.map(|(i, [x, y])| beam(&format!("{base} Pixel {}", i + 1), place(x, y, 0.0)))
                .collect()
        };
        // Zonder pan en tilt schijnt een lamp gewoon recht vooruit uit zijn huis.
        if head {
            inside = format!(r#"<Axis Name="{base} Head" Position="{flat}">{inside}</Axis>"#);
        }
        if yoke {
            inside = format!(r#"<Axis Name="{base} Yoke" Position="{flat}">{inside}</Axis>"#);
        }
        let geometry = format!(r#"<Geometry Name="{base}" Position="{flat}">{inside}</Geometry>"#);

        let mut channels = String::new();
        let mut used = Vec::new();
        // Bij elk grof kanaal het fijne dat erbij hoort.
        let mut fine_of: Vec<Option<usize>> = vec![None; m.channels.len()];
        for (i, c) in m.channels.iter().enumerate().filter(|(_, c)| !c.fine) {
            fine_of[i] = (0..m.channels.len()).find(|j| {
                let f = &m.channels[*j];
                f.fine && f.attribute == c.attribute && !fine_of.contains(&Some(*j))
            });
        }
        let taken: Vec<usize> = fine_of.iter().flatten().copied().collect();
        for (i, c) in m.channels.iter().enumerate().filter(|(i, _)| !taken.contains(i)) {
            let fine = fine_of[i];
            // Een fijn kanaal zonder grof: alleen zijn plek telt nog.
            let lost = Channel { attribute: Attribute::Other(c.name.clone()), ..c.clone() };
            let c = if c.fine { &lost } else { c };
            let part = match (c.attribute.pixel(), &c.attribute) {
                (Some(n), _) => format!("{base} Pixel {n}"),
                (_, Attribute::Pan) => format!("{base} Yoke"),
                (_, Attribute::Tilt) => format!("{base} Head"),
                _ => base.to_string(),
            };
            let haze = !self.t.categories.iter().any(|c| c == "Smoke")
                && self.t.categories.iter().any(|c| c == "Hazer");
            let mut attribute = match (known(c.attribute.base()), &c.attribute) {
                (Some(_), Attribute::Fog) if haze => self.attribute(HAZE),
                (Some(k), _) => self.attribute(k),
                (None, a) => self.own_attribute(&a.label()),
            };
            // Een tweede dimmer of rookkanaal: in GDTF moet elk kanaal anders heten.
            let mut n = 2;
            let plain = attribute.clone();
            while used.contains(&(part.clone(), attribute.clone())) {
                attribute = format!("{}{n}", plain.trim_end_matches(|c: char| c.is_ascii_digit()));
                n += 1;
            }
            if attribute != plain && !self.attributes.iter().any(|a| a[0] == attribute) {
                let like = self.attributes.iter().find(|a| a[0] == plain).cloned();
                if let Some([_, _, feature, _]) = like {
                    self.attributes.push([
                        attribute.clone(),
                        attribute.clone(),
                        feature,
                        String::new(),
                    ]);
                }
            }
            used.push((part.clone(), attribute.clone()));

            let functions = self.functions(c, optics, &attribute);
            let start = (c.default >> 8) as u8;
            let initial = functions.iter().rposition(|f| f.from <= start).unwrap_or(0);
            let offset = match fine {
                Some(j) => format!("{},{}", i + 1, j + 1),
                None => (i + 1).to_string(),
            };
            let bytes = if fine.is_some() { 2 } else { 1 };
            let value = if bytes == 2 { c.default } else { c.default >> 8 };
            let full = if bytes == 2 { 65535 } else { 255 };
            let highlight = match c.attribute.base() {
                a if a.per_pixel()
                    && !matches!(a, Attribute::Cyan | Attribute::Magenta | Attribute::Yellow) =>
                {
                    format!("{full}/{bytes}")
                }
                _ => "None".into(),
            };
            let _ = write!(
                channels,
                r#"<DMXChannel DMXBreak="1" Offset="{offset}" Highlight="{highlight}" Geometry="{part}" InitialFunction="{part}_{0}.{0}.{1}"><LogicalChannel Attribute="{0}" Snap="No" Master="{2}" MibFade="0" DMXChangeTimeLimit="0">"#,
                escape(&attribute),
                escape(&functions[initial].name),
                if *c.attribute.base() == Attribute::Dimmer { "Grand" } else { "None" },
            );
            for (k, f) in functions.iter().enumerate() {
                let default =
                    if k == initial { format!("{value}/{bytes}") } else { format!("{}/1", f.from) };
                let (from, to) = f.physical.unwrap_or((0.0, 1.0));
                let wheel = f.wheel.as_ref().map_or(String::new(), |w| format!(r#" Wheel="{w}""#));
                let _ = write!(
                    channels,
                    r#"<ChannelFunction Name="{}" Attribute="{}" OriginalAttribute="{}" DMXFrom="{}/1" Default="{default}" PhysicalFrom="{from:.6}" PhysicalTo="{to:.6}" RealFade="0" RealAcceleration="0"{wheel}>{}</ChannelFunction>"#,
                    escape(&f.name),
                    escape(&f.attribute),
                    escape(&name(&c.name)),
                    f.from,
                    f.sets
                );
            }
            channels.push_str("</LogicalChannel></DMXChannel>");
        }
        let mode = format!(
            r#"<DMXMode Name="{}" Description="" Geometry="{base}"><DMXChannels>{channels}</DMXChannels><Relations/><FTMacros/></DMXMode>"#,
            escape(mode_name)
        );
        (geometry, mode)
    }
}

fn nothing() -> Function {
    Function {
        attribute: "NoFeature".into(),
        name: "NoFeature".into(),
        from: 0,
        physical: None,
        wheel: None,
        sets: String::new(),
    }
}

/// Namen van de modi in het bestand, op volgorde.
fn mode_names(t: &FixtureType) -> Vec<String> {
    let mut used = Vec::new();
    t.modes.iter().map(|m| unique(&mut used, name(&m.name))).collect()
}

/// Hoe een modus in het GDTF-bestand heet (voor in een lichtplan).
pub(crate) fn mode_name(t: &FixtureType, mode: &str) -> Option<String> {
    let i = t.modes.iter().position(|m| m.name == mode)?;
    mode_names(t).into_iter().nth(i)
}

/// De beschrijving van een profiel, `description.xml`.
fn description(t: &FixtureType) -> String {
    let mut w = Writer { t, attributes: Vec::new(), wheels: Vec::new(), wheel_names: Vec::new() };
    let (mut geometries, mut modes) = (String::new(), String::new());
    for (i, (m, n)) in t.modes.iter().zip(mode_names(t)).enumerate() {
        let (g, m) = w.mode(m, &format!("Base {}", i + 1), &n);
        geometries += &g;
        modes += &m;
    }
    let mut groups: Vec<&str> =
        w.attributes.iter().map(|a| a[3].as_str()).filter(|g| !g.is_empty()).collect();
    groups.sort_unstable();
    groups.dedup();
    let groups: String =
        groups.iter().map(|g| format!(r#"<ActivationGroup Name="{g}"/>"#)).collect();
    let attributes: String = w
        .attributes
        .iter()
        .map(|[n, pretty, feature, group]| {
            let group = match group.is_empty() {
                true => String::new(),
                false => format!(r#" ActivationGroup="{group}""#),
            };
            format!(
                r#"<Attribute Name="{}" Pretty="{}"{group} Feature="{feature}" PhysicalUnit="None"/>"#,
                escape(n),
                escape(pretty)
            )
        })
        .collect();
    let features: String = [
        ("Dimmer", "Dimmer"),
        ("Position", "PanTilt"),
        ("Gobo", "Gobo"),
        ("Color", "Color"),
        ("Color", "RGB"),
        ("Beam", "Beam"),
        ("Focus", "Focus"),
        ("Control", "Control"),
    ]
    .chunk_by(|a, b| a.0 == b.0)
    .map(|g| {
        let inner: String = g.iter().map(|f| format!(r#"<Feature Name="{}"/>"#, f.1)).collect();
        format!(r#"<FeatureGroup Name="{0}" Pretty="{0}">{inner}</FeatureGroup>"#, g[0].0)
    })
    .collect();
    let wheels: String =
        w.wheels.iter().map(|(n, slots)| format!(r#"<Wheel Name="{n}">{slots}</Wheel>"#)).collect();
    let title = match name(&t.name) {
        n if n.is_empty() => "Fixture".to_string(),
        n => n,
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<GDTF DataVersion="1.2"><FixtureType Name="{0}" ShortName="{0}" LongName="{1}" Manufacturer="{2}" Description="{5}" FixtureTypeID="{3}" Thumbnail="" RefFT="" CanHaveChildren="Yes"><AttributeDefinitions><ActivationGroups>{groups}</ActivationGroups><FeatureGroups>{features}</FeatureGroups><Attributes><Attribute Name="NoFeature" Pretty="NoFeature" Feature="Control.Control" PhysicalUnit="None"/>{attributes}</Attributes></AttributeDefinitions><Wheels>{4}</Wheels><PhysicalDescriptions/><Models/><Geometries>{geometries}</Geometries><DMXModes>{modes}</DMXModes><Revisions/><FTPresets/><Protocols/></FixtureType></GDTF>
"#,
        escape(&title),
        escape(&t.name),
        escape(&name(&t.manufacturer)),
        type_id(t),
        wheels,
        crate::gdtf::OWN
    )
}

/// Bestanden in een zip.
pub(crate) fn pack(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    for (n, data) in files {
        zip.start_file(n.as_str(), zip::write::SimpleFileOptions::default())
            .map_err(|e| e.to_string())?;
        zip.write_all(data).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Bestandsnaam zoals GDTF hem voorschrijft: "Merk@Naam.gdtf".
pub fn file_name(t: &FixtureType) -> String {
    let safe = |s: &str| -> String {
        let s: String = s
            .trim()
            .chars()
            .map(|c| if c.is_alphanumeric() || " -_+()".contains(c) { c } else { '_' })
            .collect();
        if s.is_empty() {
            "_".into()
        } else {
            s
        }
    };
    format!("{}@{}.gdtf", safe(&t.manufacturer), safe(&t.name))
}

/// Het hele `.gdtf`-bestand.
pub fn write(t: &FixtureType) -> Result<Vec<u8>, String> {
    pack(&[("description.xml".into(), description(t).into_bytes())])
}

/// Het `.gdtf`-bestand in een zip, om in te sturen voor de website: bij een
/// melding op GitHub kun je wel een `.zip` zetten, maar geen `.gdtf`.
pub fn write_zip(t: &FixtureType) -> Result<Vec<u8>, String> {
    pack(&[(file_name(t), write(t)?)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{builtin_types, custom_key};

    #[test]
    fn profiel_in_een_zip() {
        let mut t = builtin_types().remove(1);
        t.manufacturer = "Première".into();
        t.name = "Par 7x10W".into();
        t.key = custom_key(&t.manufacturer, &t.name);
        let direct = crate::gdtf::parse(&write(&t).unwrap()).unwrap();
        assert_eq!(crate::gdtf::parse(&write_zip(&t).unwrap()).unwrap(), direct);
        // Bij twee profielen in een zip is niet duidelijk welk je bedoelt.
        let one = write(&t).unwrap();
        let two = pack(&[("a.gdtf".into(), one.clone()), ("b.gdtf".into(), one)]).unwrap();
        assert!(crate::gdtf::parse(&two).is_err());
    }

    /// De ingestuurde profielen op de website moeten allemaal in te lezen zijn.
    #[test]
    fn profielen_op_de_website() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/profielen");
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            if f.extension().is_some_and(|e| e == "gdtf") {
                let read = crate::gdtf::parse(&std::fs::read(&f).unwrap());
                let read = read.unwrap_or_else(|e| panic!("{}: {e}", f.display()));
                assert!(!read.placeholder, "{}: kanalen zonder functie", f.display());
            }
        }
    }
}
