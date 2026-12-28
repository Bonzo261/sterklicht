//! Instellingen die bewaard blijven tussen twee keer opstarten.
//!
//! Ze staan in een leesbaar JSON-bestand:
//! - Windows: `%APPDATA%\Sterklicht\instellingen.json`
//! - Linux: `~/.config/Sterklicht/instellingen.json`

use std::fs;
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

/// Waar DMX naartoe gaat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    /// Aantal universes. Alleen universes met lampen gaan het netwerk op.
    pub universes: u16,
    /// IP van de netwerkkaart die naar de nodes gaat; `None` = automatisch.
    pub interface: Option<Ipv4Addr>,
    /// Art-Net aan of uit.
    pub artnet: bool,
    /// Art-Net rechtstreeks naar deze nodes; leeg = broadcast op de gekozen kaart.
    /// Tot en met 0.8.0 was dit `artnet_target`, met één adres of niets.
    #[serde(alias = "artnet_target", deserialize_with = "artnet_nodes")]
    pub artnet_nodes: Vec<ArtNetNode>,
    /// sACN aan of uit.
    pub sacn: bool,
    /// sACN naar één node; `None` = multicast.
    pub sacn_target: Option<Ipv4Addr>,
    /// USB-DMX-adapters die rechtstreeks aan deze computer hangen.
    pub usb: Vec<UsbDmx>,
}

/// Eén Art-Net-node die zijn pakketten rechtstreeks krijgt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtNetNode {
    pub ip: Ipv4Addr,
    /// Sterklicht-universes voor deze node; leeg = allemaal.
    #[serde(default)]
    pub universes: Vec<u16>,
}

impl From<Ipv4Addr> for ArtNetNode {
    fn from(ip: Ipv4Addr) -> Self {
        Self { ip, universes: Vec::new() }
    }
}

/// Leest de lijst met nodes, en ook de oude vorm: één adres of `null`.
fn artnet_nodes<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ArtNetNode>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Nodes(Vec<ArtNetNode>),
        One(Ipv4Addr),
    }
    Ok(match Option::<Stored>::deserialize(d)? {
        Some(Stored::Nodes(list)) => list,
        Some(Stored::One(ip)) => vec![ip.into()],
        None => Vec::new(),
    })
}

/// Eén USB-DMX-adapter en de universe die eruit komt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbDmx {
    /// `udmx` (de eerste uDMX), `udmx:<serienummer>`, `mdmx:1` of `mdmx:2`
    /// (aansluiting van een NX-DMX), `umx2:1` of `umx2:2` (UMX2), of een seriële poort zoals `COM3` of
    /// `/dev/ttyUSB0`.
    pub port: String,
    pub kind: sterklicht_output::UsbKind,
    /// Sterklicht-universe, vanaf 1.
    pub universe: u16,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            universes: 2,
            interface: None,
            artnet: true,
            artnet_nodes: Vec::new(),
            sacn: false,
            sacn_target: None,
            usb: Vec::new(),
        }
    }
}

/// Taal van alle schermen, tablets en meldingen (Beheer > Programma).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Nl,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::Nl => "nl",
            Language::En => "en",
        }
    }

    /// Meldingen van het programma zelf voortaan in deze taal.
    pub fn activate(self) {
        sterklicht_lang::set_english(self == Language::En);
    }
}

/// Alle bewaarde instellingen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub network: NetworkSettings,
    /// Functies op andere MIDI-apparaten (geleerd in Beheer).
    pub midi: Vec<crate::midi::Mapping>,
    /// Eigen functies op de BCF2000 (gekozen in Beheer > Bediening).
    pub bcf2000: Vec<crate::surface::PanelAssign>,
    /// Welke MIDI-berichten de BCF2000 stuurt (standaard: fabrieksindeling preset 1).
    pub bcf2000_midi: crate::surface::PanelMidi,
    /// Stream Deck: helderheid en eigen indeling (Beheer > Bediening).
    pub streamdeck: crate::deck::DeckSettings,
    /// Elation MIDIcon: poort en eigen indeling (Beheer > Bediening).
    pub midicon: crate::midicon::MidiconSettings,
    /// Tijdcode en triggers van buitenaf (OSC, MIDI Show Control).
    pub time: crate::timecode::TimeSettings,
    /// Gekoppelde OSC-apps en andere OSC-apparaten.
    pub osc_devices: Vec<crate::oscapp::OscDevice>,
    /// Meeluisteren met de muziek, voor effecten op de maat.
    pub music: crate::music::MusicSettings,
    /// Ook bereikbaar vanaf andere apparaten in het netwerk (tablet).
    /// Werkt na opnieuw starten.
    pub remote: bool,
    /// Reservecomputer: rol en koppeling (Beheer > Reservecomputer).
    pub reserve: crate::reserve::ReserveSettings,
    /// Telefoon-app: de pc waar de shows vandaan komen.
    pub phone: crate::phone::PhoneSettings,
    /// Goedgekeurde tablets.
    pub devices: Vec<crate::pairing::Device>,
}

/// Standaardlocatie van het instellingenbestand.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Sterklicht").join("instellingen.json"))
}

/// Leest de instellingen. Ontbreekt het bestand of is het beschadigd, dan
/// gelden de standaardinstellingen; een beschadigd bestand wordt gemeld.
pub fn load(path: &Path) -> Settings {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!(
                "Instellingen in {} zijn onleesbaar ({e}); standaard gebruikt",
                path.display()
            );
            Settings::default()
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => {
            log::warn!("Kan {} niet lezen ({e}); standaard gebruikt", path.display());
            Settings::default()
        }
    }
}

/// Zet de bewaarde taal aan, voor meldingen vóór het starten.
pub fn load_language() {
    if let Some(p) = default_path() {
        load(&p).language.activate();
    }
}

/// Kiest de taal voor de volgende start (de telefoon volgt de taal van Android).
pub fn choose_language(english: bool) {
    let Some(p) = default_path() else { return };
    let mut s = load(&p);
    let language = if english { Language::En } else { Language::Nl };
    if s.language != language {
        s.language = language;
        if let Err(e) = save(&p, &s) {
            log::warn!("Taal niet bewaard: {e}");
        }
    }
}

/// Bewaart de instellingen. Schrijft eerst naar een tijdelijk bestand, zodat
/// een stroomstoring halverwege nooit een half bestand achterlaat.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    sterklicht_show::file::write_synced(&tmp, text.as_bytes())?;
    fs::rename(&tmp, path)?;
    sterklicht_show::file::sync_dir(path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sterklicht-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("sub").join("instellingen.json")
    }

    #[test]
    fn opslaan_en_teruglezen() {
        let path = temp_file("roundtrip");
        let s = Settings {
            network: NetworkSettings {
                universes: 4,
                interface: Some(Ipv4Addr::new(2, 0, 0, 1)),
                artnet: true,
                artnet_nodes: vec![
                    Ipv4Addr::new(2, 0, 0, 10).into(),
                    ArtNetNode { ip: Ipv4Addr::new(2, 0, 0, 11), universes: vec![2, 3] },
                ],
                sacn: true,
                sacn_target: None,
                usb: vec![UsbDmx {
                    port: "udmx".into(),
                    kind: sterklicht_output::UsbKind::Udmx,
                    universe: 1,
                }],
            },
            ..Default::default()
        };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"2.0.0.1\""), "IP-adressen staan leesbaar in het bestand");
    }

    #[test]
    fn ontbrekend_of_kapot_bestand_geeft_standaard() {
        let path = temp_file("missing");
        assert_eq!(load(&path), Settings::default());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ dit is geen json").unwrap();
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn oude_instelling_met_een_node_blijft_werken() {
        let read = |target: &str| {
            let text = format!(r#"{{"network":{{"artnet":true,"artnet_target":{target}}}}}"#);
            serde_json::from_str::<Settings>(&text).unwrap().network.artnet_nodes
        };
        assert_eq!(read(r#""2.0.0.10""#), [Ipv4Addr::new(2, 0, 0, 10).into()]);
        assert_eq!(read("null"), [], "broadcast blijft broadcast");
    }

    #[test]
    fn ontbrekende_velden_krijgen_standaard() {
        let s: Settings = serde_json::from_str(r#"{"network":{"sacn":true}}"#).unwrap();
        assert!(s.network.sacn);
        assert!(s.network.artnet, "Art-Net staat standaard aan");
    }
}
