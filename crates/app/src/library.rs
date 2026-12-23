//! De armatuurbibliotheek (Open Fixture Library) voor het tabblad Patch.
//!
//! Bij het starten nemen we de nieuwste van twee: de versie die in het
//! programma zit, of een bijgewerkte versie in de gegevensmap
//! (`ofl-bibliotheek.json.gz`, naast `instellingen.json`). Bijwerken kan via
//! internet (de zip van GitHub) of met een zip-bestand dat je zelf hebt
//! gedownload, bijvoorbeeld op een andere computer.

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use sterklicht_lang::tr;

use serde::Serialize;
use sterklicht_show::library::Library;
use sterklicht_show::FixtureType;

/// Waar "Bijwerken via internet" de nieuwste versie haalt.
pub const DOWNLOAD_URL: &str =
    "https://codeload.github.com/OpenLightingProject/open-fixture-library/zip/refs/heads/master";
const FILE_NAME: &str = "ofl-bibliotheek.json.gz";
const MAX_DOWNLOAD: u64 = 150 * 1024 * 1024;

/// Stand van de bibliotheek, voor het Beheer-scherm en de zoeklijst.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LibraryInfo {
    pub version: String,
    pub count: usize,
    pub skipped: usize,
    /// Ingebouwd (`false`) of later bijgewerkt (`true`).
    pub updated: bool,
    /// Er wordt nu bijgewerkt.
    pub busy: bool,
    /// Laatste fout bij bijwerken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

struct Loaded {
    lib: Library,
    /// De zoeklijst als JSON, één keer gemaakt.
    index_json: Arc<String>,
    updated: bool,
}

impl Loaded {
    fn new(lib: Library, updated: bool) -> Self {
        let index_json = Arc::new(serde_json::to_string(lib.index()).unwrap_or_default());
        Self { lib, index_json, updated }
    }
}

#[derive(Clone)]
pub struct LibraryCtl {
    current: Arc<RwLock<Loaded>>,
    path: Option<PathBuf>,
    busy: Arc<AtomicBool>,
    error: Arc<RwLock<Option<String>>>,
}

impl LibraryCtl {
    /// `dir` is de gegevensmap; zonder map wordt er niets bewaard.
    pub fn load(dir: Option<PathBuf>) -> Self {
        let path = dir.map(|d| d.join(FILE_NAME));
        let bundled = Library::bundled();
        let saved = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| {
            Library::from_bundle(&b)
                .map_err(|e| log::warn!("bijgewerkte bibliotheek niet leesbaar: {e}"))
                .ok()
        });
        let loaded = match saved {
            Some(s) if s.version() >= bundled.version() => Loaded::new(s, true),
            _ => Loaded::new(bundled, false),
        };
        Self {
            current: Arc::new(RwLock::new(loaded)),
            path,
            busy: Arc::new(AtomicBool::new(false)),
            error: Arc::new(RwLock::new(None)),
        }
    }

    pub fn info(&self) -> LibraryInfo {
        let cur = self.current.read().unwrap_or_else(|e| e.into_inner());
        let idx = cur.lib.index();
        LibraryInfo {
            version: idx.version.clone(),
            count: idx.entries.len(),
            skipped: idx.skipped,
            updated: cur.updated,
            busy: self.busy.load(Ordering::SeqCst),
            error: self.error.read().ok().and_then(|e| e.clone()),
        }
    }

    pub fn index_json(&self) -> Arc<String> {
        self.current.read().unwrap_or_else(|e| e.into_inner()).index_json.clone()
    }

    pub fn fixture(&self, key: &str) -> Result<FixtureType, String> {
        self.current.read().unwrap_or_else(|e| e.into_inner()).lib.fixture(key)
    }

    /// Neem de zip van open-fixture-library in gebruik en bewaar hem.
    pub fn install_zip(&self, bytes: &[u8], version: &str) -> Result<LibraryInfo, String> {
        let lib = Library::from_ofl_zip(bytes, version)?;
        if let Some(p) = &self.path {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let tmp = p.with_extension("tmp");
            std::fs::write(&tmp, lib.to_bundle())
                .and_then(|_| std::fs::rename(&tmp, p))
                .map_err(|e| tr!("kon de bibliotheek niet bewaren: {e}" => "could not save the library: {e}"))?;
        }
        log::info!("bibliotheek bijgewerkt: {} profielen", lib.index().entries.len());
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = Loaded::new(lib, true);
        Ok(self.info())
    }

    /// Begin met bijwerken. `false` als er al iemand bezig is.
    pub fn start(&self) -> bool {
        let started = !self.busy.swap(true, Ordering::SeqCst);
        if started {
            *self.error.write().unwrap_or_else(|e| e.into_inner()) = None;
        }
        started
    }

    /// Klaar met bijwerken (gelukt of niet).
    pub fn finish(&self, result: Result<LibraryInfo, String>) -> LibraryInfo {
        if let Err(e) = result {
            log::warn!("bibliotheek bijwerken mislukt: {e}");
            *self.error.write().unwrap_or_else(|e| e.into_inner()) = Some(e);
        }
        self.busy.store(false, Ordering::SeqCst);
        self.info()
    }
}

/// Download de nieuwste zip van GitHub (blokkeert; draai dit in een aparte thread).
pub fn download() -> Result<Vec<u8>, String> {
    let resp =
        ureq::get(DOWNLOAD_URL).timeout(std::time::Duration::from_secs(120)).call().map_err(
            |e| tr!("downloaden mislukt ({e}). Is deze computer verbonden met internet?" => "download failed ({e}). Is this computer connected to the internet?"),
        )?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_DOWNLOAD)
        .read_to_end(&mut bytes)
        .map_err(|e| tr!("downloaden afgebroken: {e}" => "download interrupted: {e}"))?;
    Ok(bytes)
}

/// Vandaag als "2026-12-07" (UTC), als versie van een bijgewerkte bibliotheek.
pub fn today() -> String {
    crate::show::timestamp(std::time::SystemTime::now())[..10].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingebouwd_zonder_map() {
        let ctl = LibraryCtl::load(None);
        let info = ctl.info();
        assert!(!info.updated && !info.busy && info.count > 400);
        assert!(ctl.index_json().contains("\"entries\""));
        assert!(ctl.start());
        assert!(!ctl.start(), "twee keer tegelijk bijwerken kan niet");
        let info = ctl.finish(Err("geen internet".into()));
        assert_eq!(info.error.as_deref(), Some("geen internet"));
        assert!(!info.busy);
    }

    #[test]
    fn bijgewerkte_versie_wordt_bewaard_en_gebruikt() {
        let dir = std::env::temp_dir().join(format!("sk-lib-{}", std::process::id()));
        let ctl = LibraryCtl::load(Some(dir.clone()));
        let key = ctl.current.read().unwrap().lib.index().entries[0].key.clone();
        // Een zip met één armatuur, met een "nieuwere" versie.
        let mut out = std::io::Cursor::new(Vec::new());
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(&mut out);
            let opt = zip::write::SimpleFileOptions::default();
            z.start_file("x/fixtures/manufacturers.json", opt).unwrap();
            z.write_all(br#"{"acme":{"name":"ACME"}}"#).unwrap();
            z.start_file("x/fixtures/acme/dim.json", opt).unwrap();
            z.write_all(br#"{"name":"Dim","availableChannels":{"D":{"capability":{"type":"Intensity"}}},"modes":[{"name":"1ch","channels":["D"]}]}"#).unwrap();
            z.finish().unwrap();
        }
        let info = ctl.install_zip(&out.into_inner(), "9999-01-01").unwrap();
        assert_eq!((info.count, info.updated), (1, true));
        assert_eq!(ctl.fixture("acme/dim").unwrap().manufacturer, "ACME");
        assert!(ctl.fixture(&key).is_err());

        let again = LibraryCtl::load(Some(dir.clone()));
        assert_eq!(again.info().version, "9999-01-01");
        let _ = std::fs::remove_file(dir.join(FILE_NAME));
        let _ = std::fs::remove_dir(&dir);
    }
}
