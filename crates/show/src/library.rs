//! De ingebouwde armatuurbibliotheek: een kopie van de Open Fixture Library.
//!
//! De profielen komen uit <https://github.com/OpenLightingProject/open-fixture-library>
//! (MIT-licentie, © Florian & Felix Edelmann en de bijdragers). Een momentopname
//! zit in het programma ingebakken (`ofl/bibliotheek.json.gz`). Een nieuwere
//! versie maak je met [`Library::from_ofl_zip`] uit de zip van GitHub; het
//! programma bewaart die dan als bundel in de gegevensmap.
//!
//! Een bundel is gzip-JSON: `{ version, manufacturers: {sleutel: naam},
//! fixtures: {"merk/armatuur": "<OFL-json>"}, redirects: {...} }`.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fixture::FixtureType;
use crate::ofl;

/// De momentopname die in het programma zit.
pub const BUNDLED: &[u8] = include_bytes!("../ofl/bibliotheek.json.gz");

/// Hoeveel een bundel of zip uitgepakt mag zijn (beveiliging tegen rare bestanden).
const MAX_UNPACKED: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Bundle {
    /// Bijv. "2026-12-07".
    version: String,
    manufacturers: BTreeMap<String, String>,
    fixtures: BTreeMap<String, String>,
    /// Oude of andere-merk-sleutel → echte sleutel, met de naam die erbij hoort.
    #[serde(default)]
    redirects: BTreeMap<String, Redirect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Redirect {
    name: String,
    to: String,
}

/// Eén regel in de zoeklijst.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub key: String,
    pub manufacturer: String,
    pub name: String,
    pub categories: Vec<String>,
    /// Per modus de naam en het aantal kanalen.
    pub modes: Vec<(String, u16)>,
    /// Bij een doorverwijzing (zelfde lamp onder een ander merk): de echte sleutel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

/// De zoeklijst die naar de schermen gaat.
#[derive(Debug, Clone, Serialize)]
pub struct Index {
    pub version: String,
    pub entries: Vec<Entry>,
    /// Profielen die we (nog) niet kunnen lezen, zoals pixel-armaturen.
    pub skipped: usize,
}

#[derive(Debug)]
pub struct Library {
    bundle: Bundle,
    index: Index,
}

impl Library {
    /// De ingebouwde momentopname.
    pub fn bundled() -> Self {
        Self::from_bundle(BUNDLED).expect("ingebouwde bibliotheek is leesbaar")
    }

    /// Lees een bundel (gzip-JSON) zoals [`Library::to_bundle`] hem schrijft.
    pub fn from_bundle(gz: &[u8]) -> Result<Self, String> {
        let mut text = String::new();
        flate2::read::GzDecoder::new(gz)
            .take(MAX_UNPACKED)
            .read_to_string(&mut text)
            .map_err(|e| tr!("bibliotheek niet leesbaar: {e}" => "library not readable: {e}"))?;
        let bundle: Bundle = serde_json::from_str(&text)
            .map_err(|e| tr!("bibliotheek niet leesbaar: {e}" => "library not readable: {e}"))?;
        Ok(Self::new(bundle))
    }

    /// Maak de bibliotheek uit de zip van de OFL-repository op GitHub
    /// (knop Code › Download ZIP). `version` komt in de lijst te staan.
    pub fn from_ofl_zip(bytes: &[u8], version: &str) -> Result<Self, String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|e| tr!("dit is geen zip-bestand: {e}" => "this is not a zip file: {e}"))?;
        let mut bundle = Bundle { version: version.to_string(), ..Default::default() };
        let mut total = 0u64;
        for i in 0..zip.len() {
            let mut f = zip
                .by_index(i)
                .map_err(|e| tr!("zip niet leesbaar: {e}" => "zip not readable: {e}"))?;
            if !f.is_file() {
                continue;
            }
            // "open-fixture-library-master/fixtures/robe/robin-600.json" → ["robe", "robin-600.json"]
            let Some(path) = f.enclosed_name() else { continue };
            let parts: Vec<String> =
                path.iter().map(|p| p.to_string_lossy().into_owned()).collect();
            let Some(pos) = parts.iter().position(|p| p == "fixtures") else { continue };
            let rest = &parts[pos + 1..];
            let is_manufacturers = rest == ["manufacturers.json"];
            if !(is_manufacturers || rest.len() == 2 && rest[1].ends_with(".json")) {
                continue;
            }
            total += f.size();
            if total > MAX_UNPACKED {
                return Err(tr("zip is te groot", "zip is too large").into());
            }
            let mut text = String::new();
            f.read_to_string(&mut text)
                .map_err(|e| tr!("zip niet leesbaar: {e}" => "zip not readable: {e}"))?;
            let v: Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if is_manufacturers {
                for (k, m) in v.as_object().into_iter().flatten() {
                    if let Some(name) = m["name"].as_str() {
                        bundle.manufacturers.insert(k.clone(), name.to_string());
                    }
                }
                continue;
            }
            let key = format!("{}/{}", rest[0], rest[1].trim_end_matches(".json"));
            if let Some(to) = v["redirectTo"].as_str() {
                let name = v["name"].as_str().unwrap_or(&key).to_string();
                bundle.redirects.insert(key, Redirect { name, to: to.to_string() });
            } else {
                // Zonder spaties en inspringen: scheelt de helft.
                bundle.fixtures.insert(key, v.to_string());
            }
        }
        if bundle.fixtures.is_empty() {
            return Err(tr(
                "geen armaturen gevonden: is dit de zip van open-fixture-library?",
                "no fixtures found: is this the zip of open-fixture-library?",
            )
            .into());
        }
        Ok(Self::new(bundle))
    }

    /// Schrijf de bibliotheek als bundel (gzip-JSON).
    pub fn to_bundle(&self) -> Vec<u8> {
        let json = serde_json::to_vec(&self.bundle).unwrap_or_default();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        let _ = gz.write_all(&json);
        gz.finish().unwrap_or_default()
    }

    fn new(bundle: Bundle) -> Self {
        let mut entries = Vec::new();
        let mut skipped = 0;
        for key in bundle.fixtures.keys() {
            match parse(&bundle, key) {
                Ok(t) => entries.push(Entry {
                    key: key.clone(),
                    manufacturer: t.manufacturer,
                    name: t.name,
                    categories: t.categories,
                    modes: t.modes.iter().map(|m| (m.name.clone(), m.footprint())).collect(),
                    same_as: None,
                }),
                Err(_) => skipped += 1,
            }
        }
        for (key, r) in &bundle.redirects {
            let Some(target) = entries.iter().find(|e| e.key == r.to).cloned() else { continue };
            entries.push(Entry {
                key: key.clone(),
                manufacturer: manufacturer_name(&bundle, key),
                name: r.name.clone(),
                same_as: Some(r.to.clone()),
                ..target
            });
        }
        entries.sort_by(|a, b| {
            (a.manufacturer.to_lowercase(), a.name.to_lowercase())
                .cmp(&(b.manufacturer.to_lowercase(), b.name.to_lowercase()))
        });
        let index = Index { version: bundle.version.clone(), entries, skipped };
        Self { bundle, index }
    }

    pub fn version(&self) -> &str {
        &self.bundle.version
    }

    pub fn index(&self) -> &Index {
        &self.index
    }

    /// Het profiel met deze sleutel, klaar om aan de show toe te voegen.
    /// Een doorverwijzing geeft het profiel waar hij naar wijst.
    pub fn fixture(&self, key: &str) -> Result<FixtureType, String> {
        let key = self.bundle.redirects.get(key).map(|r| r.to.as_str()).unwrap_or(key);
        if !self.bundle.fixtures.contains_key(key) {
            return Err(
                tr!("\"{key}\" staat niet in de bibliotheek" => "\"{key}\" is not in the library"),
            );
        }
        parse(&self.bundle, key)
    }
}

fn manufacturer_name(bundle: &Bundle, key: &str) -> String {
    let m = key.split('/').next().unwrap_or("");
    bundle.manufacturers.get(m).cloned().unwrap_or_else(|| m.to_string())
}

fn parse(bundle: &Bundle, key: &str) -> Result<FixtureType, String> {
    let mut t = ofl::parse(&bundle.fixtures[key], key)?;
    t.key = key.to_string();
    t.manufacturer = manufacturer_name(bundle, key);
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip_with(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut out);
            let opt = zip::write::SimpleFileOptions::default();
            for (name, text) in files {
                z.start_file(*name, opt).unwrap();
                z.write_all(text.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        out.into_inner()
    }

    const PAR: &str = r#"{"name":"Par 7","categories":["Color Changer"],
        "availableChannels":{"Red":{"capability":{"type":"ColorIntensity","color":"Red"}},
        "Green":{"capability":{"type":"ColorIntensity","color":"Green"}},
        "Blue":{"capability":{"type":"ColorIntensity","color":"Blue"}}},
        "modes":[{"name":"3ch","channels":["Red","Green","Blue"]}]}"#;

    #[test]
    fn zip_wordt_bibliotheek_en_terug() {
        let zip = zip_with(&[
            (
                "ofl-master/fixtures/manufacturers.json",
                r#"{"$schema":"x","american-dj":{"name":"American DJ"},"other":{"name":"Other Brand"}}"#,
            ),
            ("ofl-master/fixtures/american-dj/par-7.json", PAR),
            (
                "ofl-master/fixtures/other/par-seven.json",
                r#"{"name":"Par Seven","redirectTo":"american-dj/par-7","reason":"SameAsDifferentBrand"}"#,
            ),
            ("ofl-master/fixtures/american-dj/kapot.json", r#"{"name":"Kapot"}"#),
            ("ofl-master/README.md", "hoi"),
        ]);
        let lib = Library::from_ofl_zip(&zip, "2026-12-07").unwrap();
        let idx = lib.index();
        assert_eq!(idx.skipped, 1);
        assert_eq!(idx.entries.len(), 2);
        assert_eq!(idx.entries[0].manufacturer, "American DJ");
        assert_eq!(idx.entries[0].modes, vec![("3ch".to_string(), 3)]);
        assert_eq!(idx.entries[1].manufacturer, "Other Brand");
        assert_eq!(idx.entries[1].same_as.as_deref(), Some("american-dj/par-7"));

        let t = lib.fixture("other/par-seven").unwrap();
        assert_eq!((t.key.as_str(), t.manufacturer.as_str()), ("american-dj/par-7", "American DJ"));
        assert!(lib.fixture("bestaat/niet").is_err());

        let again = Library::from_bundle(&lib.to_bundle()).unwrap();
        assert_eq!(again.version(), "2026-12-07");
        assert_eq!(again.index().entries, idx.entries);
    }

    #[test]
    fn verkeerde_zip_geeft_nette_fout() {
        assert!(Library::from_ofl_zip(b"geen zip", "x").unwrap_err().contains("geen zip"));
        let leeg = zip_with(&[("iets/anders.json", "{}")]);
        assert!(Library::from_ofl_zip(&leeg, "x").unwrap_err().contains("geen armaturen"));
    }

    #[test]
    fn alle_rookmachines_hebben_rook() {
        let lib = Library::bundled();
        let mut n = 0;
        for e in lib.index().entries.iter().filter(|e| {
            e.categories.iter().any(|c| c == "Smoke" || c == "Hazer") && e.same_as.is_none()
        }) {
            let t = lib.fixture(&e.key).unwrap();
            for m in &t.modes {
                assert!(t.smoke_kind(m).is_some(), "{} / {} heeft geen rookkanaal", e.key, m.name);
            }
            n += 1;
        }
        assert!(n >= 30, "maar {n} rookmachines");
    }

    #[test]
    fn ingebouwde_bibliotheek_is_bruikbaar() {
        let lib = Library::bundled();
        let idx = lib.index();
        assert!(idx.entries.len() > 400, "maar {} profielen", idx.entries.len());
        // Elk profiel in de lijst moet ook echt toe te voegen zijn.
        for e in &idx.entries {
            let t = lib.fixture(&e.key).unwrap();
            assert!(!t.modes.is_empty());
        }
    }
}
