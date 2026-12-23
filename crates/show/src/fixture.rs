//! Armatuurtypen: welke kanalen een lamp heeft en wat ze doen.
//!
//! Elk kanaal hoort bij een [`Attribute`], zoals intensiteit, rood of pan. De
//! programmer en de cuelijst werken alleen met attributen; pas bij de uitvoer
//! worden die omgezet naar DMX-kanalen. Waarden zijn altijd 16 bits
//! (0..=65535), zodat pan en tilt met een fijn-kanaal nauwkeurig kunnen.

use std::fmt;
use std::str::FromStr;
use sterklicht_lang::tr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Volle waarde van een attribuut.
pub const FULL: u16 = u16::MAX;

/// Wat een kanaal regelt.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Attribute {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Amber,
    Uv,
    Cyan,
    Magenta,
    Yellow,
    ColorWheel,
    Pan,
    Tilt,
    Gobo,
    GoboRotation,
    Shutter,
    Zoom,
    Focus,
    Iris,
    Prism,
    Speed,
    /// Rook of haze: hoeveel de machine uitstoot.
    Fog,
    /// Ventilator van een rookmachine of hazer.
    Fan,
    /// Alle andere functies, met de naam van het kanaal.
    Other(String),
    /// Kleur of intensiteit van één pixel (vanaf 1) van een ledbar, strip of
    /// pixelpar, in cues als `"px3:red"`. Heeft een pixel geen eigen kleur, dan
    /// geldt die van de hele lamp. De intensiteit van een pixel telt binnen die
    /// van de lamp (zonder eigen waarde vol). Staat bewust als laatste: zo
    /// staan de pixels in een map achter de gewone waarden.
    Pixel(u16, Box<Attribute>),
}

/// Groepen zoals de programmer ze toont.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Intensity,
    Color,
    Position,
    Beam,
    /// Rook en haze: een eigen laag, los van grandmaster en blackout.
    Smoke,
    Other,
}

const NAMED: &[(Attribute, &str, &str, &str)] = &[
    (Attribute::Dimmer, "dimmer", "Intensiteit", "Intensity"),
    (Attribute::Red, "red", "Rood", "Red"),
    (Attribute::Green, "green", "Groen", "Green"),
    (Attribute::Blue, "blue", "Blauw", "Blue"),
    (Attribute::White, "white", "Wit", "White"),
    (Attribute::Amber, "amber", "Amber", "Amber"),
    (Attribute::Uv, "uv", "UV", "UV"),
    (Attribute::Cyan, "cyan", "Cyaan", "Cyan"),
    (Attribute::Magenta, "magenta", "Magenta", "Magenta"),
    (Attribute::Yellow, "yellow", "Geel", "Yellow"),
    (Attribute::ColorWheel, "color_wheel", "Kleurenwiel", "Colour wheel"),
    (Attribute::Pan, "pan", "Pan", "Pan"),
    (Attribute::Tilt, "tilt", "Tilt", "Tilt"),
    (Attribute::Gobo, "gobo", "Gobo", "Gobo"),
    (Attribute::GoboRotation, "gobo_rotation", "Gobo draaien", "Gobo rotation"),
    (Attribute::Shutter, "shutter", "Shutter/strobe", "Shutter/strobe"),
    (Attribute::Zoom, "zoom", "Zoom", "Zoom"),
    (Attribute::Focus, "focus", "Focus", "Focus"),
    (Attribute::Iris, "iris", "Iris", "Iris"),
    (Attribute::Prism, "prism", "Prisma", "Prism"),
    (Attribute::Speed, "speed", "Snelheid", "Speed"),
    (Attribute::Fog, "fog", "Rook", "Smoke"),
    (Attribute::Fan, "fan", "Ventilator", "Fan speed"),
];

impl Attribute {
    /// Sleutel zoals in het show-bestand, bijv. `"pan"` of `"other:Macro"`.
    pub fn key(&self) -> String {
        match self {
            Attribute::Other(name) => format!("other:{name}"),
            Attribute::Pixel(n, a) => format!("px{n}:{}", a.key()),
            a => NAMED.iter().find(|(x, ..)| x == a).map(|(_, k, ..)| k.to_string()).unwrap(),
        }
    }

    /// Naam voor op het scherm.
    pub fn label(&self) -> String {
        match self {
            Attribute::Other(name) => name.clone(),
            Attribute::Pixel(n, a) => format!("{} pixel {n}", a.label()),
            a => NAMED
                .iter()
                .find(|(x, ..)| x == a)
                .map(|(_, _, nl, en)| tr(nl, en).to_string())
                .unwrap(),
        }
    }

    pub fn group(&self) -> Group {
        use Attribute::*;
        match self {
            Dimmer => Group::Intensity,
            Red | Green | Blue | White | Amber | Uv | Cyan | Magenta | Yellow | ColorWheel => {
                Group::Color
            }
            Pan | Tilt => Group::Position,
            Gobo | GoboRotation | Shutter | Zoom | Focus | Iris | Prism => Group::Beam,
            Fog | Fan => Group::Smoke,
            Speed | Other(_) => Group::Other,
            Pixel(_, a) => a.group(),
        }
    }

    /// Kleurmengkanalen die met een "virtuele dimmer" mee worden geschaald.
    pub fn is_color_mix(&self) -> bool {
        use Attribute::*;
        matches!(self.base(), Red | Green | Blue | White | Amber | Uv | Cyan | Magenta | Yellow)
    }

    /// Het attribuut van de hele lamp waar dit bij hoort (bij een pixel: zonder
    /// het pixelnummer).
    pub fn base(&self) -> &Attribute {
        match self {
            Attribute::Pixel(_, a) => a,
            a => a,
        }
    }

    /// Het pixelnummer (vanaf 1), als dit een pixel is.
    pub fn pixel(&self) -> Option<u16> {
        match self {
            Attribute::Pixel(n, _) => Some(*n),
            _ => None,
        }
    }

    /// Dit attribuut op één pixel.
    pub fn at_pixel(&self, n: u16) -> Attribute {
        Attribute::Pixel(n, Box::new(self.base().clone()))
    }

    /// Kan een pixel dit zelf hebben (kleur of intensiteit)?
    pub fn per_pixel(&self) -> bool {
        self.is_color_mix() || *self.base() == Attribute::Dimmer
    }
}

impl fmt::Display for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.key())
    }
}

impl FromStr for Attribute {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        if let Some(name) = s.strip_prefix("other:") {
            return Ok(Attribute::Other(name.to_string()));
        }
        if let Some((n, a)) = s.strip_prefix("px").and_then(|r| r.split_once(':')) {
            let n: u16 = n
                .parse()
                .map_err(|_| tr!("onbekend attribuut: {s}" => "unknown attribute: {s}"))?;
            let a: Attribute = a.parse()?;
            if n == 0 || a.pixel().is_some() || !a.per_pixel() {
                return Err(tr!("onbekend attribuut: {s}" => "unknown attribute: {s}"));
            }
            return Ok(a.at_pixel(n));
        }
        NAMED
            .iter()
            .find(|(_, k, ..)| *k == s)
            .map(|(a, ..)| a.clone())
            .ok_or_else(|| tr!("onbekend attribuut: {s}" => "unknown attribute: {s}"))
    }
}

impl Serialize for Attribute {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.key())
    }
}

impl<'de> Deserialize<'de> for Attribute {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Een benoemd bereik op een kanaal, zoals "Gobo 3" of "Open".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub name: String,
    /// DMX-waarde (8 bits) om te gebruiken als je hem kiest.
    pub value: u8,
    /// Echte kleur (#rrggbb) als die bekend is, bijv. een vak van een kleurenwiel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Eén DMX-kanaal van een modus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    /// Naam uit het profiel, bijv. "Pan fine".
    pub name: String,
    pub attribute: Attribute,
    /// `true` voor het fijn-kanaal (lage byte) van een 16-bits attribuut.
    #[serde(default)]
    pub fine: bool,
    /// Beginwaarde (16 bits), ook voor "Home".
    #[serde(default)]
    pub default: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<Range>,
    /// DMX-waarde waar de functie begint (alleen bij rook): bijv. 0–31 doet
    /// niets en 32–255 is rook. Elke waarde boven 0 komt dan in 32–255 terecht.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start: u8,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// Een kanaalindeling van een armatuur, bijv. "11-channel".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    pub channels: Vec<Channel>,
    /// Plek van elke pixel in het armatuur (kolom, rij; rij 0 is boven), in
    /// tienden van een pixel. Leeg = een gewone lamp, of alles op een rij.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<[u16; 2]>,
    /// Breedte van het armatuur in centimeters, voor de plek van de pixels op
    /// het toneel (0 = onbekend, dan rekenen we met een meter).
    #[serde(default, skip_serializing_if = "is_zero16")]
    pub width_cm: u16,
}

fn is_zero16(v: &u16) -> bool {
    *v == 0
}

/// Hoogste pixelnummer in een rij kanalen.
fn count_pixels(channels: &[Channel]) -> u16 {
    channels.iter().filter_map(|c| c.attribute.pixel()).max().unwrap_or(0)
}

impl Mode {
    /// Aantal DMX-kanalen.
    pub fn footprint(&self) -> u16 {
        self.channels.len() as u16
    }

    /// Een gewone modus zonder pixels.
    pub fn new(name: impl Into<String>, channels: Vec<Channel>) -> Mode {
        Mode { name: name.into(), channels, cells: Vec::new(), width_cm: 0 }
    }

    /// Alle attributen van de lamp, in de volgorde van de kanalen, zonder
    /// dubbele. Pixels tellen als één: rood van elke pixel is "rood".
    pub fn attributes(&self) -> Vec<Attribute> {
        let mut out: Vec<Attribute> = Vec::new();
        for c in &self.channels {
            if !out.contains(c.attribute.base()) {
                out.push(c.attribute.base().clone());
            }
        }
        out
    }

    /// Aantal pixels met een eigen kleur (0 = een gewone lamp).
    pub fn pixel_count(&self) -> u16 {
        count_pixels(&self.channels)
    }

    /// Kan de lamp dit attribuut hebben, ook als het van één pixel is?
    pub fn has(&self, a: &Attribute) -> bool {
        a.pixel().is_none_or(|n| n <= self.pixel_count()) && self.controls().contains(a.base())
    }

    /// Plek van elke pixel ten opzichte van het midden van het armatuur, in
    /// meters: naar rechts en naar boven (op de plattegrond: naar achteren),
    /// bij draaiing 0.
    pub fn pixel_offsets(&self) -> Vec<[f32; 2]> {
        let n = self.pixel_count() as usize;
        let cells: Vec<[f32; 2]> = if self.cells.len() == n {
            self.cells.iter().map(|c| [c[0] as f32, c[1] as f32]).collect()
        } else {
            (0..n).map(|i| [i as f32 * 10.0, 0.0]).collect()
        };
        let range = |k: usize| {
            let it = cells.iter().map(|c| c[k]);
            (it.clone().fold(f32::MAX, f32::min), it.fold(0.0f32, f32::max))
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        let width = if self.width_cm == 0 { 1.0 } else { self.width_cm as f32 / 100.0 };
        // Een pixel is 10 breed; bij een staand armatuur telt de langste kant.
        let pitch = width / ((x1 - x0).max(if self.width_cm == 0 { y1 - y0 } else { 0.0 }) + 10.0);
        cells
            .iter()
            .map(|c| [(c[0] - (x0 + x1) / 2.0) * pitch, ((y0 + y1) / 2.0 - c[1]) * pitch])
            .collect()
    }

    /// Heeft deze modus een echt dimmerkanaal?
    pub fn has_dimmer(&self) -> bool {
        self.channels.iter().any(|c| *c.attribute.base() == Attribute::Dimmer)
    }

    /// Zonder dimmerkanaal maar met kleurmenging (zoals een RGB-par) krijgt de
    /// armatuur een virtuele dimmer die de kleuren schaalt.
    pub fn virtual_dimmer(&self) -> bool {
        !self.has_dimmer() && self.channels.iter().any(|c| c.attribute.is_color_mix())
    }

    /// Attributen die de programmer kan zetten, inclusief een virtuele dimmer.
    pub fn controls(&self) -> Vec<Attribute> {
        let mut a = self.attributes();
        if self.virtual_dimmer() {
            a.insert(0, Attribute::Dimmer);
        }
        a
    }

    /// Beginwaarde van een attribuut.
    pub fn default_of(&self, attr: &Attribute) -> u16 {
        if *attr == Attribute::Dimmer && self.virtual_dimmer() {
            return 0;
        }
        if attr.pixel().is_some() && *attr.base() == Attribute::Dimmer {
            return FULL;
        }
        self.channels
            .iter()
            .find(|c| c.attribute.base() == attr.base() && !c.fine)
            .map_or(0, |c| c.default)
    }

    /// Benoemde bereiken van een attribuut (bijv. de gobo's).
    pub fn ranges_of(&self, attr: &Attribute) -> &[Range] {
        self.channels
            .iter()
            .find(|c| c.attribute.base() == attr.base() && !c.fine)
            .map_or(&[], |c| c.ranges.as_slice())
    }

    /// Heeft deze modus een rookkanaal?
    pub fn has_fog(&self) -> bool {
        self.channels.iter().any(|c| c.attribute == Attribute::Fog)
    }

    /// Is dit attribuut 16 bits (heeft het een fijn-kanaal)?
    pub fn is_16bit(&self, attr: &Attribute) -> bool {
        self.channels.iter().any(|c| c.attribute.base() == attr.base() && c.fine)
    }
}

/// Wat een stuk van een kanaal doet: de shutter of het draaien van de gobo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZoneKind {
    Open,
    Closed,
    Strobe,
    /// Stilstaan op een hoek.
    Index,
    Stop,
    Cw,
    Ccw,
}

/// Een bereik (8-bits DMX, beide grenzen horen erbij) met wat het doet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub from: u8,
    pub to: u8,
    pub what: ZoneKind,
}

/// Hoeken (graden) en standen uit het profiel, voor de 3D-weergave. 0 of leeg
/// = onbekend.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Optics {
    pub pan: u16,
    pub tilt: u16,
    /// Kleinste en grootste bundelhoek van de lens.
    pub beam: [u16; 2],
    /// Bundelhoek bij zoom 0 en bij zoom vol.
    pub zoom: [u16; 2],
    pub shutter: Vec<Zone>,
    pub gobo_rotation: Vec<Zone>,
}

impl Optics {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Een armatuurtype, met een of meer modi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureType {
    /// Unieke sleutel, bijv. "eurolite/led-tmh-7" of "sterklicht/dimmer".
    pub key: String,
    pub manufacturer: String,
    pub name: String,
    /// Bijv. "Moving Head", "Color Changer", "Dimmer".
    #[serde(default)]
    pub categories: Vec<String>,
    pub modes: Vec<Mode>,
    #[serde(default, skip_serializing_if = "Optics::is_empty")]
    pub optics: Optics,
}

/// Wat voor rookmachine een armatuur is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmokeKind {
    /// Rookmachine: stoten, en vanzelf uit na de maximale duur.
    Smoke,
    /// Hazer: mag lang aan blijven.
    Haze,
    /// Allebei (bijv. een machine die rook en haze kan).
    Both,
}

impl FixtureType {
    /// Rookmachine of hazer, als de modus een rookkanaal heeft.
    pub fn smoke_kind(&self, mode: &Mode) -> Option<SmokeKind> {
        if !mode.has_fog() {
            return None;
        }
        let has = |c: &str| self.categories.iter().any(|x| x == c);
        Some(match (has("Smoke"), has("Hazer")) {
            (true, true) => SmokeKind::Both,
            (false, true) => SmokeKind::Haze,
            _ => SmokeKind::Smoke,
        })
    }
}

impl FixtureType {
    pub fn mode(&self, name: &str) -> Option<&Mode> {
        self.modes.iter().find(|m| m.name == name)
    }

    pub fn is_moving_head(&self) -> bool {
        self.categories.iter().any(|c| c.eq_ignore_ascii_case("Moving Head"))
            || self.modes.iter().any(|m| {
                m.channels.iter().any(|c| c.attribute == Attribute::Pan)
                    && m.channels.iter().any(|c| c.attribute == Attribute::Tilt)
            })
    }
}

impl FixtureType {
    /// Controleert een zelfgemaakt (of gewijzigd) type. Geeft een uitleg bij een fout.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err(tr("geef het armatuur een naam", "give the fixture a name").into());
        }
        if self.modes.is_empty() {
            return Err(tr(
                "een armatuur heeft minstens één modus nodig",
                "a fixture needs at least one mode",
            )
            .into());
        }
        for (i, m) in self.modes.iter().enumerate() {
            let mname = if m.name.trim().is_empty() {
                tr!("modus {}" => "mode {}", i + 1)
            } else {
                m.name.clone()
            };
            if m.name.trim().is_empty() {
                return Err(tr!("{mname} heeft geen naam" => "{mname} has no name"));
            }
            if self.modes[..i].iter().any(|x| x.name == m.name) {
                return Err(
                    tr!("er zijn twee modi met de naam \"{}\"" => "there are two modes named \"{}\"", m.name),
                );
            }
            if m.channels.is_empty() {
                return Err(
                    tr!("modus \"{mname}\" heeft nog geen kanalen" => "mode \"{mname}\" has no channels yet"),
                );
            }
            if m.channels.len() > 512 {
                return Err(
                    tr!("modus \"{mname}\" heeft meer dan 512 kanalen" => "mode \"{mname}\" has more than 512 channels"),
                );
            }
            for (k, c) in m.channels.iter().enumerate() {
                let label = tr!("kanaal {} van \"{mname}\"" => "channel {} of \"{mname}\"", k + 1);
                if c.name.trim().is_empty() {
                    return Err(tr!("{label} heeft geen naam" => "{label} has no name"));
                }
                if let Attribute::Other(n) = &c.attribute {
                    if n.trim().is_empty() {
                        return Err(
                            tr!("{label}: geef de functie een naam" => "{label}: give the function a name"),
                        );
                    }
                }
                let earlier = &m.channels[..k];
                let same = |x: &&Channel| x.attribute == c.attribute;
                if c.fine {
                    if !earlier.iter().any(|x| same(&x) && !x.fine) {
                        return Err(tr!(
                            "{label} is een fijn-kanaal, maar er staat geen grof kanaal voor {} vóór" => "{label} is a fine channel, but there is no coarse channel for {} before it",
                            c.attribute.label()
                        ));
                    }
                    if earlier.iter().any(|x| same(&x) && x.fine) {
                        return Err(tr!(
                            "{label}: {} heeft al een fijn-kanaal" => "{label}: {} already has a fine channel",
                            c.attribute.label()
                        ));
                    }
                } else if earlier.iter().any(|x| same(&x) && !x.fine)
                    // Deze gaan samen met de lamp mee (zie `gdtf` en `ofl`).
                    && !matches!(c.attribute, Attribute::Dimmer | Attribute::Fog)
                {
                    return Err(tr!(
                        "{label}: {} komt twee keer voor (maak er een fijn-kanaal van, of kies een andere functie)" => "{label}: {} appears twice (make it a fine channel, or choose another function)",
                        c.attribute.label()
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Maakt een sleutel voor een eigen armatuur, bijv. "eigen/acme-par-7".
pub fn custom_key(manufacturer: &str, name: &str) -> String {
    let mut slug = String::new();
    for c in format!("{manufacturer} {name}").to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    format!("eigen/{}", if slug.is_empty() { "armatuur" } else { slug })
}

fn ch(name: &str, attribute: Attribute, default: u16) -> Channel {
    Channel { name: name.into(), attribute, fine: false, default, ranges: Vec::new(), start: 0 }
}

fn builtin(key: &str, name: &str, category: &str, channels: Vec<Channel>) -> FixtureType {
    FixtureType {
        key: format!("sterklicht/{key}"),
        manufacturer: tr("Algemeen", "Generic").into(),
        name: name.into(),
        optics: Optics::default(),
        categories: vec![category.into()],
        modes: vec![Mode::new(format!("{}-kanaals", channels.len()), channels)],
    }
}

/// Volgorde van de kleuren in een ledstrip, zoals op de strip of controller staat.
pub const STRIP_ORDERS: [&str; 8] = ["RGB", "GRB", "BRG", "RBG", "GBR", "BGR", "RGBW", "GRBW"];

/// Maakt een ledstrip (of pixelbar) van `pixels` pixels met een kleurvolgorde
/// zoals "GRB", `length_cm` lang.
pub fn strip_type(pixels: u16, order: &str, length_cm: u16) -> Result<FixtureType, String> {
    if !STRIP_ORDERS.contains(&order) {
        return Err(
            tr!("onbekende kleurvolgorde \"{order}\"" => "unknown colour order \"{order}\""),
        );
    }
    let max = 512 / order.len() as u16;
    if !(2..=max).contains(&pixels) {
        return Err(tr!(
            "een strip met {order} heeft 2 tot {max} pixels per universe; is hij langer, patch dan meer stukken" => "a strip with {order} has 2 to {max} pixels per universe; if it is longer, patch more sections"
        ));
    }
    if !(1..=10_000).contains(&length_cm) {
        return Err(
            tr("de lengte gaat van 1 cm tot 100 m", "the length goes from 1 cm to 100 m").into()
        );
    }
    let mut channels = Vec::new();
    for n in 1..=pixels {
        for c in order.chars() {
            let (a, name) = match c {
                'R' => (Attribute::Red, tr("Rood", "Red")),
                'G' => (Attribute::Green, tr("Groen", "Green")),
                'B' => (Attribute::Blue, tr("Blauw", "Blue")),
                _ => (Attribute::White, tr("Wit", "White")),
            };
            channels.push(ch(&format!("{name} {n}"), a.at_pixel(n), FULL));
        }
    }
    let meters = format!("{}", length_cm as f32 / 100.0).replace('.', tr(",", "."));
    let mut mode = Mode::new(format!("{}-kanaals", channels.len()), channels);
    mode.width_cm = length_cm;
    Ok(FixtureType {
        optics: Default::default(),
        key: format!("strip/{pixels}-{}-{length_cm}", order.to_lowercase()),
        manufacturer: tr("Ledstrip", "LED strip").into(),
        name: tr!("Ledstrip {pixels} px {order}, {meters} m" => "LED strip {pixels} px {order}, {meters} m"),
        categories: vec!["Pixel Bar".into()],
        modes: vec![mode],
    })
}

/// Ingebouwde profielen, voor als er geen OFL-profiel nodig is.
pub fn builtin_types() -> Vec<FixtureType> {
    use Attribute::*;
    vec![
        builtin("dimmer", "Dimmer", "Dimmer", vec![ch("Dimmer", Dimmer, 0)]),
        builtin(
            "rgb",
            "LED RGB",
            "Color Changer",
            vec![
                ch(tr("Rood", "Red"), Red, FULL),
                ch(tr("Groen", "Green"), Green, FULL),
                ch(tr("Blauw", "Blue"), Blue, FULL),
            ],
        ),
        builtin(
            "rgbw",
            "LED RGBW",
            "Color Changer",
            vec![
                ch(tr("Rood", "Red"), Red, FULL),
                ch(tr("Groen", "Green"), Green, FULL),
                ch(tr("Blauw", "Blue"), Blue, FULL),
                ch(tr("Wit", "White"), White, FULL),
            ],
        ),
        builtin(
            "drgb",
            "LED dimmer + RGB",
            "Color Changer",
            vec![
                ch("Dimmer", Dimmer, 0),
                ch(tr("Rood", "Red"), Red, FULL),
                ch(tr("Groen", "Green"), Green, FULL),
                ch(tr("Blauw", "Blue"), Blue, FULL),
            ],
        ),
        builtin(
            "rook-1",
            tr("Rookmachine", "Smoke machine"),
            "Smoke",
            vec![ch(tr("Rook", "Smoke"), Fog, 0)],
        ),
        builtin(
            "rook-2",
            tr("Rookmachine met ventilator", "Smoke machine with fan"),
            "Smoke",
            vec![ch(tr("Rook", "Smoke"), Fog, 0), ch(tr("Ventilator", "Fan speed"), Fan, 0)],
        ),
        builtin(
            "hazer-2",
            "Hazer",
            "Hazer",
            vec![ch("Haze", Fog, 0), ch(tr("Ventilator", "Fan speed"), Fan, 0)],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribuutsleutels_heen_en_terug() {
        for (a, ..) in NAMED {
            assert_eq!(a.key().parse::<Attribute>().unwrap(), *a);
        }
        let o = Attribute::Other("Macro".into());
        assert_eq!(o.key(), "other:Macro");
        assert_eq!("other:Macro".parse::<Attribute>().unwrap(), o);
        assert!("bestaatniet".parse::<Attribute>().is_err());
        assert_eq!(serde_json::to_string(&Attribute::Pan).unwrap(), r#""pan""#);
    }

    #[test]
    fn strip_heeft_pixels_met_een_plek() {
        let t = strip_type(60, "GRB", 200).unwrap();
        t.check().unwrap();
        let m = &t.modes[0];
        assert_eq!((m.footprint(), m.pixel_count()), (180, 60));
        assert_eq!(m.channels[3].attribute, Attribute::Green.at_pixel(2));
        assert_eq!(m.channels[3].attribute.key(), "px2:green");
        assert_eq!("px2:green".parse::<Attribute>().unwrap(), m.channels[3].attribute);
        for wrong in ["px0:red", "px1:pan", "px1:px2:red", "pxa:red"] {
            assert!(wrong.parse::<Attribute>().is_err(), "{wrong}");
        }
        use Attribute::*;
        assert_eq!(m.controls(), [Dimmer, Green, Red, Blue], "de lamp als geheel");
        assert!(m.has(&Red.at_pixel(60)) && !m.has(&Red.at_pixel(61)) && !m.has(&Pan));
        let o = m.pixel_offsets();
        assert!((o[0][0] + 0.9833).abs() < 0.001 && (o[59][0] - 0.9833).abs() < 0.001);
        assert!(strip_type(171, "RGB", 100).is_err());
        assert!(strip_type(128, "RGBW", 100).is_ok());
        assert!(strip_type(10, "XYZ", 100).is_err());
    }

    #[test]
    fn rgb_krijgt_een_virtuele_dimmer() {
        let types = builtin_types();
        let rgb = &types[1].modes[0];
        assert!(rgb.virtual_dimmer());
        assert_eq!(rgb.controls()[0], Attribute::Dimmer);
        assert_eq!(rgb.default_of(&Attribute::Dimmer), 0);
        assert_eq!(rgb.default_of(&Attribute::Red), FULL);
        let drgb = &types[3].modes[0];
        assert!(!drgb.virtual_dimmer());
        assert_eq!(drgb.controls().len(), 4);
    }
}
