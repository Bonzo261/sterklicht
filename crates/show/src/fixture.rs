//! Armatuurtypen: welke kanalen een lamp heeft en wat ze doen.
//!
//! Elk kanaal hoort bij een [`Attribute`], zoals intensiteit, rood of pan. De
//! programmer en de cuelijst werken alleen met attributen; pas bij de uitvoer
//! worden die omgezet naar DMX-kanalen. Waarden zijn altijd 16 bits
//! (0..=65535), zodat pan en tilt met een fijn-kanaal nauwkeurig kunnen.

use std::fmt;
use std::str::FromStr;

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

const NAMED: &[(Attribute, &str, &str)] = &[
    (Attribute::Dimmer, "dimmer", "Intensiteit"),
    (Attribute::Red, "red", "Rood"),
    (Attribute::Green, "green", "Groen"),
    (Attribute::Blue, "blue", "Blauw"),
    (Attribute::White, "white", "Wit"),
    (Attribute::Amber, "amber", "Amber"),
    (Attribute::Uv, "uv", "UV"),
    (Attribute::Cyan, "cyan", "Cyaan"),
    (Attribute::Magenta, "magenta", "Magenta"),
    (Attribute::Yellow, "yellow", "Geel"),
    (Attribute::ColorWheel, "color_wheel", "Kleurenwiel"),
    (Attribute::Pan, "pan", "Pan"),
    (Attribute::Tilt, "tilt", "Tilt"),
    (Attribute::Gobo, "gobo", "Gobo"),
    (Attribute::GoboRotation, "gobo_rotation", "Gobo draaien"),
    (Attribute::Shutter, "shutter", "Shutter/strobe"),
    (Attribute::Zoom, "zoom", "Zoom"),
    (Attribute::Focus, "focus", "Focus"),
    (Attribute::Iris, "iris", "Iris"),
    (Attribute::Prism, "prism", "Prisma"),
    (Attribute::Speed, "speed", "Snelheid"),
    (Attribute::Fog, "fog", "Rook"),
    (Attribute::Fan, "fan", "Ventilator"),
];

impl Attribute {
    /// Sleutel zoals in het show-bestand, bijv. `"pan"` of `"other:Macro"`.
    pub fn key(&self) -> String {
        match self {
            Attribute::Other(name) => format!("other:{name}"),
            a => NAMED.iter().find(|(x, _, _)| x == a).map(|(_, k, _)| k.to_string()).unwrap(),
        }
    }

    /// Naam voor op het scherm.
    pub fn label(&self) -> String {
        match self {
            Attribute::Other(name) => name.clone(),
            a => NAMED.iter().find(|(x, _, _)| x == a).map(|(_, _, l)| l.to_string()).unwrap(),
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
        }
    }

    /// Kleurmengkanalen die met een "virtuele dimmer" mee worden geschaald.
    pub fn is_color_mix(&self) -> bool {
        use Attribute::*;
        matches!(self, Red | Green | Blue | White | Amber | Uv | Cyan | Magenta | Yellow)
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
        NAMED
            .iter()
            .find(|(_, k, _)| *k == s)
            .map(|(a, _, _)| a.clone())
            .ok_or_else(|| format!("onbekend attribuut: {s}"))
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
}

impl Mode {
    /// Aantal DMX-kanalen.
    pub fn footprint(&self) -> u16 {
        self.channels.len() as u16
    }

    /// Alle attributen, in de volgorde van de kanalen, zonder dubbele.
    pub fn attributes(&self) -> Vec<Attribute> {
        let mut out: Vec<Attribute> = Vec::new();
        for c in &self.channels {
            if !out.contains(&c.attribute) {
                out.push(c.attribute.clone());
            }
        }
        out
    }

    /// Heeft deze modus een echt dimmerkanaal?
    pub fn has_dimmer(&self) -> bool {
        self.channels.iter().any(|c| c.attribute == Attribute::Dimmer)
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
        self.channels.iter().find(|c| &c.attribute == attr && !c.fine).map_or(0, |c| c.default)
    }

    /// Benoemde bereiken van een attribuut (bijv. de gobo's).
    pub fn ranges_of(&self, attr: &Attribute) -> &[Range] {
        self.channels
            .iter()
            .find(|c| &c.attribute == attr && !c.fine)
            .map_or(&[], |c| c.ranges.as_slice())
    }

    /// Heeft deze modus een rookkanaal?
    pub fn has_fog(&self) -> bool {
        self.channels.iter().any(|c| c.attribute == Attribute::Fog)
    }

    /// Is dit attribuut 16 bits (heeft het een fijn-kanaal)?
    pub fn is_16bit(&self, attr: &Attribute) -> bool {
        self.channels.iter().any(|c| &c.attribute == attr && c.fine)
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
            return Err("geef het armatuur een naam".into());
        }
        if self.modes.is_empty() {
            return Err("een armatuur heeft minstens één modus nodig".into());
        }
        for (i, m) in self.modes.iter().enumerate() {
            let mname =
                if m.name.trim().is_empty() { format!("modus {}", i + 1) } else { m.name.clone() };
            if m.name.trim().is_empty() {
                return Err(format!("{mname} heeft geen naam"));
            }
            if self.modes[..i].iter().any(|x| x.name == m.name) {
                return Err(format!("er zijn twee modi met de naam \"{}\"", m.name));
            }
            if m.channels.is_empty() {
                return Err(format!("modus \"{mname}\" heeft nog geen kanalen"));
            }
            if m.channels.len() > 512 {
                return Err(format!("modus \"{mname}\" heeft meer dan 512 kanalen"));
            }
            for (k, c) in m.channels.iter().enumerate() {
                let label = format!("kanaal {} van \"{mname}\"", k + 1);
                if c.name.trim().is_empty() {
                    return Err(format!("{label} heeft geen naam"));
                }
                if let Attribute::Other(n) = &c.attribute {
                    if n.trim().is_empty() {
                        return Err(format!("{label}: geef de functie een naam"));
                    }
                }
                let earlier = &m.channels[..k];
                let same = |x: &&Channel| x.attribute == c.attribute;
                if c.fine {
                    if !earlier.iter().any(|x| same(&x) && !x.fine) {
                        return Err(format!(
                            "{label} is een fijn-kanaal, maar er staat geen grof kanaal voor {} vóór",
                            c.attribute.label()
                        ));
                    }
                    if earlier.iter().any(|x| same(&x) && x.fine) {
                        return Err(format!(
                            "{label}: {} heeft al een fijn-kanaal",
                            c.attribute.label()
                        ));
                    }
                } else if earlier.iter().any(|x| same(&x) && !x.fine) {
                    return Err(format!(
                        "{label}: {} komt twee keer voor (maak er een fijn-kanaal van, of kies een andere functie)",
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
        manufacturer: "Algemeen".into(),
        name: name.into(),
        optics: Optics::default(),
        categories: vec![category.into()],
        modes: vec![Mode { name: format!("{}-kanaals", channels.len()), channels }],
    }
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
            vec![ch("Rood", Red, FULL), ch("Groen", Green, FULL), ch("Blauw", Blue, FULL)],
        ),
        builtin(
            "rgbw",
            "LED RGBW",
            "Color Changer",
            vec![
                ch("Rood", Red, FULL),
                ch("Groen", Green, FULL),
                ch("Blauw", Blue, FULL),
                ch("Wit", White, FULL),
            ],
        ),
        builtin(
            "drgb",
            "LED dimmer + RGB",
            "Color Changer",
            vec![
                ch("Dimmer", Dimmer, 0),
                ch("Rood", Red, FULL),
                ch("Groen", Green, FULL),
                ch("Blauw", Blue, FULL),
            ],
        ),
        builtin("rook-1", "Rookmachine", "Smoke", vec![ch("Rook", Fog, 0)]),
        builtin(
            "rook-2",
            "Rookmachine met ventilator",
            "Smoke",
            vec![ch("Rook", Fog, 0), ch("Ventilator", Fan, 0)],
        ),
        builtin("hazer-2", "Hazer", "Hazer", vec![ch("Haze", Fog, 0), ch("Ventilator", Fan, 0)]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribuutsleutels_heen_en_terug() {
        for (a, _, _) in NAMED {
            assert_eq!(a.key().parse::<Attribute>().unwrap(), *a);
        }
        let o = Attribute::Other("Macro".into());
        assert_eq!(o.key(), "other:Macro");
        assert_eq!("other:Macro".parse::<Attribute>().unwrap(), o);
        assert!("bestaatniet".parse::<Attribute>().is_err());
        assert_eq!(serde_json::to_string(&Attribute::Pan).unwrap(), r#""pan""#);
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
