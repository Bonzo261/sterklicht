//! Updates: zoeken naar een nieuwere versie op GitHub en die installeren.
//!
//! Nieuwe versies staan als "release" op GitHub, met de Windows-installer,
//! het Linux-AppImage en het .deb-pakket erbij (gebouwd door de CI bij een
//! versie-tag zoals `v0.2.0`).
//!
//! - **Windows**: de installer wordt gedownload en gestart; Sterklicht sluit
//!   zich af zodat de installer de bestanden kan vervangen.
//! - **Linux (AppImage)**: het nieuwe AppImage vervangt het oude; daarna
//!   opnieuw starten.
//! - **Anders** (.deb, of de browserversie): de downloadpagina openen.

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Waar de releases staan.
pub const REPO: &str = "Bonzo261/sterklicht";

/// Deze versie.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Wat de schermen over updates weten.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct UpdateInfo {
    pub current: String,
    /// Nieuwste versie op GitHub (na zoeken).
    pub latest: Option<String>,
    pub newer: bool,
    /// Wat er nieuw is (tekst van de release).
    pub notes: String,
    /// Pagina van de release.
    pub page: String,
    /// "installer", "appimage" of "page" (zelf downloaden).
    pub how: String,
    /// Bezig: tekst voor op het scherm (bijv. "Downloaden… 40%").
    pub busy: Option<String>,
    pub error: Option<String>,
    /// AppImage vervangen: opnieuw starten om de nieuwe versie te gebruiken.
    pub restart: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// "v1.2.3" of "1.2" naar (1, 2, 3).
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>());
    let major = it.next()?.ok()?;
    let minor = it.next().unwrap_or(Ok(0)).ok()?;
    let patch = it.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Hoe op deze computer geïnstalleerd wordt.
fn how() -> &'static str {
    if cfg!(windows) {
        "installer"
    } else if appimage().is_some() {
        "appimage"
    } else {
        "page"
    }
}

/// Het AppImage waaruit Sterklicht draait (Linux).
fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}

/// Het bestand bij deze manier van installeren.
fn pick(assets: &[Asset], how: &str) -> Option<Asset> {
    let ends = match how {
        "installer" => "-setup.exe",
        "appimage" => ".appimage",
        _ => return None,
    };
    assets.iter().find(|a| a.name.to_lowercase().ends_with(ends)).cloned()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("Sterklicht/{CURRENT}"))
        .build()
}

fn latest_release() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = agent().get(&url).set("Accept", "application/vnd.github+json").call().map_err(
        |e| match e {
            ureq::Error::Status(404, _) => "er is nog geen versie gepubliceerd".to_string(),
            e => format!("geen verbinding met GitHub ({e})"),
        },
    )?;
    let text = resp.into_string().map_err(|e| format!("onverwacht antwoord van GitHub: {e}"))?;
    let r: Release =
        serde_json::from_str(&text).map_err(|e| format!("onverwacht antwoord van GitHub: {e}"))?;
    if r.draft || r.prerelease {
        return Err("er is nog geen definitieve versie gepubliceerd".into());
    }
    Ok(r)
}

#[derive(Clone, Default)]
pub struct UpdateCtl {
    info: Arc<Mutex<UpdateInfo>>,
    release: Arc<Mutex<Option<Release>>>,
}

impl UpdateCtl {
    pub fn info(&self) -> UpdateInfo {
        let mut i = self.info.lock().map(|i| i.clone()).unwrap_or_default();
        i.current = CURRENT.to_string();
        if i.how.is_empty() {
            i.how = how().to_string();
        }
        i
    }

    fn set(&self, f: impl FnOnce(&mut UpdateInfo)) {
        if let Ok(mut i) = self.info.lock() {
            f(&mut i);
        }
    }

    /// Begin met iets; `false` als er al iets bezig is.
    pub fn start(&self, what: &str) -> bool {
        let Ok(mut i) = self.info.lock() else { return false };
        if i.busy.is_some() {
            return false;
        }
        i.busy = Some(what.to_string());
        i.error = None;
        true
    }

    /// Zoek naar een nieuwe versie (blokkeert: roep aan vanuit een thread).
    /// `quiet`: bij het starten; een mislukte poging geeft dan geen melding.
    pub fn check(&self, quiet: bool) {
        let result = latest_release();
        let how = how();
        match result {
            Ok(r) => {
                let latest = r.tag_name.trim_start_matches(['v', 'V']).to_string();
                let newer = is_newer(&latest, CURRENT);
                // Zonder bestand voor deze computer: zelf downloaden via de pagina.
                let how = if pick(&r.assets, how).is_some() { how } else { "page" };
                self.set(|i| {
                    i.latest = Some(latest);
                    i.newer = newer;
                    i.notes = r.body.clone().unwrap_or_default();
                    i.page = r.html_url.clone();
                    i.how = how.to_string();
                    i.busy = None;
                    i.error = None;
                });
                if let Ok(mut rel) = self.release.lock() {
                    *rel = Some(r);
                }
            }
            Err(e) => self.set(|i| {
                i.busy = None;
                if !quiet {
                    i.error = Some(e);
                }
            }),
        }
    }

    /// Download en installeer. `progress` krijgt de nieuwe stand na elke stap.
    /// Geeft `true` als Sterklicht nu moet afsluiten (Windows-installer loopt).
    pub fn install(&self, progress: &dyn Fn(UpdateInfo)) -> bool {
        let result = self.install_inner(progress);
        match result {
            Ok(quit) => quit,
            Err(e) => {
                self.set(|i| {
                    i.busy = None;
                    i.error = Some(e);
                });
                false
            }
        }
    }

    fn install_inner(&self, progress: &dyn Fn(UpdateInfo)) -> Result<bool, String> {
        let rel =
            self.release.lock().ok().and_then(|r| r.clone()).ok_or("zoek eerst naar updates")?;
        let latest = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
        if !is_newer(&latest, CURRENT) {
            return Err("je hebt de nieuwste versie al".into());
        }
        let how = how();
        let asset = pick(&rel.assets, how)
            .ok_or("geen bestand voor deze computer; download hem via de pagina")?;
        let bytes = self.download(&asset, progress)?;
        match how {
            "installer" => {
                let path = std::env::temp_dir().join(format!("Sterklicht-{latest}-setup.exe"));
                std::fs::write(&path, &bytes)
                    .map_err(|e| format!("kan de installer niet bewaren: {e}"))?;
                std::process::Command::new(&path)
                    .spawn()
                    .map_err(|e| format!("kan de installer niet starten: {e}"))?;
                self.set(|i| i.busy = Some("De installer is gestart. Sterklicht sluit af…".into()));
                progress(self.info());
                Ok(true)
            }
            "appimage" => {
                let target = appimage().ok_or("niet gestart vanuit een AppImage")?;
                replace_file(&target, &bytes)?;
                self.set(|i| {
                    i.busy = None;
                    i.restart = true;
                });
                Ok(false)
            }
            _ => Err("download de nieuwe versie via de pagina".into()),
        }
    }

    fn download(&self, asset: &Asset, progress: &dyn Fn(UpdateInfo)) -> Result<Vec<u8>, String> {
        let resp = agent()
            .get(&asset.browser_download_url)
            .call()
            .map_err(|e| format!("downloaden mislukt: {e}"))?;
        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(asset.size)
            .max(1);
        let mut reader = resp.into_reader().take(1 << 30);
        let mut out = Vec::with_capacity(total as usize);
        let mut buf = [0u8; 64 * 1024];
        let mut shown = u64::MAX;
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("downloaden mislukt: {e}"))?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            let pct = (out.len() as u64 * 100 / total).min(100);
            if pct / 5 != shown {
                shown = pct / 5;
                self.set(|i| i.busy = Some(format!("Downloaden… {pct}%")));
                progress(self.info());
            }
        }
        if asset.size > 0 && out.len() as u64 != asset.size {
            return Err("de download is niet compleet; probeer het opnieuw".into());
        }
        Ok(out)
    }

    /// Start het (nieuwe) AppImage; daarna sluit deze Sterklicht af.
    pub fn restart(&self) -> Result<(), String> {
        let path = appimage().ok_or("niet gestart vanuit een AppImage")?;
        std::process::Command::new(&path)
            .spawn()
            .map_err(|e| format!("kan Sterklicht niet opnieuw starten: {e}"))?;
        Ok(())
    }
}

/// Vervang een bestand veilig: eerst ernaast schrijven, dan hernoemen.
fn replace_file(target: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = target.with_extension("download");
    std::fs::write(&tmp, bytes)
        .map_err(|e| format!("kan niet schrijven naast {}: {e}", target.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("kan het nieuwe bestand niet uitvoerbaar maken: {e}"))?;
    }
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("kan {} niet vervangen: {e}", target.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versies_vergelijken() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.2"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.0.0-beta.1"), Some((1, 0, 0)));
        assert_eq!(parse_version("nieuw"), None);
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.10.0", "0.9.5"), "getallen, geen tekst");
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("onzin", "0.1.0"));
    }

    #[test]
    fn juiste_bestand_kiezen() {
        let a = |n: &str| Asset { name: n.into(), browser_download_url: String::new(), size: 1 };
        let list = [
            a("Sterklicht_0.2.0_amd64.deb"),
            a("Sterklicht_0.2.0_amd64.AppImage"),
            a("Sterklicht_0.2.0_x64-setup.exe"),
            a("sterklicht.exe"),
        ];
        assert_eq!(pick(&list, "installer").unwrap().name, "Sterklicht_0.2.0_x64-setup.exe");
        assert_eq!(pick(&list, "appimage").unwrap().name, "Sterklicht_0.2.0_amd64.AppImage");
        assert!(pick(&list, "page").is_none());
    }

    #[test]
    fn antwoord_van_github_lezen() {
        let json = r#"{"tag_name":"v0.2.0","name":"Sterklicht 0.2.0","draft":false,"prerelease":false,
          "html_url":"https://github.com/Bonzo261/sterklicht/releases/tag/v0.2.0","body":"Rook en haze",
          "assets":[{"name":"Sterklicht_0.2.0_x64-setup.exe","size":123,
            "browser_download_url":"https://github.com/x/y.exe","content_type":"application/octet-stream"}]}"#;
        let r: Release = serde_json::from_str(json).unwrap();
        assert!(is_newer(&r.tag_name, CURRENT) || CURRENT != "0.1.0");
        assert_eq!(pick(&r.assets, "installer").unwrap().size, 123);
        assert_eq!(r.body.as_deref(), Some("Rook en haze"));
    }

    #[test]
    fn bestand_vervangen() {
        let dir = std::env::temp_dir().join(format!("sterklicht-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Sterklicht.AppImage");
        std::fs::write(&f, b"oud").unwrap();
        replace_file(&f, b"nieuw").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"nieuw");
        assert!(!f.with_extension("download").exists());
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_dir(&dir);
    }
}
