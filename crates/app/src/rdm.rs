//! RDM in Sterklicht: lampen zoeken over alle uitgangen die het kunnen,
//! hun gegevens bijhouden en ze op afstand instellen.
//!
//! Alles gebeurt in een eigen thread: RDM is traag (een lamp krijgt per vraag
//! tot een paar honderd milliseconden), en het licht mag daar nooit op wachten.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};
use sterklicht_output::artrdm::{self, ArtRdmLink};
use sterklicht_output::rdm::{self, Controller, DeviceDetails, Transport, Uid};
use sterklicht_output::usb::{self, UsbKind};

/// Hoe een lamp bereikt wordt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Via {
    /// Via een Art-Net-node.
    Artnet { node: Ipv4Addr },
    /// Via een USB-adapter (Enttec RDM USB Pro).
    Usb { port: String },
}

/// Een gevonden lamp.
#[derive(Debug, Clone, Serialize)]
pub struct RdmDevice {
    pub uid: Uid,
    pub via: Via,
    /// Sterklicht-universe van de lijn waar de lamp aan hangt.
    pub universe: u16,
    /// Uitgelezen gegevens; leeg zolang dat nog bezig is of als het mislukte.
    pub details: Option<DeviceDetails>,
    /// Categorie in woorden (armatuur, dimmer, …).
    pub category: Option<String>,
    pub identify: bool,
    pub error: Option<String>,
    /// Er loopt nu een vraag naar deze lamp.
    pub busy: bool,
}

/// Wat de schermen te zien krijgen.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RdmInfo {
    pub searching: bool,
    /// Wat er nu gebeurt, bijv. "Lamp 3 van 8 uitlezen…".
    pub progress: Option<String>,
    pub devices: Vec<RdmDevice>,
    /// Per uitgang: gezocht, of waarom niet.
    pub lines: Vec<String>,
    pub message: Option<String>,
    pub error: Option<String>,
}

/// Waar gezocht wordt.
#[derive(Debug, Clone, Default)]
pub struct SearchPlan {
    /// Art-Net aan: hierheen gaan de vragen (broadcasts en vaste node).
    pub artnet_targets: Vec<Ipv4Addr>,
    /// Universes die de show gebruikt (voor de lampenlijst van de nodes).
    pub universes: Vec<u16>,
    /// sACN staat aan (kent geen RDM: alleen een melding).
    pub sacn: bool,
}

type Notify = Arc<dyn Fn(RdmInfo) + Send + Sync>;

/// Gedeelde RDM-toestand.
#[derive(Clone, Default)]
pub struct RdmCtl {
    info: Arc<Mutex<RdmInfo>>,
    /// Er loopt een zoekactie of instelling (één tegelijk: RDM op één lijn
    /// kan maar één vraag tegelijk).
    busy: Arc<AtomicBool>,
}

fn transport(via: &Via, universe: u16) -> Result<(Box<dyn Transport + Send>, Uid), String> {
    match via {
        Via::Artnet { node } => {
            let link = ArtRdmLink::new(*node, universe)
                .map_err(|e| tr!("kan niet luisteren op poort 6454: {e}" => "cannot listen on port 6454: {e}"))?;
            Ok((Box::new(link), rdm::controller_uid()))
        }
        Via::Usb { port } => {
            let link = usb::rdm_link(port)?;
            let uid = link.controller_uid();
            Ok((Box::new(link), uid))
        }
    }
}

fn controller(via: &Via, universe: u16) -> Result<Controller<Box<dyn Transport + Send>>, String> {
    let (t, uid) = transport(via, universe)?;
    Ok(Controller::new(t, uid))
}

/// Wat er aan een lamp moet veranderen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct RdmChange {
    #[serde(default)]
    pub address: Option<u16>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub personality: Option<u8>,
}

impl RdmCtl {
    pub fn info(&self) -> RdmInfo {
        self.info.lock().map(|i| i.clone()).unwrap_or_default()
    }

    fn update(&self, notify: &Notify, f: impl FnOnce(&mut RdmInfo)) {
        let info = {
            let Ok(mut i) = self.info.lock() else { return };
            f(&mut i);
            i.clone()
        };
        notify(info);
    }

    fn claim(&self) -> Result<(), String> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(tr(
                "RDM is nog bezig; wacht even tot dat klaar is",
                "RDM is still busy; wait until it has finished",
            )
            .into());
        }
        Ok(())
    }

    /// Zoekt alle lampen (in een eigen thread). Meldt tussenstanden.
    pub fn discover(
        &self,
        plan: SearchPlan,
        notify: impl Fn(RdmInfo) + Send + Sync + 'static,
    ) -> Result<RdmInfo, String> {
        self.claim()?;
        let notify: Notify = Arc::new(notify);
        let me = self.clone();
        // Dit is het antwoord, ook als het zoeken al klaar is voordat we terug zijn.
        let started = RdmInfo {
            searching: true,
            progress: Some(tr("Lampen zoeken…", "Searching for fixtures…").into()),
            ..Default::default()
        };
        {
            let Ok(mut i) = self.info.lock() else {
                return Err(tr("intern probleem", "internal problem").into());
            };
            *i = started.clone();
        }
        std::thread::Builder::new()
            .name("rdm-zoeken".into())
            .spawn(move || {
                me.search(&plan, &notify);
                me.busy.store(false, Ordering::SeqCst);
            })
            .map_err(|e| e.to_string())?;
        Ok(started)
    }

    fn search(&self, plan: &SearchPlan, notify: &Notify) {
        let mut found: Vec<(Uid, Via, u16)> = Vec::new();
        let mut lines = Vec::new();

        // USB-adapters: zelf zoeken (alleen de Pro kan RDM).
        for line in usb::rdm_lines() {
            if line.kind != UsbKind::Pro {
                lines.push(tr!(
                    "{} (universe {}): kan alleen DMX zenden, geen RDM." => "{} (universe {}): can only send DMX, not RDM.",
                    line.kind.label(),
                    line.universe
                ));
                continue;
            }
            self.update(notify, |i| {
                i.progress =
                    Some(tr!("Zoeken via USB op {}…" => "Searching via USB on {}…", line.port));
            });
            let via = Via::Usb { port: line.port.clone() };
            match controller(&via, line.universe).and_then(|mut c| c.discover()) {
                Ok(uids) => {
                    lines.push(format!(
                        "USB {} (universe {}): {}.",
                        line.port,
                        line.universe,
                        count_text(uids.len())
                    ));
                    found.extend(uids.into_iter().map(|u| (u, via.clone(), line.universe)));
                }
                Err(e) => {
                    lines.push(format!("USB {} (universe {}): {e}.", line.port, line.universe))
                }
            }
        }

        // Art-Net: de nodes zoeken zelf; wij vragen hun lijst.
        if !plan.artnet_targets.is_empty() {
            self.update(notify, |i| {
                i.progress = Some(
                    tr(
                        "De Art-Net-nodes zoeken hun lampen (een paar seconden)…",
                        "The Art-Net nodes are searching for their fixtures (a few seconds)…",
                    )
                    .into(),
                );
            });
            match artrdm::find(&plan.artnet_targets, &plan.universes, true, Duration::from_secs(4))
            {
                Ok(list) => {
                    let mut nodes: Vec<Ipv4Addr> = list.iter().map(|e| e.node).collect();
                    nodes.dedup();
                    if nodes.is_empty() {
                        lines.push(
                            tr("Art-Net: geen node gaf een lampenlijst. Kan de node RDM, en staat RDM \
                             er aan?", "Art-Net: no node returned a fixture list. Does the node support RDM, and is RDM enabled on it?")
                                .into(),
                        );
                    }
                    for n in nodes {
                        let c = list.iter().filter(|e| e.node == n).count();
                        lines.push(
                            tr!("Art-Net-node {n}: {}." => "Art-Net node {n}: {}.", count_text(c)),
                        );
                    }
                    found.extend(
                        list.into_iter().map(|e| (e.uid, Via::Artnet { node: e.node }, e.universe)),
                    );
                }
                Err(e) => lines.push(
                    tr!("Art-Net: zoeken lukte niet ({e})." => "Art-Net: search failed ({e})."),
                ),
            }
        }
        if plan.sacn {
            lines.push(
                tr(
                    "sACN kent geen RDM; zoek via Art-Net of een RDM-USB-adapter.",
                    "sACN has no RDM; search via Art-Net or an RDM USB adapter.",
                )
                .into(),
            );
        }
        if lines.is_empty() {
            lines.push(
                tr(
                    "Geen uitgang om te zoeken: zet Art-Net aan of sluit een RDM-USB-adapter aan.",
                    "No output to search on: enable Art-Net or connect an RDM USB adapter.",
                )
                .into(),
            );
        }

        // Dezelfde lamp via twee wegen: eerste houden.
        let mut seen = std::collections::HashSet::new();
        found.retain(|(u, _, _)| seen.insert(*u));
        let devices: Vec<RdmDevice> = found
            .into_iter()
            .map(|(uid, via, universe)| RdmDevice {
                uid,
                via,
                universe,
                details: None,
                category: None,
                identify: false,
                error: None,
                busy: true,
            })
            .collect();
        let total = devices.len();
        self.update(notify, |i| {
            i.devices = devices.clone();
            i.lines = lines.clone();
        });

        // Elke lamp uitlezen.
        for (n, d) in devices.iter().enumerate() {
            self.update(notify, |i| {
                i.progress = Some(
                    tr!("Lamp {} van {total} uitlezen…" => "Reading fixture {} of {total}…", n + 1),
                );
            });
            let result = controller(&d.via, d.universe).and_then(|mut c| c.read_device(d.uid));
            self.update(notify, |i| store(i, d.uid, result));
        }
        self.update(notify, |i| {
            i.searching = false;
            i.progress = None;
            i.message = Some(match total {
                0 => tr("Geen RDM-lampen gevonden.", "No RDM fixtures found.").into(),
                1 => tr("1 RDM-lamp gevonden.", "1 RDM fixture found.").into(),
                n => tr!("{n} RDM-lampen gevonden." => "{n} RDM fixtures found."),
            });
        });
    }

    /// Doet iets met één lamp (in een eigen thread) en leest hem daarna
    /// opnieuw uit.
    pub fn act(
        &self,
        uid: Uid,
        what: Action,
        notify: impl Fn(RdmInfo) + Send + Sync + 'static,
    ) -> Result<RdmInfo, String> {
        let dev = self
            .info()
            .devices
            .into_iter()
            .find(|d| d.uid == uid)
            .ok_or_else(|| tr!("lamp {uid} staat niet in de lijst; zoek opnieuw" => "fixture {uid} is not in the list; search again"))?;
        self.claim()?;
        let notify: Notify = Arc::new(notify);
        let me = self.clone();
        if let Ok(mut i) = self.info.lock() {
            i.message = None;
            i.error = None;
            if let Some(d) = i.devices.iter_mut().find(|d| d.uid == uid) {
                d.busy = true;
            }
        }
        std::thread::Builder::new()
            .name("rdm".into())
            .spawn(move || {
                me.run_action(&dev, what, &notify);
                me.busy.store(false, Ordering::SeqCst);
            })
            .map_err(|e| e.to_string())?;
        Ok(self.info())
    }

    fn run_action(&self, dev: &RdmDevice, what: Action, notify: &Notify) {
        let uid = dev.uid;
        let mut c = match controller(&dev.via, dev.universe) {
            Ok(c) => c,
            Err(e) => {
                self.update(notify, |i| fail(i, uid, e));
                return;
            }
        };
        let name = dev
            .details
            .as_ref()
            .and_then(|d| d.label.clone().filter(|l| !l.is_empty()).or(d.model.clone()))
            .unwrap_or_else(|| uid.to_string());
        let result: Result<String, String> = match &what {
            Action::Identify(on) => c.identify(uid, *on).map(|_| {
                if *on {
                    tr!("{name} knippert nu (identify)." => "{name} is flashing now (identify).")
                } else {
                    tr!("{name}: identify uit." => "{name}: identify off.")
                }
            }),
            Action::Refresh => Ok(tr!("{name} opnieuw uitgelezen." => "{name} read again.")),
            Action::Change(ch) => (|| {
                if let Some(p) = ch.personality {
                    c.set_personality(uid, p)?;
                }
                if let Some(a) = ch.address {
                    c.set_start_address(uid, a)?;
                }
                if let Some(l) = &ch.label {
                    c.set_label(uid, l)?;
                }
                Ok(tr!("{name} ingesteld." => "{name} set up."))
            })(),
        };
        if let Err(e) = result {
            self.update(notify, |i| fail(i, uid, format!("{name}: {e}")));
            return;
        }
        let msg = result.unwrap_or_default();
        // Even wachten: sommige lampen hebben tijd nodig na een wijziging.
        if matches!(what, Action::Change(_)) {
            std::thread::sleep(Duration::from_millis(300));
        }
        let read = c.read_device(uid);
        self.update(notify, |i| {
            store(i, uid, read);
            if let (Some(d), Action::Identify(on)) =
                (i.devices.iter_mut().find(|d| d.uid == uid), &what)
            {
                d.identify = *on;
            }
            i.message = Some(msg);
            i.error = None;
        });
    }

    /// Zet identify op alle lampen uit (bijv. bij het verlaten van het scherm).
    pub fn identify_off_all(&self, notify: impl Fn(RdmInfo) + Send + Sync + 'static) {
        let on: Vec<RdmDevice> = self.info().devices.into_iter().filter(|d| d.identify).collect();
        if on.is_empty() || self.claim().is_err() {
            return;
        }
        let me = self.clone();
        let notify: Notify = Arc::new(notify);
        std::thread::spawn(move || {
            for d in on {
                let ok = controller(&d.via, d.universe).and_then(|mut c| c.identify(d.uid, false));
                me.update(&notify, |i| {
                    if let Some(x) = i.devices.iter_mut().find(|x| x.uid == d.uid) {
                        x.identify = ok.is_err() && x.identify;
                    }
                });
            }
            me.busy.store(false, Ordering::SeqCst);
        });
    }
}

/// Wat er met een lamp moet gebeuren.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Identify(bool),
    Refresh,
    Change(RdmChange),
}

fn count_text(n: usize) -> String {
    match n {
        0 => tr("geen lampen", "no fixtures").into(),
        1 => tr("1 lamp", "1 fixture").into(),
        n => tr!("{n} lampen" => "{n} fixtures"),
    }
}

fn store(i: &mut RdmInfo, uid: Uid, result: Result<DeviceDetails, String>) {
    if let Some(d) = i.devices.iter_mut().find(|d| d.uid == uid) {
        d.busy = false;
        match result {
            Ok(det) => {
                d.category = Some(rdm::category_name(det.info.category).to_string());
                d.details = Some(det);
                d.error = None;
            }
            Err(e) => d.error = Some(e),
        }
    }
}

fn fail(i: &mut RdmInfo, uid: Uid, e: String) {
    if let Some(d) = i.devices.iter_mut().find(|d| d.uid == uid) {
        d.busy = false;
    }
    i.error = Some(e);
    i.message = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn wait_done(ctl: &RdmCtl) {
        for _ in 0..500 {
            if !ctl.busy.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("RDM blijft bezig");
    }

    #[test]
    fn zoeken_zonder_uitgangen_geeft_uitleg() {
        let ctl = RdmCtl::default();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        // Houdt het zoeken vast tot we klaar zijn met controleren.
        let (go, wait) = mpsc::channel::<()>();
        let wait = Mutex::new(wait);
        let first = ctl
            .discover(SearchPlan { sacn: true, ..Default::default() }, move |i| {
                let _ = wait.lock().unwrap().recv();
                let _ = tx.lock().unwrap().send(i);
            })
            .unwrap();
        assert!(first.searching);
        assert!(ctl.discover(SearchPlan::default(), |_| {}).is_err(), "één tegelijk");
        drop(go);
        wait_done(&ctl);
        let last = rx.try_iter().last().unwrap();
        assert!(!last.searching);
        assert!(last.devices.is_empty());
        assert!(last.lines.iter().any(|l| l.contains("sACN kent geen RDM")));
        assert_eq!(last.message.as_deref(), Some("Geen RDM-lampen gevonden."));
    }

    #[test]
    fn onbekende_lamp() {
        let ctl = RdmCtl::default();
        let err = ctl.act(Uid::new(1, 2), Action::Refresh, |_| {}).unwrap_err();
        assert!(err.contains("zoek opnieuw"));
    }

    #[test]
    fn udmx_kan_geen_rdm() {
        let _out = usb::UsbDmxOutput::new("udmx:rdm-app-test", UsbKind::Udmx, 4).unwrap();
        let ctl = RdmCtl::default();
        ctl.discover(SearchPlan::default(), |_| {}).unwrap();
        wait_done(&ctl);
        let info = ctl.info();
        assert!(
            info.lines.iter().any(|l| l.contains("uDMX (universe 4): kan alleen DMX zenden")),
            "{:?}",
            info.lines
        );
    }
}
