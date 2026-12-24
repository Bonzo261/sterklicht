//! Import van GDTF-profielen (General Device Type Format, DIN SPEC 15800).
//!
//! Fabrikanten geven hun lampen uit als `.gdtf`: een zip met `description.xml`
//! en 3D-modellen. We lezen alleen de beschrijving: modi, kanalen, wielen en de
//! plek van de pixels. De modellen gebruiken we niet.
//!
//! Een kanaal hoort bij een onderdeel (geometrie) van de lamp. Verwijzen er
//! meer plekken naar hetzelfde onderdeel (`GeometryReference`), dan bestaat het
//! kanaal per plek een keer: zo beschrijft GDTF ledbars en pixelparren.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;

use roxmltree::Node;
use sterklicht_lang::tr;

use crate::fixture::{
    custom_key, Attribute, Channel, FixtureType, Mode, Optics, Range, Zone, ZoneKind, FULL,
};
use crate::ofl::unique_names;

/// Hoeveel een XML-bestand uitgepakt mag zijn (beveiliging tegen rare bestanden).
const MAX_XML: u64 = 64 * 1024 * 1024;
/// Hoeveel een `.gdtf` in een zip uitgepakt mag zijn (er zitten 3D-modellen in).
const MAX_INNER: u64 = 300 * 1024 * 1024;
/// Zo diep en zo veel onderdelen volgen we (tegen verwijzingen in een kringetje).
const MAX_DEPTH: usize = 24;
const MAX_PARTS: usize = 5000;

/// Een ingelezen profiel, met wat een lichtplan (MVR) er nog bij nodig heeft.
#[derive(Debug, Clone, PartialEq)]
pub struct Gdtf {
    pub fixture_type: FixtureType,
    /// Per modus de lengte van elk stuk met een eigen startadres ("break"). In
    /// Sterklicht liggen die stukken achter elkaar.
    pub breaks: HashMap<String, Vec<u16>>,
    /// Gaat de kop bij een hogere DMX-waarde naar de achterkant van de lamp?
    pub tilt_back: bool,
    /// Zegt het profiel niet wat de kanalen doen? Zie [`Import::numbered`].
    pub placeholder: bool,
}

/// Lees een `.gdtf`-bestand, of een zip met één zo'n bestand erin (zo wordt een
/// profiel ingestuurd, zie [`crate::gdtf_write::write_zip`]).
pub fn parse(bytes: &[u8]) -> Result<Gdtf, String> {
    match inner_gdtf(bytes) {
        Some(inner) => parse_xml(&unzip_xml(&inner, "description.xml")?),
        None => parse_xml(&unzip_xml(bytes, "description.xml")?),
    }
}

/// Het enige `.gdtf`-bestand in een zip die zelf geen profiel is.
fn inner_gdtf(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    if zip.file_names().any(|n| n.eq_ignore_ascii_case("description.xml")) {
        return None;
    }
    let is_gdtf = |n: &str| n.to_lowercase().ends_with(".gdtf") && !n.starts_with("__MACOSX/");
    let found: Vec<usize> =
        (0..zip.len()).filter(|i| zip.name_for_index(*i).is_some_and(is_gdtf)).collect();
    let [index] = found[..] else { return None };
    let mut data = Vec::new();
    zip.by_index(index).ok()?.take(MAX_INNER + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= MAX_INNER).then_some(data)
}

/// Haalt een XML-bestand uit een zip.
pub(crate) fn unzip_xml(bytes: &[u8], name: &str) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(
        |e| tr!("dit bestand is niet te openen: {e}" => "this file cannot be opened: {e}"),
    )?;
    let index = (0..zip.len())
        .find(|i| zip.name_for_index(*i).is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .ok_or_else(
            || tr!("{name} ontbreekt in dit bestand" => "{name} is missing from this file"),
        )?;
    let file = zip
        .by_index(index)
        .map_err(|e| tr!("{name} is niet te lezen: {e}" => "{name} cannot be read: {e}"))?;
    let mut data = Vec::new();
    file.take(MAX_XML + 1)
        .read_to_end(&mut data)
        .map_err(|e| tr!("{name} is niet te lezen: {e}" => "{name} cannot be read: {e}"))?;
    if data.len() as u64 > MAX_XML {
        return Err(tr!("{name} is te groot" => "{name} is too large"));
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

/// Lees de `description.xml` uit een GDTF-bestand.
pub fn parse_xml(xml: &str) -> Result<Gdtf, String> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))
        .map_err(|e| tr!("geen geldig GDTF-bestand: {e}" => "not a valid GDTF file: {e}"))?;
    let ft = child(doc.root_element(), "FixtureType").ok_or(tr(
        "dit is geen GDTF-profiel (FixtureType ontbreekt)",
        "this is not a GDTF profile (FixtureType missing)",
    ))?;
    let text = |a: &str| ft.attribute(a).map(str::trim).filter(|s| !s.is_empty());
    let name = text("Name").or(text("LongName")).or(text("ShortName")).ok_or(tr(
        "dit is geen GDTF-profiel (naam ontbreekt)",
        "this is not a GDTF profile (name missing)",
    ))?;
    let manufacturer = text("Manufacturer").unwrap_or("GDTF");

    let wheels = child(ft, "Wheels")
        .map(|w| children(w, "Wheel").map(|w| (attr(w, "Name"), Wheel::of(w))).collect())
        .unwrap_or_default();
    let geometries = child(ft, "Geometries");
    let mut out = Import {
        smoke: ft.descendants().any(|n| {
            n.has_tag_name("ChannelFunction")
                && matches!(split(attr(n, "Attribute")).0.as_str(), "Fog" | "Haze")
        }),
        wheels,
        optics: Optics::default(),
        tilt_back: false,
        numbered: numbered_only(ft),
    };
    let mut modes: Vec<Mode> = Vec::new();
    let mut breaks = HashMap::new();
    for m in child(ft, "DMXModes").into_iter().flat_map(|m| children(m, "DMXMode")) {
        let parts = Parts::of(geometries, attr(m, "Geometry"));
        let Some((mut mode, lengths)) = out.mode(m, &parts) else { continue };
        let base = match attr(m, "Name").trim() {
            "" => tr!("Modus {}" => "Mode {}", modes.len() + 1),
            n => n.to_string(),
        };
        mode.name = base.clone();
        let mut i = 2;
        while modes.iter().any(|x| x.name == mode.name) {
            mode.name = format!("{base} ({i})");
            i += 1;
        }
        breaks.insert(mode.name.clone(), lengths);
        modes.push(mode);
    }
    if modes.is_empty() {
        return Err(tr!(
            "\"{name}\" heeft geen modus met DMX-kanalen" => "\"{name}\" has no mode with DMX channels"
        ));
    }
    // Capture maakte vroeger ook profielen met voor elke modus alleen een dimmer.
    // In onze eigen bestanden klopt dat gewoon, bijvoorbeeld bij een theaterspot.
    let empty = attr(ft, "Description") != OWN
        && modes.len() > 1
        && modes.iter().all(|m| m.channels.len() == 1);
    let categories = categories(&modes, ft);
    // Het nummer van de fabrikant hoort bij de sleutel: twee verschillende
    // bestanden voor dezelfde lamp zitten elkaar dan niet in de weg.
    let id: String = attr(ft, "FixtureTypeID")
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(8)
        .collect::<String>()
        .to_lowercase();
    let mut key = custom_key(manufacturer, name).replacen("eigen/", "gdtf/", 1);
    if id.chars().any(|c| c != '0') {
        key = format!("{key}-{id}");
    }
    Ok(Gdtf {
        placeholder: out.numbered || empty,
        fixture_type: FixtureType {
            key,
            manufacturer: manufacturer.to_string(),
            name: name.to_string(),
            categories,
            modes,
            optics: out.optics,
        },
        breaks,
        tilt_back: out.tilt_back,
    })
}

/// GDTF kent geen soorten; we leiden ze af uit de kanalen, met de namen van OFL.
fn categories(modes: &[Mode], ft: Node) -> Vec<String> {
    let has = |f: &dyn Fn(&Attribute) -> bool| {
        modes.iter().flat_map(|m| &m.channels).any(|c| f(c.attribute.base()))
    };
    let mut out: Vec<String> = Vec::new();
    if has(&|a| *a == Attribute::Fog) {
        let used = |what| {
            ft.descendants()
                .any(|n| n.has_tag_name("ChannelFunction") && split(attr(n, "Attribute")).0 == what)
        };
        out.extend(used("Fog").then(|| "Smoke".into()));
        out.extend(used("Haze").then(|| "Hazer".into()));
        return out;
    }
    if has(&|a| *a == Attribute::Pan) && has(&|a| *a == Attribute::Tilt) {
        out.push("Moving Head".into());
    }
    if !out.is_empty() {
        // Zones van een wash zijn nog geen ledbar.
    } else if modes.iter().any(|m| m.pixel_count() > 2) {
        out.push("Pixel Bar".into());
    }
    if has(&|a| a.is_color_mix() || *a == Attribute::ColorWheel) {
        out.push("Color Changer".into());
    }
    if out.is_empty() && has(&|a| *a == Attribute::Dimmer) {
        out.push("Dimmer".into());
    }
    out
}

// ---------- XML ----------

pub(crate) fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(tag))
}

pub(crate) fn children<'a, 'i: 'a>(
    n: Node<'a, 'i>,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.has_tag_name(tag))
}

pub(crate) fn attr<'a>(n: Node<'a, '_>, name: &str) -> &'a str {
    n.attribute(name).unwrap_or("")
}

fn number(n: Node, name: &str) -> Option<f64> {
    attr(n, name).trim().parse().ok().filter(|v: &f64| v.is_finite())
}

/// Een DMX-waarde: "255/1" is 255 in 1 byte. Bij een kanaal met meer bytes
/// wordt hij herhaald (65535), of met een "s" erachter opgeschoven (65280).
fn dmx(s: &str) -> Option<u16> {
    let (v, bytes) = s.trim().split_once('/').unwrap_or((s.trim(), "1"));
    let v: u64 = v.trim().parse().ok()?;
    let shift = bytes.ends_with('s');
    Some(match bytes.trim_end_matches('s').trim().parse::<u32>().ok()? {
        1 if shift => (v.min(255) as u16) << 8,
        1 => v.min(255) as u16 * 257,
        n @ 2..=8 => (v >> (8 * (n - 2))).min(65535) as u16,
        _ => return None,
    })
}

/// Een kleur als "x,y,Y" (CIE 1931) → "#rrggbb", zo fel mogelijk.
fn color(s: &str) -> Option<String> {
    let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [x, y, ..] = v[..] else { return None };
    if y <= 0.0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (cx, cz) = (x / y, (1.0 - x - y) / y);
    let rgb = [
        3.2406 * cx - 1.5372 - 0.4986 * cz,
        -0.9689 * cx + 1.8758 + 0.0415 * cz,
        0.0557 * cx - 0.2040 + 1.0570 * cz,
    ]
    .map(|c| c.max(0.0));
    let max = rgb.iter().copied().fold(0.0, f64::max);
    if max <= 0.0 {
        return None;
    }
    let [r, g, b] = rgb.map(|c| {
        let c = c / max;
        let c = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (c * 255.0).round() as u8
    });
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

// ---------- Onderdelen (geometrieën) ----------

/// Draaiing en plek (meters): drie rijen van vier, plek in de laatste kolom.
type Matrix = [[f64; 4]; 3];
const IDENTITY: Matrix = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

fn matrix(s: &str) -> Matrix {
    let v: Vec<f64> = s
        .split(|c: char| matches!(c, '{' | '}' | ',') || c.is_whitespace())
        .filter_map(|x| x.parse().ok())
        .collect();
    if v.len() < 12 || v.iter().any(|x| !x.is_finite()) {
        return IDENTITY;
    }
    [[v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]], [v[8], v[9], v[10], v[11]]]
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v =
                (0..3).map(|k| a[i][k] * b[k][j]).sum::<f64>() + if j == 3 { a[i][3] } else { 0.0 };
        }
    }
    out
}

/// Eén onderdeel van de lamp op één plek.
struct Part<'a> {
    name: &'a str,
    /// Bij een verwijzing: het onderdeel waar hij naar wijst.
    target: Option<&'a str>,
    parent: Option<usize>,
    at: Matrix,
    /// Startadres per break, zoals de verwijzing het geeft (vanaf 1).
    offsets: Vec<(u16, u32)>,
    /// Bundelhoek, als dit onderdeel licht geeft.
    beam: Option<f64>,
}

#[derive(Default)]
struct Parts<'a>(Vec<Part<'a>>);

impl<'a> Parts<'a> {
    fn of<'i: 'a>(geometries: Option<Node<'a, 'i>>, root: &str) -> Self {
        let mut out = Parts::default();
        if let Some(all) = geometries {
            let elements = || all.children().filter(Node::is_element);
            let top = elements().find(|g| attr(*g, "Name") == root).or_else(|| elements().next());
            if let Some(top) = top {
                out.walk(all, top, None, 0);
            }
        }
        out
    }

    fn walk<'i: 'a>(
        &mut self,
        all: Node<'a, 'i>,
        g: Node<'a, 'i>,
        parent: Option<usize>,
        depth: usize,
    ) {
        if depth > MAX_DEPTH || self.0.len() >= MAX_PARTS {
            return;
        }
        let (base, mut offsets) = match parent {
            Some(p) => (self.0[p].at, self.0[p].offsets.clone()),
            None => (IDENTITY, Vec::new()),
        };
        let mut part = Part {
            name: attr(g, "Name"),
            target: None,
            parent,
            at: multiply(&base, &matrix(attr(g, "Position"))),
            offsets: Vec::new(),
            beam: None,
        };
        let mut source = g;
        if g.has_tag_name("GeometryReference") {
            let target = attr(g, "Geometry");
            part.target = Some(target);
            let own: Vec<(u16, u32)> = children(g, "Break")
                .map(|b| {
                    let n = attr(b, "DMXBreak").trim().parse().unwrap_or(1);
                    let outer = offsets.iter().find(|(x, _)| *x == n).map_or(1, |(_, o)| *o);
                    let inner = address(attr(b, "DMXOffset")).unwrap_or(1).max(1);
                    (n, outer.saturating_add(inner) - 1)
                })
                .collect();
            if !own.is_empty() {
                offsets = own;
            }
            match all.children().find(|x| x.is_element() && attr(*x, "Name") == target) {
                Some(t) => source = t,
                None => source = g,
            }
        }
        if source.has_tag_name("Beam") {
            part.beam = Some(number(source, "BeamAngle").unwrap_or(25.0));
        }
        part.offsets = offsets;
        self.0.push(part);
        let me = self.0.len() - 1;
        for c in source
            .children()
            .filter(|c| c.is_element() && c.has_attribute("Name") && !c.has_tag_name("Break"))
        {
            self.walk(all, c, Some(me), depth + 1);
        }
    }

    fn named(&self, name: &str) -> Vec<usize> {
        (0..self.0.len())
            .filter(|i| self.0[*i].name == name || self.0[*i].target == Some(name))
            .collect()
    }

    /// Zit onderdeel `inner` ergens in `outer`?
    fn inside(&self, inner: usize, outer: usize) -> bool {
        let mut at = self.0[inner].parent;
        while let Some(p) = at {
            if p == outer {
                return true;
            }
            at = self.0[p].parent;
        }
        false
    }
}

/// Een DMX-adres: "513", of "2.1" (universe 2, kanaal 1).
pub(crate) fn address(s: &str) -> Option<u32> {
    match s.trim().split_once('.') {
        Some((u, a)) => {
            let (u, a): (u32, u32) = (u.trim().parse().ok()?, a.trim().parse().ok()?);
            u.checked_sub(1)?.checked_mul(512)?.checked_add(a)
        }
        None => s.trim().parse().ok(),
    }
}

// ---------- Kanalen ----------

struct Wheel {
    slots: Vec<(String, Option<String>)>,
}

impl Wheel {
    fn of(w: Node) -> Self {
        let slots = children(w, "Slot")
            .map(|s| (attr(s, "Name").trim().to_string(), color(attr(s, "Color"))))
            .collect();
        Self { slots }
    }
}

/// Een stuk van een kanaal met één functie, met de grenzen in 16 bits.
struct Function<'a, 'i> {
    node: Node<'a, 'i>,
    from: u16,
    to: u16,
}

/// Eén DMX-kanaal uit het bestand op één plek in de lamp.
struct Placed<'a, 'i> {
    node: Node<'a, 'i>,
    part: Option<usize>,
    /// Adressen binnen de lamp (vanaf 0), van grof naar fijn.
    slots: Vec<usize>,
}

struct Import<'a> {
    wheels: HashMap<&'a str, Wheel>,
    smoke: bool,
    optics: Optics,
    tilt_back: bool,
    /// Alle kanalen heten "Dimmer1", "Dimmer2", …: zo vult Capture een lichtplan
    /// met profielen waarin alleen het aantal kanalen klopt. Er dan een dimmer
    /// van maken zou bijvoorbeeld de pan laten draaien.
    numbered: bool,
}

/// Zie [`Import::numbered`].
fn numbered_only(ft: Node) -> bool {
    let mut names = ft
        .descendants()
        .filter(|n| n.has_tag_name("LogicalChannel"))
        .map(|n| attr(n, "Attribute"))
        .peekable();
    let number = |n: &str| n.strip_prefix("Dimmer").and_then(|d| d.parse::<u32>().ok());
    let mut highest = 0;
    names.peek().is_some()
        && names.all(|n| number(n).inspect(|d| highest = highest.max(*d)).is_some())
        && highest > 1
}

impl Import<'_> {
    /// Een modus, met de lengte per break. `None` als er niets te sturen valt.
    fn mode(&mut self, m: Node, parts: &Parts) -> Option<(Mode, Vec<u16>)> {
        let list: Vec<Node> =
            children(child(m, "DMXChannels")?, "DMXChannel").filter(|c| c.is_element()).collect();

        // Elk kanaal op elke plek waar zijn onderdeel zit.
        let mut found: Vec<(Node, Option<usize>, u16, Vec<u32>)> = Vec::new();
        for c in &list {
            let offsets: Vec<u32> = attr(*c, "Offset")
                .split(',')
                .filter_map(|o| o.trim().parse().ok())
                .filter(|o| *o >= 1)
                .collect();
            // Zonder adres is het een virtueel kanaal (bijv. een dimmer die de
            // tafel zelf moet uitrekenen; dat doen we al).
            if offsets.is_empty() {
                continue;
            }
            let own: Option<u16> = match attr(*c, "DMXBreak").trim() {
                "Overwrite" => None,
                n => Some(n.parse().unwrap_or(1)),
            };
            let at = parts.named(attr(*c, "Geometry"));
            let at: Vec<Option<usize>> =
                if at.is_empty() { vec![None] } else { at.into_iter().map(Some).collect() };
            for part in at {
                let refs = part.map_or(&[][..], |p| &parts.0[p].offsets[..]);
                let (brk, start) = match own {
                    Some(n) => (n, refs.iter().find(|(x, _)| *x == n).map_or(1, |(_, o)| *o)),
                    None => refs.last().copied().unwrap_or((1, 1)),
                };
                let slots = offsets.iter().map(|o| start.saturating_add(*o) - 1).collect();
                found.push((*c, part, brk, slots));
            }
        }
        // De stukken met een eigen startadres achter elkaar.
        let mut lengths: BTreeMap<u16, u32> = BTreeMap::new();
        for (_, _, b, slots) in &found {
            let len = lengths.entry(*b).or_default();
            *len = slots.iter().copied().fold(*len, u32::max);
        }
        let total: u32 = lengths.values().fold(0, |a, b| a.saturating_add(*b));
        if !(1..=512).contains(&total) {
            return None;
        }
        let start_of = |b: u16| lengths.range(..b).map(|(_, l)| *l).sum::<u32>();
        let mut used = vec![false; total as usize];
        let mut placed: Vec<Placed> = Vec::new();
        for (node, part, b, slots) in found {
            let slots: Vec<usize> = slots.iter().map(|s| (start_of(b) + s - 1) as usize).collect();
            // Onderdelen op hetzelfde adres doen hetzelfde: één keer is genoeg.
            if slots.iter().any(|s| used[*s]) {
                continue;
            }
            slots.iter().for_each(|s| used[*s] = true);
            placed.push(Placed { node, part, slots });
        }
        placed.sort_by_key(|p| p.slots[0]);

        let pixels = self.pixels(&placed, parts);
        let mut channels: Vec<Option<Channel>> = vec![None; total as usize];
        for p in &placed {
            let functions = active_functions(p.node, &list);
            let main = main_attribute(p.node);
            let mut attribute = self.attribute(main);
            let mut name = match &attribute {
                Attribute::Other(_) => spaced(main),
                a => english(&a.key()),
            };
            if self.numbered {
                name = format!("DMX {}", p.slots[0] + 1);
                attribute = Attribute::Other(name.clone());
            } else if let (Some(n), true) =
                (p.part.and_then(|x| pixels.iter().position(|y| *y == x)), attribute.per_pixel())
            {
                attribute = attribute.at_pixel(n as u16 + 1);
                name = format!("{name} {}", n + 1);
            } else if let Attribute::Other(_) = attribute {
                attribute = Attribute::Other(name.clone());
            }
            let taken = |a: &Attribute, channels: &[Option<Channel>]| {
                channels.iter().flatten().any(|c| !c.fine && c.attribute == *a)
            };
            // Meer hoofddimmers (bijv. voor de kop en de rand) gaan samen mee
            // met de intensiteit van de lamp, net als twee rookkanalen.
            if taken(&attribute, &channels)
                && !matches!(attribute, Attribute::Dimmer | Attribute::Fog)
            {
                let part = p.part.map_or("", |i| parts.0[i].name).trim();
                let base = if part.is_empty() { name.clone() } else { format!("{name} ({part})") };
                let mut unique = base.clone();
                let mut i = 2;
                while taken(&Attribute::Other(unique.clone()), &channels) {
                    unique = format!("{base} {i}");
                    i += 1;
                }
                attribute = Attribute::Other(unique.clone());
                name = unique;
            }
            self.read_optics(&attribute, &functions, p.part, parts);
            let start = match attribute {
                Attribute::Fog => functions
                    .iter()
                    .find(|f| split(attr(f.node, "Attribute")).0 != "NoFeature")
                    .map_or(0, |f| (f.from >> 8) as u8),
                _ => 0,
            };
            let coarse = Channel {
                name: name.clone(),
                default: self.default_value(p.node, &attribute, &functions),
                ranges: self.ranges(&attribute, &functions),
                attribute: attribute.clone(),
                fine: false,
                start,
            };
            for (level, slot) in p.slots.iter().enumerate() {
                channels[*slot] = Some(match level {
                    0 => coarse.clone(),
                    1 => plain(format!("{name} fine"), attribute.clone(), true),
                    n => {
                        let name = format!("{name} fine {n}");
                        plain(name.clone(), Attribute::Other(name), false)
                    }
                });
            }
        }
        let channels: Vec<Channel> = channels
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                c.unwrap_or_else(|| {
                    let name = format!("Ongebruikt {}", i + 1);
                    plain(name.clone(), Attribute::Other(name), false)
                })
            })
            .collect();
        let mut mode = Mode::new("", channels);
        if mode.pixel_count() > 0 {
            let at: Vec<[f64; 2]> =
                pixels.iter().map(|p| [parts.0[*p].at[0][3], parts.0[*p].at[1][3]]).collect();
            (mode.cells, mode.width_cm) = cells(&at);
        }
        Some((mode, lengths.values().map(|l| *l as u16).collect()))
    }

    /// De onderdelen met een eigen kleur of intensiteit, op volgorde van adres.
    /// Leeg als de lamp er hooguit één heeft.
    fn pixels(&self, placed: &[Placed], parts: &Parts) -> Vec<usize> {
        let light: Vec<(&Placed, usize, Attribute)> = placed
            .iter()
            .filter_map(|p| {
                let a = self.attribute(main_attribute(p.node));
                a.per_pixel().then_some(())?;
                Some((p, p.part?, a))
            })
            .collect();
        // Liefst wat via verwijzingen herhaald wordt: dat zijn echte pixels.
        let repeated = |x: &Placed| placed.iter().filter(|p| p.node == x.node).take(2).count() == 2;
        let mut out: Vec<usize> = Vec::new();
        for (p, part, _) in light.iter().filter(|(p, ..)| repeated(p)) {
            if !out.contains(part) && p.part.is_some() {
                out.push(*part);
            }
        }
        if out.is_empty() {
            // Anders onderdelen die allebei bijv. rood hebben (zones van een wash,
            // de twee lampen van een blinder), zonder het geheel eromheen.
            for (_, part, a) in &light {
                let same: Vec<usize> =
                    light.iter().filter(|(_, _, b)| a == b).map(|(_, q, _)| *q).collect();
                let whole = |q: usize| same.iter().any(|r| parts.inside(*r, q));
                let leaves = same.iter().filter(|q| !whole(**q)).count();
                if leaves > 1 && !whole(*part) && !out.contains(part) {
                    out.push(*part);
                }
            }
        }
        out
    }

    fn attribute(&self, name: &str) -> Attribute {
        attribute(name, self.smoke)
    }

    fn default_value(&self, channel: Node, a: &Attribute, functions: &[Function]) -> u16 {
        match a.base() {
            // CMY: 0 is open (wit).
            Attribute::Cyan | Attribute::Magenta | Attribute::Yellow => return 0,
            // Kleurmenging staat standaard vol, zodat "@ vol" altijd licht geeft.
            _ if a.is_color_mix() => return FULL,
            // Zonder cue hoort een lamp uit te zijn.
            Attribute::Dimmer | Attribute::Fog | Attribute::Fan => return 0,
            _ => {}
        }
        let initial = initial_function(channel, functions);
        // Vanaf versie 1.1 staat de waarde bij de functie, daarvoor bij het kanaal.
        let given =
            initial.and_then(|f| dmx(attr(f, "Default"))).or_else(|| dmx(attr(channel, "Default")));
        match a {
            Attribute::Pan | Attribute::Tilt => given.unwrap_or(32768),
            Attribute::Shutter => {
                let zones = shutter_zones(functions);
                let v = given.unwrap_or(0);
                let inside = |z: &Zone| (z.from..=z.to).contains(&((v >> 8) as u8));
                match zones.iter().find(|z| z.what == ZoneKind::Open) {
                    // Een lamp die dicht begint, geeft nooit licht.
                    Some(open) if !zones.iter().any(|z| z.what == ZoneKind::Open && inside(z)) => {
                        ((open.from as u16 + open.to as u16) / 2) * 257
                    }
                    _ => v,
                }
            }
            _ => given.unwrap_or(0),
        }
    }

    /// Hoeken en standen voor de 3D-weergave; de eerste modus die ze heeft telt.
    fn read_optics(
        &mut self,
        a: &Attribute,
        functions: &[Function],
        part: Option<usize>,
        parts: &Parts,
    ) {
        let o = &mut self.optics;
        let physical = |what: &str| {
            functions.iter().find(|f| split(attr(f.node, "Attribute")).0 == what).and_then(|f| {
                Some((number(f.node, "PhysicalFrom")?, number(f.node, "PhysicalTo")?))
            })
        };
        let angle = |v: f64, max: f64| v.abs().round().min(max) as u16;
        if o.beam == [0, 0] {
            let mut beams = (0..parts.0.len()).filter_map(|i| {
                let near = part.is_none_or(|p| i == p || parts.inside(i, p));
                parts.0[i].beam.filter(|_| near && a.per_pixel())
            });
            if let Some(b) = beams.next().filter(|b| *b > 0.0) {
                o.beam = [angle(b, 180.0); 2];
            }
        }
        match a {
            Attribute::Pan if o.pan == 0 => {
                if let Some((from, to)) = physical("Pan") {
                    o.pan = angle(to - from, 3600.0);
                }
            }
            Attribute::Tilt if o.tilt == 0 => {
                if let Some((from, to)) = physical("Tilt") {
                    o.tilt = angle(to - from, 3600.0);
                    // Rechtsdraaiend om de X-as: positief wijst naar achteren.
                    self.tilt_back = to > from;
                }
            }
            Attribute::Zoom if o.zoom == [0, 0] => {
                if let Some((from, to)) = physical("Zoom") {
                    if from != to && from.min(to) >= 0.0 && from.max(to) <= 180.0 {
                        o.zoom = [angle(from, 180.0), angle(to, 180.0)];
                        o.beam = [o.zoom[0].min(o.zoom[1]), o.zoom[0].max(o.zoom[1])];
                    }
                }
            }
            Attribute::Shutter if o.shutter.is_empty() => o.shutter = shutter_zones(functions),
            Attribute::GoboRotation if o.gobo_rotation.is_empty() => {
                o.gobo_rotation = rotation_zones(functions);
            }
            _ => {}
        }
    }

    /// Benoemde standen: vakken van een wiel, soorten strobe, macro's.
    fn ranges(&self, a: &Attribute, functions: &[Function]) -> Vec<Range> {
        use Attribute::*;
        if a.is_color_mix() || matches!(a.base(), Dimmer | Pan | Tilt | Zoom | Focus | Iris) {
            return Vec::new();
        }
        let mut out: Vec<Range> = Vec::new();
        let middle = |from: u16, to: u16| (((from >> 8) + (to >> 8)) / 2) as u8;
        let mut last_slot = None;
        let several =
            functions.iter().filter(|f| split(attr(f.node, "Attribute")).0 != "NoFeature").count()
                > 1;
        for (i, f) in functions.iter().enumerate() {
            let (key, _) = split(attr(f.node, "Attribute"));
            if key == "NoFeature" {
                continue;
            }
            let own = attr(f.node, "Name").trim();
            // "Gobo1 2" of leeg: geen echte naam.
            let generic = own.is_empty() || own.starts_with(attr(f.node, "Attribute"));
            let own = if generic { function_label(&key) } else { own.to_string() };
            let wheel = self.wheels.get(attr(f.node, "Wheel"));
            let wheel_choice = matches!(a, ColorWheel | Gobo) && self.attribute(&key) == *a;
            let mut sets: Vec<(Node, u16, u16)> = Vec::new();
            for (s, from, to) in channel_sets(f) {
                if !attr(s, "Name").trim().is_empty()
                    || (wheel_choice && attr(s, "WheelSlotIndex").parse::<usize>().unwrap_or(0) > 0)
                {
                    sets.push((s, from, to));
                }
            }
            if sets.is_empty() || (sets.len() == 1 && !wheel_choice && !generic) {
                out.push(Range { name: own, value: middle(f.from, f.to), color: None });
                continue;
            }
            for (s, from, to) in &sets {
                let mut name = attr(*s, "Name").trim().to_string();
                let mut value = middle(*from, *to);
                let mut color = None;
                if wheel_choice {
                    let n = attr(*s, "WheelSlotIndex").trim().parse::<usize>().unwrap_or(0);
                    let slot = n.checked_sub(1).and_then(|n| wheel?.slots.get(n));
                    // Een doorlopend wiel: het vak staat precies aan het begin of
                    // aan het eind van zijn stuk, ertussen zie je twee vakken.
                    let half = match (number(*s, "PhysicalFrom"), number(*s, "PhysicalTo")) {
                        (Some(a), Some(b)) if a == 0.0 && b > 0.0 && b <= 0.5 => Some(*from),
                        (Some(a), Some(b)) if b == 0.0 && (-0.5..0.0).contains(&a) => Some(*to),
                        _ => None,
                    };
                    if let Some(v) = half {
                        value = (v >> 8) as u8;
                        if last_slot.replace(n) == Some(n) {
                            continue;
                        }
                    }
                    if let Some((slot_name, c)) = slot {
                        if half.is_some() || name.is_empty() {
                            name = slot_name.clone();
                        }
                        if *a == ColorWheel {
                            color = c.clone();
                        }
                    }
                    if name.is_empty() {
                        name = if n == 1 { "Open".into() } else { format!("{own} {n}") };
                    }
                } else if several && (i > 0 || !generic) && !name.contains(&own) {
                    name = format!("{own}: {name}");
                }
                if name.eq_ignore_ascii_case("open") {
                    name = "Open".into();
                }
                out.push(Range { name, value, color });
            }
        }
        if out.len() < 2 {
            return Vec::new();
        }
        unique_names(&mut out);
        out
    }
}

/// Omschrijving in bestanden die Sterklicht zelf schreef.
pub(crate) const OWN: &str = "Sterklicht";

/// Onze functie voor een GDTF-attribuut. Wat we niet kennen, wordt "anders".
fn attribute(name: &str, smoke: bool) -> Attribute {
    use Attribute::*;
    let (key, _) = split(name);
    match key.as_str() {
        "Dimmer" => Dimmer,
        "Pan" => Pan,
        "Tilt" => Tilt,
        "ColorAdd_R" | "ColorRGB_Red" => Red,
        "ColorAdd_G" | "ColorRGB_Green" => Green,
        "ColorAdd_B" | "ColorRGB_Blue" => Blue,
        "ColorAdd_W" | "ColorAdd_WW" | "ColorAdd_CW" => White,
        "ColorAdd_RY" => Amber,
        "ColorAdd_UV" => Uv,
        // Alleen kleurfilters: een cyaan led erbij is geen CMY-menging.
        "ColorSub_C" | "ColorRGB_Cyan" => Cyan,
        "ColorSub_M" | "ColorRGB_Magenta" => Magenta,
        "ColorSub_Y" | "ColorRGB_Yellow" => Yellow,
        "Color" | "ColorWheelIndex" => ColorWheel,
        "Gobo" | "GoboWheelIndex" => Gobo,
        "GoboPos" | "GoboPosRotate" => GoboRotation,
        k if k.starts_with("Shutter") && k != "ShutterReset" => Shutter,
        "Iris" => Iris,
        "Zoom" => Zoom,
        "Focus" => Focus,
        "Prism" => Prism,
        "PositionMSpeed" => Speed,
        "Fog" | "Haze" => Fog,
        "Fan" | "Fans" | "Blower" if smoke => Fan,
        _ => Other(spaced(name)),
    }
}

/// Betekent deze naam in GDTF al iets?
pub(crate) fn is_known(name: &str) -> bool {
    split(name).0 == "NoFeature" || !matches!(attribute(name, true), Attribute::Other(_))
}

/// "color_wheel" → "Color wheel": namen van kanalen zijn Engels, net als in OFL.
fn english(key: &str) -> String {
    let key = key.replace('_', " ");
    let mut c = key.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn plain(name: String, attribute: Attribute, fine: bool) -> Channel {
    Channel { name, attribute, fine, default: 0, ranges: Vec::new(), start: 0 }
}

/// Kolom en rij van elke pixel in tienden van een pixel, en de breedte in cm.
fn cells(at: &[[f64; 2]]) -> (Vec<[u16; 2]>, u16) {
    let low = |k: usize| at.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
    let high = |k: usize| at.iter().map(|p| p[k]).fold(f64::MIN, f64::max);
    let mut pitch = f64::MAX;
    for (i, a) in at.iter().enumerate() {
        for b in &at[..i] {
            let d = (a[0] - b[0]).hypot(a[1] - b[1]);
            if d > 0.002 {
                pitch = pitch.min(d);
            }
        }
    }
    // Alles op één plek: dan weten we het niet, en komen ze op een rij.
    if pitch == f64::MAX {
        return (Vec::new(), 0);
    }
    let cell = |v: f64| (v / pitch * 10.0).round().clamp(0.0, 60_000.0) as u16;
    let out = at.iter().map(|p| [cell(p[0] - low(0)), cell(high(1) - p[1])]).collect();
    let width = (high(0) - low(0) + pitch) * 100.0;
    (out, width.round().clamp(1.0, 10_000.0) as u16)
}

/// "Gobo2PosRotate" → ("GoboPosRotate", 2).
fn split(name: &str) -> (String, u32) {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    (name.chars().filter(|c| !c.is_ascii_digit()).collect(), digits.parse().unwrap_or(1))
}

/// "Prism1PosRotate" → "Prism 1 Pos Rotate", "ColorAdd_GY" → "Color Add GY".
fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in name.chars() {
        let c = if c == '_' { ' ' } else { c };
        let new_word = (c.is_uppercase() && last.is_lowercase())
            || (c.is_ascii_digit() && last.is_alphabetic())
            || (c.is_alphabetic() && last.is_ascii_digit());
        if new_word {
            out.push(' ');
        }
        out.push(c);
        last = c;
    }
    out.trim().to_string()
}

/// Naam voor een functie die in het bestand geen eigen naam heeft.
fn function_label(key: &str) -> String {
    match key {
        "Shutter" => "Open".into(),
        "ShutterStrobe" => "Strobe".into(),
        "ShutterStrobeRandom" => tr("Strobe willekeurig", "Random strobe").into(),
        "ShutterStrobePulse" => tr("Puls", "Pulse").into(),
        "ShutterStrobePulseOpen" => tr("Oplopend", "Ramp up").into(),
        "ShutterStrobePulseClose" => tr("Aflopend", "Ramp down").into(),
        k if k.ends_with("WheelSpin") || k.ends_with("Rotate") => tr("Draaien", "Rotation").into(),
        k if k.ends_with("Shake") => tr("Schudden", "Shake").into(),
        k => spaced(k),
    }
}

/// Het attribuut waar een kanaal vooral voor is.
fn main_attribute<'a>(channel: Node<'a, '_>) -> &'a str {
    let real = |s: &&str| !s.is_empty() && *s != "NoFeature";
    let logical = channel.children().filter(|c| c.has_tag_name("LogicalChannel"));
    let functions = channel.descendants().filter(|c| c.has_tag_name("ChannelFunction"));
    logical
        .chain(functions)
        .map(|n| n.attribute("Attribute").unwrap_or(""))
        .find(real)
        .unwrap_or("NoFeature")
}

/// De functie waar een kanaal mee begint.
fn initial_function<'a, 'i>(
    channel: Node<'a, 'i>,
    functions: &[Function<'a, 'i>],
) -> Option<Node<'a, 'i>> {
    let link = attr(channel, "InitialFunction");
    functions
        .iter()
        .find(|f| {
            let name = attr(f.node, "Name");
            !name.is_empty() && link.ends_with(&format!(".{name}"))
        })
        .or(functions.first())
        .map(|f| f.node)
}

/// De functies van een kanaal op volgorde, met waar ze ophouden. Functies die
/// alleen gelden als een ander kanaal ergens op staat, tellen alleen mee als dat
/// kanaal daar uit zichzelf op staat.
fn active_functions<'a, 'i>(channel: Node<'a, 'i>, all: &[Node<'a, 'i>]) -> Vec<Function<'a, 'i>> {
    let nodes = |c: Node<'a, 'i>| c.descendants().filter(|n| n.has_tag_name("ChannelFunction"));
    let active = |f: &Node| {
        let master = attr(*f, "ModeMaster");
        if master.is_empty() {
            return true;
        }
        let Some(m) = all.iter().find(|c| {
            let name = format!("{}_{}", attr(**c, "Geometry"), main_attribute(**c));
            master == name || master.strip_prefix(&name).is_some_and(|r| r.starts_with('.'))
        }) else {
            return true;
        };
        let link = attr(*m, "InitialFunction");
        let value = nodes(*m)
            .find(|x| !attr(*x, "Name").is_empty() && link.ends_with(attr(*x, "Name")))
            .or(nodes(*m).next())
            .and_then(|x| dmx(attr(x, "Default")))
            .unwrap_or(0);
        let from = dmx(attr(*f, "ModeFrom")).unwrap_or(0);
        let to = dmx(attr(*f, "ModeTo")).unwrap_or(0);
        ((from >> 8)..=(to >> 8)).contains(&(value >> 8))
    };
    let mut list: Vec<Node> = nodes(channel).filter(active).collect();
    if list.is_empty() {
        list = nodes(channel).collect();
    }
    let mut starts: Vec<(Node, u16)> =
        list.into_iter().map(|n| (n, dmx(attr(n, "DMXFrom")).unwrap_or(0))).collect();
    starts.sort_by_key(|(_, from)| *from);
    ends(&starts, FULL).map(|(node, from, to)| Function { node, from, to }).collect()
}

/// Bij elk begin waar het ophoudt: net voor het volgende, of bij `last`.
fn ends<'x, 'a, 'i>(
    starts: &'x [(Node<'a, 'i>, u16)],
    last: u16,
) -> impl Iterator<Item = (Node<'a, 'i>, u16, u16)> + 'x {
    starts.iter().enumerate().map(move |(i, (n, from))| {
        // In hele DMX-stappen: het volgende begint op de stap erna.
        let to = starts.get(i + 1).map_or(last, |(_, x)| (*x & 0xff00).saturating_sub(1));
        (*n, *from, to.max(*from))
    })
}

fn channel_sets<'a, 'i>(f: &Function<'a, 'i>) -> Vec<(Node<'a, 'i>, u16, u16)> {
    let mut starts: Vec<(Node, u16)> = f
        .node
        .children()
        .filter(|n| n.has_tag_name("ChannelSet"))
        .map(|n| (n, dmx(attr(n, "DMXFrom")).unwrap_or(f.from).max(f.from)))
        .collect();
    starts.sort_by_key(|(_, from)| *from);
    ends(&starts, f.to).collect()
}

/// Wat een sluiterstuk doet, uit de naam of anders uit de fysieke waarde (0 = dicht).
fn shutter_zones(functions: &[Function]) -> Vec<Zone> {
    let mut out: Vec<Zone> = Vec::new();
    let mut push = |from: u16, to: u16, what| {
        out.push(Zone { from: (from >> 8) as u8, to: (to >> 8) as u8, what })
    };
    for f in functions {
        let (key, _) = split(attr(f.node, "Attribute"));
        if key.starts_with("ShutterStrobe") {
            push(f.from, f.to, ZoneKind::Strobe);
            continue;
        }
        if key != "Shutter" {
            continue;
        }
        let by_name = |n: Node| {
            let name = attr(n, "Name").to_lowercase();
            let closed = name.contains("clos");
            if closed && name.contains("open") {
                None
            } else if closed || name.contains("dicht") || name.contains("blackout") {
                Some(ZoneKind::Closed)
            } else if name.contains("open") {
                Some(ZoneKind::Open)
            } else {
                None
            }
        };
        let by_value = |n: Node| match (number(n, "PhysicalFrom"), number(n, "PhysicalTo")) {
            (Some(0.0), Some(0.0)) => Some(ZoneKind::Closed),
            _ => None,
        };
        let whole = by_name(f.node).or(by_value(f.node)).unwrap_or(ZoneKind::Open);
        let sets = channel_sets(f);
        if sets.is_empty() {
            push(f.from, f.to, whole);
        }
        for (s, from, to) in sets {
            push(from, to, by_name(s).or(by_value(s)).unwrap_or(whole));
        }
    }
    out
}

fn rotation_zones(functions: &[Function]) -> Vec<Zone> {
    let mut out: Vec<Zone> = Vec::new();
    for f in functions {
        let (key, _) = split(attr(f.node, "Attribute"));
        let mut push = |from: u16, to: u16, what| {
            out.push(Zone { from: (from >> 8) as u8, to: (to >> 8) as u8, what })
        };
        if key == "GoboPos" {
            push(f.from, f.to, ZoneKind::Index);
        } else if key == "GoboPosRotate" {
            let direction = |n: Node| {
                let name = attr(n, "Name").to_lowercase();
                let sum = number(n, "PhysicalFrom")? + number(n, "PhysicalTo")?;
                Some(if name.contains("stop") || sum == 0.0 {
                    ZoneKind::Stop
                } else if name.contains("ccw") || (sum < 0.0 && !name.contains("cw")) {
                    ZoneKind::Ccw
                } else {
                    ZoneKind::Cw
                })
            };
            let whole = direction(f.node).unwrap_or(ZoneKind::Cw);
            let sets = channel_sets(f);
            if sets.is_empty() {
                push(f.from, f.to, whole);
            }
            for (s, from, to) in sets {
                push(from, to, direction(s).unwrap_or(whole));
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Een bar met een dimmer en vier RGB-pixels (als verwijzing), in twee breaks.
    pub(crate) const BAR: &str = r#"<GDTF DataVersion="1.2"><FixtureType Name="Bar 4" Manufacturer="ACME" FixtureTypeID="AB12CD34-0000-0000-0000-000000000000">
      <Geometries>
        <Geometry Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
          <GeometryReference Name="P1" Geometry="Pixel" Position="{1,0,0,-0.3}{0,1,0,0}{0,0,1,0}{0,0,0,1}"><Break DMXBreak="2" DMXOffset="1"/></GeometryReference>
          <GeometryReference Name="P2" Geometry="Pixel" Position="{1,0,0,-0.1}{0,1,0,0}{0,0,1,0}{0,0,0,1}"><Break DMXBreak="2" DMXOffset="4"/></GeometryReference>
          <GeometryReference Name="P3" Geometry="Pixel" Position="{1,0,0,0.1}{0,1,0,0}{0,0,1,0}{0,0,0,1}"><Break DMXBreak="2" DMXOffset="7"/></GeometryReference>
          <GeometryReference Name="P4" Geometry="Pixel" Position="{1,0,0,0.3}{0,1,0,0}{0,0,1,0}{0,0,0,1}"><Break DMXBreak="2" DMXOffset="10"/></GeometryReference>
        </Geometry>
        <Beam Name="Pixel" BeamAngle="30"/>
      </Geometries>
      <DMXModes><DMXMode Name="Pixels" Geometry="Base"><DMXChannels>
        <DMXChannel DMXBreak="1" Offset="1" Geometry="Base"><LogicalChannel Attribute="Dimmer"><ChannelFunction Attribute="Dimmer" DMXFrom="0/1" Default="255/1"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="3" Geometry="Base" InitialFunction="Base_Shutter1.Shutter1.Dicht"><LogicalChannel Attribute="Shutter1">
          <ChannelFunction Name="Dicht" Attribute="Shutter1" DMXFrom="0/1" Default="0/1" PhysicalFrom="0" PhysicalTo="0"/>
          <ChannelFunction Name="Strobe" Attribute="Shutter1Strobe" DMXFrom="16/1" Default="16/1"/>
          <ChannelFunction Name="Open" Attribute="Shutter1" DMXFrom="240/1" Default="255/1" PhysicalFrom="1" PhysicalTo="1"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="Overwrite" Offset="1" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_R"><ChannelFunction Attribute="ColorAdd_R" DMXFrom="0/1"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="Overwrite" Offset="2" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_G"><ChannelFunction Attribute="ColorAdd_G" DMXFrom="0/1"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="Overwrite" Offset="3" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_B"><ChannelFunction Attribute="ColorAdd_B" DMXFrom="0/1"/></LogicalChannel></DMXChannel>
      </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;

    /// Een spot met 16-bits pan en tilt, CMY, een doorlopend kleurenwiel en gobo's.
    pub(crate) const SPOT: &str = r#"<GDTF DataVersion="1.1"><FixtureType Name="Spot" Manufacturer="ACME" FixtureTypeID="00000000-0000-0000-0000-000000000000">
      <Wheels><Wheel Name="C"><Slot Name="" Color="0.3127,0.3290,100"/><Slot Name="Rood" Color="0.64,0.33,20"/></Wheel>
        <Wheel Name="G"><Slot Name="Open"/><Slot Name="Bladeren"/></Wheel></Wheels>
      <Geometries><Geometry Name="Base"><Axis Name="Yoke"><Axis Name="Head"><Beam Name="Lens" BeamAngle="20"/></Axis></Axis></Geometry></Geometries>
      <DMXModes><DMXMode Name="Basic" Geometry="Base"><DMXChannels>
        <DMXChannel DMXBreak="1" Offset="1,2" Geometry="Yoke"><LogicalChannel Attribute="Pan"><ChannelFunction Attribute="Pan" DMXFrom="0/2" Default="32768/2" PhysicalFrom="270" PhysicalTo="-270"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="3,4" Geometry="Head"><LogicalChannel Attribute="Tilt"><ChannelFunction Attribute="Tilt" DMXFrom="0/2" Default="128/1s" PhysicalFrom="-125" PhysicalTo="125"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="" Geometry="Lens"><LogicalChannel Attribute="ColorAdd_R"><ChannelFunction Attribute="ColorAdd_R"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="5" Geometry="Head"><LogicalChannel Attribute="ColorSub_C"><ChannelFunction Attribute="ColorSub_C"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="6" Geometry="Head"><LogicalChannel Attribute="Color1"><ChannelFunction Attribute="Color1" Wheel="C" DMXFrom="0/1">
          <ChannelSet DMXFrom="0/1" Name="wit-rood" WheelSlotIndex="1" PhysicalFrom="0" PhysicalTo="0.5"/>
          <ChannelSet DMXFrom="10/1" Name="wit-rood 2" WheelSlotIndex="2" PhysicalFrom="-0.5" PhysicalTo="0"/>
          <ChannelSet DMXFrom="20/1" Name="rood-wit" WheelSlotIndex="2" PhysicalFrom="0" PhysicalTo="0.5"/></ChannelFunction>
          <ChannelFunction Name="Regenboog" Attribute="Color1WheelSpin" DMXFrom="128/1"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="7" Geometry="Head"><LogicalChannel Attribute="Gobo1"><ChannelFunction Attribute="Gobo1" Wheel="G" DMXFrom="0/1">
          <ChannelSet DMXFrom="0/1" Name="" WheelSlotIndex="1"/><ChannelSet DMXFrom="100/1" Name="" WheelSlotIndex="2"/></ChannelFunction></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="8" Geometry="Head"><LogicalChannel Attribute="Zoom"><ChannelFunction Attribute="Zoom" PhysicalFrom="40" PhysicalTo="10"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="9" Geometry="Head"><LogicalChannel Attribute="Dimmer"><ChannelFunction Attribute="Dimmer"/></LogicalChannel></DMXChannel>
        <DMXChannel DMXBreak="1" Offset="10" Geometry="Head"><LogicalChannel Attribute="Prism1Pos"><ChannelFunction Attribute="Prism1Pos"/></LogicalChannel></DMXChannel>
      </DMXChannels></DMXMode><DMXMode Name="Leeg" Geometry="Base"><DMXChannels/></DMXMode></DMXModes></FixtureType></GDTF>"#;

    #[test]
    fn profiel_zonder_functies() {
        let channel = |n: u32, a: &str| {
            format!(
                r#"<DMXChannel DMXBreak="1" Offset="{n}" Geometry="Base"><LogicalChannel Attribute="{a}"><ChannelFunction Attribute="{a}" DMXFrom="0/1"/></LogicalChannel></DMXChannel>"#
            )
        };
        let mode = |n: &str, c: String| {
            format!(
                r#"<DMXMode Name="{n}" Geometry="Base"><DMXChannels>{c}</DMXChannels></DMXMode>"#
            )
        };
        let file = |modes: String| {
            parse_xml(&format!(r#"<GDTF><FixtureType Name="X" Manufacturer="Y"><DMXModes>{modes}</DMXModes></FixtureType></GDTF>"#)).unwrap()
        };
        let g = file(mode("A", channel(1, "Dimmer1") + &channel(2, "Dimmer2")));
        assert!(g.placeholder);
        let c = &g.fixture_type.modes[0].channels;
        assert_eq!(c[0].attribute, Attribute::Other("DMX 1".into()), "geen dimmer");
        assert_eq!(c.len(), 2);
        // Een kanaal per modus, bij een lamp met meer modi.
        assert!(
            file(mode("A", channel(1, "Dimmer")) + &mode("B", channel(1, "Dimmer"))).placeholder
        );
        assert!(!file(mode("A", channel(1, "Dimmer"))).placeholder);
        assert!(!file(mode("A", channel(1, "Dimmer") + &channel(2, "Pan"))).placeholder);
    }

    #[test]
    fn pixels_uit_verwijzingen() {
        let g = parse_xml(BAR).unwrap();
        let t = &g.fixture_type;
        t.check().unwrap();
        assert_eq!((t.key.as_str(), t.manufacturer.as_str()), ("gdtf/acme-bar-4-ab12cd34", "ACME"));
        assert_eq!(t.categories, ["Pixel Bar", "Color Changer"]);
        let m = &t.modes[0];
        assert_eq!(g.breaks["Pixels"], [3, 12], "het tweede stuk komt achter het eerste");
        assert_eq!((m.footprint(), m.pixel_count(), m.width_cm), (15, 4, 80));
        assert_eq!(m.cells, [[0, 0], [10, 0], [20, 0], [30, 0]]);
        let keys: Vec<String> = m.channels.iter().map(|c| c.attribute.key()).collect();
        assert_eq!(keys[..5], ["dimmer", "other:Ongebruikt 2", "shutter", "px1:red", "px1:green"]);
        assert_eq!(keys[14], "px4:blue");
        assert_eq!(m.channels[0].default, 0, "zonder cue is de lamp uit");
        assert_eq!(m.channels[2].default >> 8, 247, "de shutter begint open");
        assert_eq!(m.channels[3].default, FULL);
        assert_eq!(t.optics.beam, [30, 30]);
        let names: Vec<&str> = m.channels[2].ranges.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Dicht", "Strobe", "Open"]);
    }

    #[test]
    fn spot_met_wielen_en_hoeken() {
        let g = parse_xml(SPOT).unwrap();
        let t = &g.fixture_type;
        t.check().unwrap();
        assert_eq!(t.key, "gdtf/acme-spot");
        assert!(t.is_moving_head() && g.tilt_back);
        assert_eq!((t.modes.len(), t.modes[0].footprint()), (1, 10), "zonder virtuele kanalen");
        let m = &t.modes[0];
        assert!(m.is_16bit(&Attribute::Pan) && m.is_16bit(&Attribute::Tilt));
        assert_eq!(m.default_of(&Attribute::Pan), 32768);
        assert_eq!(m.default_of(&Attribute::Tilt), 32768, "128/1s schuift op");
        assert_eq!(m.default_of(&Attribute::Cyan), 0, "CMY open = wit");
        assert_eq!((t.optics.pan, t.optics.tilt), (540, 250));
        assert_eq!((t.optics.zoom, t.optics.beam), ([40, 10], [10, 40]));
        let color: Vec<_> = m
            .ranges_of(&Attribute::ColorWheel)
            .iter()
            .map(|r| (r.name.as_str(), r.value, r.color.as_deref()))
            .collect();
        assert_eq!(
            color,
            [("Open", 0, Some("#ffffff")), ("Rood", 19, Some("#ff0000")), ("Regenboog", 191, None)]
        );
        let gobo: Vec<_> =
            m.ranges_of(&Attribute::Gobo).iter().map(|r| (r.name.as_str(), r.value)).collect();
        assert_eq!(gobo, [("Open", 49), ("Bladeren", 177)]);
        assert_eq!(m.channels[9].attribute.key(), "other:Prism 1 Pos");
    }

    #[test]
    fn dmx_waarden_en_adressen() {
        assert_eq!(dmx("255/1"), Some(65535));
        assert_eq!(dmx("255/1s"), Some(65280));
        assert_eq!(dmx("32768/2"), Some(32768));
        assert_eq!(dmx("8388608/3"), Some(32768));
        assert_eq!((dmx("None"), dmx("1/0"), dmx("")), (None, None, None));
        assert_eq!((address("513"), address("2.1"), address("0.1")), (Some(513), Some(513), None));
    }

    #[test]
    fn kapotte_bestanden_geven_een_uitleg() {
        assert!(parse(b"geen zip").is_err());
        assert!(parse_xml("<GDTF/>").unwrap_err().contains("GDTF"));
        assert!(parse_xml("<GDTF").is_err());
        // Een onderdeel dat naar zichzelf wijst, houdt vanzelf op.
        let loop_ = BAR.replace(
            r#"<Beam Name="Pixel" BeamAngle="30"/>"#,
            r#"<Geometry Name="Pixel"><GeometryReference Name="X" Geometry="Pixel"/><GeometryReference Name="Y" Geometry="Pixel"/></Geometry>"#,
        );
        assert!(parse_xml(&loop_).is_ok());
        let far =
            BAR.replace(r#"Offset="3" Geometry="Base""#, r#"Offset="4000000000" Geometry="Base""#);
        assert!(parse_xml(&far).is_err(), "meer dan 512 kanalen");
    }
}
