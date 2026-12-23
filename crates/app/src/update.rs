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
//! - **Sterklicht OS** (de eigen lichttafel-computer): er staan twee kopieën
//!   van het hele systeem op de schijf. Een systeemdienst zet de update op de
//!   kopie die niet draait, terwijl Sterklicht doorloopt. Na opnieuw opstarten
//!   draait de nieuwe versie; start die niet goed, dan komt de oude vanzelf
//!   terug. Kan ook vanaf een USB-stick. Zie `os/`.
//! - **Anders** (.deb, of de browserversie): de downloadpagina openen.

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sterklicht_lang::tr;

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
    /// Versie van Sterklicht OS, als Sterklicht daarop draait.
    pub os: Option<String>,
    /// Sterklicht OS: de twee systeemkopieën.
    pub system: Option<SystemInfo>,
}

/// Stand van de systeemkopieën (Sterklicht OS). Een versie is hier
/// `<os>-<sterklicht>`, bijv. `2026.1-0.8.0`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SystemInfo {
    /// Deze versie draait nu.
    pub active: String,
    /// Hier kun je naar terug.
    pub previous: Option<String>,
    /// Staat klaar voor de volgende start.
    pub ready: Option<String>,
    /// Startte niet goed; de vorige versie is teruggekomen.
    pub failed: Option<String>,
    #[serde(skip)]
    busy: Option<String>,
    #[serde(skip)]
    error: Option<String>,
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

/// Bestand dat Sterklicht OS meebrengt (zie `os/` in de broncode).
const OS_RELEASE: &str = "/etc/sterklicht-os-release";
/// Hier zet Sterklicht een gedownloade update neer voor de systeemdienst.
const OS_INBOX: &str = "/var/lib/sterklicht-os/bijwerken/systeem.update";
/// Zet die update op de andere systeemkopie.
const OS_UPDATE_UNIT: &str = "sterklicht-bijwerken.service";
/// Idem, met de nieuwste update op een USB-stick.
const OS_USB_UNIT: &str = "sterklicht-bijwerken-usb.service";
/// Volgende keer met de vorige versie starten.
const OS_BACK_UNIT: &str = "sterklicht-terug.service";
/// Stand van de systeemkopieën, geschreven door die diensten.
const OS_STATE: &str = "/run/sterklicht-os/systeem";

/// Versie van Sterklicht OS, als we daarop draaien.
pub fn os_version() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let text = std::fs::read_to_string(OS_RELEASE).ok()?;
    Some(parse_os_release(&text))
}

/// `VERSION=2026.1` uit het bestand halen (zonder: "onbekend").
fn parse_os_release(text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("VERSION="))
        .map(|v| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "onbekend".into())
}

/// Stand van de systeemkopieën, als we op Sterklicht OS draaien.
fn system_info() -> Option<SystemInfo> {
    os_version()?;
    std::fs::read_to_string(OS_STATE).ok().map(|t| parse_system(&t))
}

fn parse_system(text: &str) -> SystemInfo {
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    SystemInfo {
        active: get("actief").unwrap_or_default(),
        previous: get("vorige"),
        ready: get("klaar"),
        failed: get("mislukt"),
        busy: get("bezig"),
        error: get("fout"),
    }
}

/// Hoe op deze computer geïnstalleerd wordt.
fn how() -> &'static str {
    if cfg!(windows) {
        "installer"
    } else if os_version().is_some() {
        "os"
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
        "os" => "_amd64.update",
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
            ureq::Error::Status(404, _) => {
                tr("er is nog geen versie gepubliceerd", "no version has been published yet")
                    .to_string()
            }
            e => tr!("geen verbinding met GitHub ({e})" => "no connection to GitHub ({e})"),
        },
    )?;
    let text = resp.into_string().map_err(
        |e| tr!("onverwacht antwoord van GitHub: {e}" => "unexpected answer from GitHub: {e}"),
    )?;
    let r: Release = serde_json::from_str(&text).map_err(
        |e| tr!("onverwacht antwoord van GitHub: {e}" => "unexpected answer from GitHub: {e}"),
    )?;
    if r.draft || r.prerelease {
        return Err(tr(
            "er is nog geen definitieve versie gepubliceerd",
            "no final version has been published yet",
        )
        .into());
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
        i.os = os_version();
        i.system = system_info();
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

    /// Klaar met iets dat met [`start`](Self::start) begon.
    pub fn stop(&self) {
        self.set(|i| i.busy = None);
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
        let rel = self
            .release
            .lock()
            .ok()
            .and_then(|r| r.clone())
            .ok_or(tr("zoek eerst naar updates", "check for updates first"))?;
        let latest = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
        if !is_newer(&latest, CURRENT) {
            return Err(
                tr("je hebt de nieuwste versie al", "you already have the latest version").into()
            );
        }
        let how = how();
        let asset = pick(&rel.assets, how).ok_or(tr(
            "geen bestand voor deze computer; download hem via de pagina",
            "no file for this computer; download it from the page",
        ))?;
        if how == "os" {
            // Honderden MB: rechtstreeks naar de schijf, niet via het geheugen.
            let inbox = std::path::Path::new(OS_INBOX);
            self.download_file(&asset, inbox, progress).inspect_err(|_| {
                let _ = std::fs::remove_file(inbox);
            })?;
            self.system_job(OS_UPDATE_UNIT, progress)?;
            return Ok(false);
        }
        let mut bytes = Vec::new();
        self.download(&asset, &mut bytes, progress)?;
        match how {
            "installer" => {
                let path = std::env::temp_dir().join(format!("Sterklicht-{latest}-setup.exe"));
                std::fs::write(&path, &bytes)
                    .map_err(|e| tr!("kan de installer niet bewaren: {e}" => "cannot save the installer: {e}"))?;
                std::process::Command::new(&path)
                    .spawn()
                    .map_err(|e| tr!("kan de installer niet starten: {e}" => "cannot start the installer: {e}"))?;
                self.set(|i| {
                    i.busy = Some(
                        tr(
                            "De installer is gestart. Sterklicht sluit af…",
                            "The installer has started. Sterklicht is closing…",
                        )
                        .into(),
                    )
                });
                progress(self.info());
                Ok(true)
            }
            "appimage" => {
                let target = appimage().ok_or(tr(
                    "niet gestart vanuit een AppImage",
                    "not started from an AppImage",
                ))?;
                replace_file(&target, &bytes)?;
                self.set(|i| {
                    i.busy = None;
                    i.restart = true;
                });
                Ok(false)
            }
            _ => Err(tr(
                "download de nieuwe versie via de pagina",
                "download the new version from the page",
            )
            .into()),
        }
    }

    /// Sterklicht OS: bijwerken vanaf een USB-stick (blokkeert).
    pub fn install_usb(&self, progress: &dyn Fn(UpdateInfo)) {
        let result = self.system_job(OS_USB_UNIT, progress);
        self.set(|i| {
            i.busy = None;
            i.error = result.err();
        });
    }

    /// Laat een systeemdienst werken en toon intussen waar hij mee bezig is.
    fn system_job(&self, unit: &str, progress: &dyn Fn(UpdateInfo)) -> Result<(), String> {
        let done = std::sync::atomic::AtomicBool::new(false);
        let result = std::thread::scope(|s| {
            let job = s.spawn(|| {
                let r = run_unit(unit);
                done.store(true, std::sync::atomic::Ordering::SeqCst);
                r
            });
            let mut shown = None;
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(300));
                let busy = system_info().and_then(|i| i.busy);
                if busy.is_some() && busy != shown {
                    self.set(|i| i.busy = busy.clone());
                    shown = busy;
                    progress(self.info());
                }
            }
            job.join().unwrap_or_else(|_| Err(tr("interne fout", "internal error").into()))
        });
        // De dienst zegt zelf het duidelijkst wat er misging.
        result.map_err(|e| system_info().and_then(|i| i.error).unwrap_or(e))?;
        self.set(|i| i.busy = None);
        Ok(())
    }

    fn download_file(
        &self,
        asset: &Asset,
        path: &std::path::Path,
        progress: &dyn Fn(UpdateInfo),
    ) -> Result<(), String> {
        let err = |e| tr!("kan de update niet bewaren: {e}" => "cannot save the update: {e}");
        let mut file = std::fs::File::create(path).map_err(err)?;
        self.download(asset, &mut file, progress)?;
        file.sync_all().map_err(err)
    }

    fn download(
        &self,
        asset: &Asset,
        out: &mut dyn std::io::Write,
        progress: &dyn Fn(UpdateInfo),
    ) -> Result<(), String> {
        let resp = agent()
            .get(&asset.browser_download_url)
            .call()
            .map_err(|e| tr!("downloaden mislukt: {e}" => "download failed: {e}"))?;
        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(asset.size)
            .max(1);
        let mut reader = resp.into_reader().take(4 << 30);
        let mut size = 0u64;
        let mut buf = [0u8; 64 * 1024];
        let mut shown = u64::MAX;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| tr!("downloaden mislukt: {e}" => "download failed: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(
                |e| tr!("kan de download niet bewaren: {e}" => "cannot save the download: {e}"),
            )?;
            size += n as u64;
            let pct = (size * 100 / total).min(100);
            if pct / 5 != shown {
                shown = pct / 5;
                self.set(|i| i.busy = Some(tr!("Downloaden… {pct}%" => "Downloading… {pct}%")));
                progress(self.info());
            }
        }
        if asset.size > 0 && size != asset.size {
            return Err(tr(
                "de download is niet compleet; probeer het opnieuw",
                "the download is incomplete; try again",
            )
            .into());
        }
        Ok(())
    }

    /// Start het (nieuwe) AppImage; daarna sluit deze Sterklicht af.
    pub fn restart(&self) -> Result<(), String> {
        let path = appimage()
            .ok_or(tr("niet gestart vanuit een AppImage", "not started from an AppImage"))?;
        std::process::Command::new(&path).spawn().map_err(
            |e| tr!("kan Sterklicht niet opnieuw starten: {e}" => "cannot restart Sterklicht: {e}"),
        )?;
        Ok(())
    }
}

/// Voert een systeemdienst uit en wacht tot hij klaar is (mag op Sterklicht
/// OS via polkit).
pub(crate) fn run_unit(unit: &str) -> Result<(), String> {
    let out = std::process::Command::new("systemctl")
        .args(["start", unit])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Sterklicht OS: terug naar de vorige versie. Daarna opnieuw opstarten.
pub fn go_back() -> Result<(), String> {
    if os_version().is_none() {
        return Err(tr(
            "teruggaan kan alleen op Sterklicht OS",
            "going back is only possible on Sterklicht OS",
        )
        .into());
    }
    run_unit(OS_BACK_UNIT).map_err(|e| system_info().and_then(|i| i.error).unwrap_or(e))
}

/// Zet de lichttafel-computer uit of herstart hem (alleen op Sterklicht OS).
pub fn power(reboot: bool) -> Result<(), String> {
    if os_version().is_none() {
        return Err(tr(
            "uitzetten kan alleen op Sterklicht OS",
            "switching off is only possible on Sterklicht OS",
        )
        .into());
    }
    let what = if reboot { "reboot" } else { "poweroff" };
    let out = std::process::Command::new("systemctl").arg(what).output().map_err(
        |e| tr!("kan de computer niet uitzetten: {e}" => "cannot switch off the computer: {e}"),
    )?;
    if out.status.success() {
        Ok(())
    } else {
        Err(tr!(
            "kan de computer niet uitzetten: {}" => "cannot switch off the computer: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Vervang een bestand veilig: eerst ernaast schrijven, dan hernoemen.
fn replace_file(target: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = target.with_extension("download");
    std::fs::write(&tmp, bytes)
        .map_err(|e| tr!("kan niet schrijven naast {}: {e}" => "cannot write next to {}: {e}", target.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| tr!("kan het nieuwe bestand niet uitvoerbaar maken: {e}" => "cannot make the new file executable: {e}"))?;
    }
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        tr!("kan {} niet vervangen: {e}" => "cannot replace {}: {e}", target.display())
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
        // Testbuild 412 na 0.7.2: alleen een volgende release is nieuwer.
        assert!(!is_newer("v0.7.2", "0.7.2+412"));
        assert!(is_newer("v0.7.3", "0.7.2+412"));
    }

    #[test]
    fn os_versie_lezen() {
        assert_eq!(parse_os_release("NAME=\"Sterklicht OS\"\nVERSION=\"2026.1\"\n"), "2026.1");
        assert_eq!(parse_os_release("VERSION=2027.2"), "2027.2");
        assert_eq!(parse_os_release("NAME=x"), "onbekend");
    }

    #[test]
    fn pakket_voor_sterklicht_os() {
        let a = |n: &str| Asset { name: n.into(), browser_download_url: String::new(), size: 0 };
        let list = vec![
            a("Sterklicht_0.8.0_x64-setup.exe"),
            a("Sterklicht_0.8.0_amd64.AppImage"),
            a("Sterklicht_0.8.0_amd64.deb"),
            a("Sterklicht-OS_2026.1_met_0.8.0_amd64.img.xz"),
            a("Sterklicht-OS_2026.1_met_0.8.0_amd64.update"),
        ];
        assert_eq!(pick(&list, "os").unwrap().name, "Sterklicht-OS_2026.1_met_0.8.0_amd64.update");
        assert!(pick(&list[..4], "os").is_none(), "nooit een los pakket");
    }

    #[test]
    fn stand_van_de_systeemkopieen() {
        let i = parse_system(
            "actief=2026.1-0.8.0\nvorige=\nklaar=\nmislukt=2026.2-0.9.0\nbezig=\nfout=\n",
        );
        assert_eq!(i.active, "2026.1-0.8.0");
        assert_eq!(i.failed.as_deref(), Some("2026.2-0.9.0"));
        assert_eq!((i.previous, i.ready, i.busy, i.error), (None, None, None, None));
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
