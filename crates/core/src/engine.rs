//! De uitvoerlus: stuurt alle universes met een vaste snelheid naar de uitgangen.
//!
//! De lus draait in een eigen thread, los van het scherm en het netwerk van de
//! bediening. Een trage of hangende gebruikersinterface kan het licht dus
//! nooit laten haperen.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::dmx::{DmxState, CHANNELS};

/// Standaard verversing in frames per seconde (maximum voor DMX512 is circa 44).
pub const DEFAULT_FPS: u32 = 44;

/// Een uitgang die DMX-frames verstuurt, zoals Art-Net of sACN.
pub trait DmxOutput: Send {
    /// Naam voor in het statusoverzicht, bijv. "Art-Net naar 2.0.0.10".
    fn name(&self) -> String;

    /// Verstuur één universe (Sterklicht-nummering, vanaf 1).
    fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()>;

    /// Wordt één keer aangeroepen bij het stoppen, met alle universes.
    fn shutdown(&mut self, _universes: &[u16]) {}

    /// Hangt deze uitgang aan deze computer zelf (USB), dus kan geen andere
    /// computer dezelfde lampen bereiken? Zie [`Sending::OwnOnly`].
    fn is_own(&self) -> bool {
        false
    }

    /// Wordt één keer aangeroepen als deze uitgang even niet meer mag sturen;
    /// daarna kan `send` gewoon weer komen.
    fn standby(&mut self, _universes: &[u16]) {}

    /// Deze universes worden niet meer gebruikt en komen voorlopig niet meer.
    fn release(&mut self, _universes: &[u16]) {}
}

/// Welke uitgangen nu sturen. Voor een reservecomputer: twee computers sturen
/// nooit tegelijk naar dezelfde nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sending {
    /// Alles stuurt (gewoon gebruik).
    All = 0,
    /// Alleen wat aan deze computer zelf hangt; het netwerk is van de ander.
    OwnOnly = 1,
    /// Niets.
    Nothing = 2,
}

/// Schakelaar voor [`Sending`], te bedienen vanuit andere threads. Werkt bij
/// het volgende frame.
#[derive(Debug, Clone, Default)]
pub struct Gate(Arc<AtomicU8>);

impl Gate {
    pub fn set(&self, s: Sending) {
        self.0.store(s as u8, Ordering::SeqCst);
    }

    pub fn get(&self) -> Sending {
        match self.0.load(Ordering::SeqCst) {
            0 => Sending::All,
            1 => Sending::OwnOnly,
            _ => Sending::Nothing,
        }
    }
}

/// Rekent bij elk frame extra waarden uit (bijv. armaturen uit de cuelijst) en
/// voegt ze toe aan de frames. Wordt in de uitvoer-thread aangeroepen, dus moet
/// snel zijn.
pub trait Renderer: Send + Sync {
    fn render(&self, now: Instant, frames: &mut [(u16, [u8; CHANNELS])]);

    /// De universes waar iets op zit. Alleen die gaan het netwerk op, plus
    /// universes met een open los kanaal. `None` = allemaal.
    fn used(&self) -> Option<Vec<u16>> {
        None
    }
}

/// Zo lang gaat een universe die niet meer gebruikt wordt nog door (met wat
/// er dan in staat: nullen), zodat een node niet het laatste licht vasthoudt.
const LINGER: Duration = Duration::from_secs(2);

/// Houdt bij welke universes het netwerk op gaan.
#[derive(Default)]
struct InUse {
    /// Universe en tot wanneer hij nog mee moet.
    until: Vec<(u16, Instant)>,
}

impl InUse {
    /// Werkt de lijst bij. Geeft de universes die er net af zijn.
    fn update(&mut self, used: impl Iterator<Item = u16>, now: Instant) -> Vec<u16> {
        for u in used {
            match self.until.iter_mut().find(|x| x.0 == u) {
                Some(x) => x.1 = now + LINGER,
                None => self.until.push((u, now + LINGER)),
            }
        }
        let gone = self.until.iter().filter(|x| x.1 < now).map(|x| x.0).collect();
        self.until.retain(|x| x.1 >= now);
        self.until.sort_unstable();
        gone
    }

    fn list(&self) -> Vec<u16> {
        self.until.iter().map(|x| x.0).collect()
    }
}

/// Status van één uitgang, om op het scherm te tonen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputStatus {
    pub name: String,
    pub ok: bool,
    pub last_error: Option<String>,
    pub frames: u64,
    /// Stuurt nu niet, omdat een andere computer het licht heeft.
    pub standby: bool,
}

/// Gedeelde, thread-veilige DMX-gegevens.
pub type SharedState = Arc<RwLock<DmxState>>;

/// Draaiende uitvoerlus. Stopt netjes bij `stop()` of als hij wordt opgeruimd.
pub struct OutputEngine {
    running: Arc<AtomicBool>,
    status: Arc<Mutex<Vec<OutputStatus>>>,
    pending: PendingOutputs,
    handle: Option<JoinHandle<()>>,
}

/// Nieuwe uitgangen die de lus bij het volgende frame overneemt.
pub type PendingOutputs = Arc<Mutex<Option<Vec<Box<dyn DmxOutput>>>>>;

fn initial_status(outputs: &[Box<dyn DmxOutput>]) -> Vec<OutputStatus> {
    outputs
        .iter()
        .map(|o| OutputStatus {
            name: o.name(),
            ok: true,
            last_error: None,
            frames: 0,
            standby: false,
        })
        .collect()
}

impl OutputEngine {
    /// Start de lus met de gegeven uitgangen en snelheid.
    pub fn start(state: SharedState, outputs: Vec<Box<dyn DmxOutput>>, fps: u32) -> Self {
        Self::start_with(state, outputs, fps, None)
    }

    /// Als [`start`](Self::start), met een [`Renderer`] die elk frame aanvult.
    pub fn start_with(
        state: SharedState,
        outputs: Vec<Box<dyn DmxOutput>>,
        fps: u32,
        renderer: Option<Arc<dyn Renderer>>,
    ) -> Self {
        Self::start_gated(state, outputs, fps, renderer, Gate::default())
    }

    /// Als [`start_with`](Self::start_with), met een schakelaar die bepaalt
    /// welke uitgangen sturen.
    pub fn start_gated(
        state: SharedState,
        outputs: Vec<Box<dyn DmxOutput>>,
        fps: u32,
        renderer: Option<Arc<dyn Renderer>>,
        gate: Gate,
    ) -> Self {
        let fps = fps.clamp(1, 60);
        let running = Arc::new(AtomicBool::new(true));
        let status = Arc::new(Mutex::new(initial_status(&outputs)));
        let pending: PendingOutputs = Arc::new(Mutex::new(None));
        let handle = {
            let running = running.clone();
            let status = status.clone();
            let pending = pending.clone();
            thread::Builder::new()
                .name("dmx-uitvoer".into())
                .spawn(move || {
                    run_loop(state, outputs, fps, running, status, pending, renderer, gate)
                })
                .expect("kan de uitvoer-thread niet starten")
        };
        Self { running, status, pending, handle: Some(handle) }
    }

    /// Een handle waarmee andere threads de uitgangen kunnen vervangen.
    pub fn outputs_handle(&self) -> PendingOutputs {
        self.pending.clone()
    }

    /// Vervang alle uitgangen terwijl de lus doorloopt. De oude uitgangen
    /// worden netjes afgesloten; het licht blijft branden.
    pub fn set_outputs(&self, outputs: Vec<Box<dyn DmxOutput>>) {
        replace_outputs(&self.pending, outputs);
    }

    /// Huidige status van alle uitgangen.
    pub fn status(&self) -> Vec<OutputStatus> {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Een kloon van de status-handle, voor andere threads.
    pub fn status_handle(&self) -> Arc<Mutex<Vec<OutputStatus>>> {
        self.status.clone()
    }

    /// Stop de lus en wacht tot hij klaar is.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for OutputEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Zet nieuwe uitgangen klaar via een handle van [`OutputEngine::outputs_handle`].
pub fn replace_outputs(pending: &PendingOutputs, outputs: Vec<Box<dyn DmxOutput>>) {
    if let Ok(mut p) = pending.lock() {
        *p = Some(outputs);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_loop(
    state: SharedState,
    mut outputs: Vec<Box<dyn DmxOutput>>,
    fps: u32,
    running: Arc<AtomicBool>,
    status: Arc<Mutex<Vec<OutputStatus>>>,
    pending: PendingOutputs,
    renderer: Option<Arc<dyn Renderer>>,
    gate: Gate,
) {
    let period = Duration::from_secs_f64(1.0 / fps as f64);
    let mut next = Instant::now();
    let mut frame: Vec<(u16, [u8; CHANNELS])> = Vec::new();
    let mut render_failed = false;
    // Per uitgang: stuurde hij het vorige frame?
    let mut sending: Vec<bool> = vec![false; outputs.len()];
    let mut in_use = InUse::default();
    const EMPTY: [u8; CHANNELS] = [0; CHANNELS];

    while running.load(Ordering::SeqCst) {
        // Nieuwe uitgangen overnemen (bijv. een andere netwerkkaart gekozen).
        let replacement = pending.lock().ok().and_then(|mut p| p.take());
        if let Some(new_outputs) = replacement {
            let universes = in_use.list();
            for out in outputs.iter_mut() {
                out.shutdown(&universes);
            }
            outputs = new_outputs;
            sending = vec![false; outputs.len()];
            if let Ok(mut st) = status.lock() {
                *st = initial_status(&outputs);
            }
            for o in &outputs {
                log::info!("Uitgang: {}", o.name());
            }
        }

        // Kopieer de huidige waarden en laat het slot direct weer los,
        // zodat de bediening nooit op het netwerk hoeft te wachten.
        frame.clear();
        match state.read() {
            Ok(s) => frame.extend(s.iter().map(|(n, u)| (n, *u.as_slice()))),
            Err(poisoned) => {
                let s = poisoned.into_inner();
                frame.extend(s.iter().map(|(n, u)| (n, *u.as_slice())));
            }
        }

        // Losse kanalen die open staan, nog zonder de show.
        let open: Vec<u16> = frame.iter().filter(|f| f.1 != EMPTY).map(|f| f.0).collect();

        if let Some(r) = &renderer {
            // Een fout in de show mag de uitvoer nooit stoppen: dan gaan alleen
            // de losse kanalen van dit frame naar buiten, en het volgende frame
            // probeert het opnieuw.
            let backup = frame.clone();
            let now = Instant::now();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                r.render(now, &mut frame)
            }));
            if result.is_err() {
                frame = backup;
                if !render_failed {
                    log::error!("Fout bij het uitrekenen van de show; de uitvoer loopt door");
                    render_failed = true;
                }
            } else {
                render_failed = false;
            }
        }

        let now = Instant::now();
        let gone = match renderer.as_ref().and_then(|r| r.used()) {
            Some(used) => in_use.update(used.into_iter().chain(open), now),
            None => in_use.update(frame.iter().map(|f| f.0), now),
        };
        let network = in_use.list();

        let mode = gate.get();
        for (i, out) in outputs.iter_mut().enumerate() {
            let on = match mode {
                Sending::All => true,
                Sending::OwnOnly => out.is_own(),
                Sending::Nothing => false,
            };
            if !on {
                if std::mem::replace(&mut sending[i], false) {
                    out.standby(&network);
                }
                if let Some(s) = status.lock().ok().as_mut().and_then(|st| st.get_mut(i)) {
                    s.standby = true;
                }
                continue;
            }
            sending[i] = true;
            let mut error = None;
            if out.is_own() {
                // Een adapter aan deze computer krijgt zijn universe altijd.
                for (n, data) in &frame {
                    if let Err(e) = out.send(*n, data) {
                        error = Some(e.to_string());
                    }
                }
            } else {
                for n in &network {
                    // Een universe die net is weggehaald, gaat nog even op 0 mee.
                    let data = frame.iter().find(|f| f.0 == *n).map_or(&EMPTY, |f| &f.1);
                    if let Err(e) = out.send(*n, data) {
                        error = Some(e.to_string());
                    }
                }
                if !gone.is_empty() {
                    out.release(&gone);
                }
            }
            if let Ok(mut st) = status.lock() {
                if let Some(s) = st.get_mut(i) {
                    match &error {
                        Some(e) if s.ok || s.last_error.as_deref() != Some(e) => {
                            log::warn!("{}: {e}", s.name);
                        }
                        None if !s.ok => log::info!("{}: werkt weer", s.name),
                        _ => {}
                    }
                    s.standby = false;
                    s.ok = error.is_none();
                    if error.is_some() {
                        s.last_error = error;
                    }
                    // De naam volgt een andere taal; ongeveer eens per seconde is genoeg.
                    if s.frames % 40 == 0 {
                        s.name = out.name();
                    }
                    s.frames += 1;
                }
            }
        }

        next += period;
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else if now - next > period * 4 {
            // Ver achter (bijv. na slaapstand): niet inhalen, opnieuw beginnen.
            next = now;
        }
    }

    let universes = in_use.list();
    for out in outputs.iter_mut() {
        out.shutdown(&universes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorded {
        frames: Vec<(u16, u8)>,
        shutdown: bool,
    }

    struct TestOutput(Arc<Mutex<Recorded>>);

    impl DmxOutput for TestOutput {
        fn name(&self) -> String {
            "test".into()
        }
        fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
            self.0.lock().unwrap().frames.push((universe, data[0]));
            Ok(())
        }
        fn shutdown(&mut self, _universes: &[u16]) {
            self.0.lock().unwrap().shutdown = true;
        }
    }

    struct FailingOutput;

    impl DmxOutput for FailingOutput {
        fn name(&self) -> String {
            "kapot".into()
        }
        fn send(&mut self, _: u16, _: &[u8; CHANNELS]) -> io::Result<()> {
            Err(io::Error::other("netwerk onbereikbaar"))
        }
    }

    #[test]
    fn stuurt_alle_universes_en_volgt_wijzigingen() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(2)));
        let rec = Arc::new(Mutex::new(Recorded::default()));
        let mut engine =
            OutputEngine::start(state.clone(), vec![Box::new(TestOutput(rec.clone()))], 44);

        state.write().unwrap().set(2, 1, 200).unwrap();
        thread::sleep(Duration::from_millis(150));
        engine.stop();

        let r = rec.lock().unwrap();
        assert!(r.shutdown, "uitgang moet netjes worden afgesloten");
        assert!(r.frames.iter().any(|f| f.0 == 1));
        assert!(r.frames.contains(&(2, 200)), "wijziging moet worden verstuurd");
        // Bij 44 fps horen er in 150 ms ruwweg 6 frames van 2 universes te zijn.
        assert!(r.frames.len() >= 6, "te weinig frames: {}", r.frames.len());
    }

    #[test]
    fn uitgangen_wisselen_zonder_te_stoppen() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(1)));
        let first = Arc::new(Mutex::new(Recorded::default()));
        let second = Arc::new(Mutex::new(Recorded::default()));
        let mut engine = OutputEngine::start(state, vec![Box::new(TestOutput(first.clone()))], 44);
        thread::sleep(Duration::from_millis(60));
        engine.set_outputs(vec![Box::new(TestOutput(second.clone()))]);
        thread::sleep(Duration::from_millis(80));
        engine.stop();
        assert!(first.lock().unwrap().shutdown, "oude uitgang moet worden afgesloten");
        assert!(!second.lock().unwrap().frames.is_empty(), "nieuwe uitgang moet frames krijgen");
        assert!(second.lock().unwrap().shutdown);
    }

    struct OwnOutput(TestOutput);

    impl DmxOutput for OwnOutput {
        fn name(&self) -> String {
            "usb".into()
        }
        fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
            self.0.send(universe, data)
        }
        fn is_own(&self) -> bool {
            true
        }
        fn standby(&mut self, _: &[u16]) {
            self.0 .0.lock().unwrap().shutdown = true;
        }
    }

    #[test]
    fn schakelaar_bepaalt_wie_er_stuurt() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(1)));
        let (net, usb) = (Arc::new(Mutex::new(Recorded::default())), Arc::default());
        let gate = Gate::default();
        gate.set(Sending::Nothing);
        let mut engine = OutputEngine::start_gated(
            state,
            vec![
                Box::new(TestOutput(net.clone())),
                Box::new(OwnOutput(TestOutput(Arc::clone(&usb)))),
            ],
            44,
            None,
            gate.clone(),
        );
        let wait = || thread::sleep(Duration::from_millis(100));
        let count = |r: &Arc<Mutex<Recorded>>| r.lock().unwrap().frames.len();
        wait();
        assert_eq!((count(&net), count(&usb)), (0, 0));
        assert!(engine.status().iter().all(|s| s.standby && s.ok));
        assert!(!usb.lock().unwrap().shutdown, "stuurde nog niet, dus ook niets te stoppen");
        gate.set(Sending::OwnOnly);
        wait();
        assert!(count(&net) == 0 && count(&usb) > 0);
        gate.set(Sending::All);
        wait();
        assert!(count(&net) > 0);
        assert!(engine.status().iter().all(|s| !s.standby));
        gate.set(Sending::Nothing);
        wait();
        assert!(usb.lock().unwrap().shutdown);
        let n = count(&net);
        wait();
        assert_eq!(count(&net), n);
        engine.stop();
    }

    struct Fixed;
    impl Renderer for Fixed {
        fn render(&self, _: Instant, frames: &mut [(u16, [u8; CHANNELS])]) {
            frames[0].1[0] = frames[0].1[0].max(42);
        }
    }

    #[test]
    fn renderer_vult_de_frames_aan() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(1)));
        let rec = Arc::new(Mutex::new(Recorded::default()));
        let mut engine = OutputEngine::start_with(
            state,
            vec![Box::new(TestOutput(rec.clone()))],
            44,
            Some(Arc::new(Fixed)),
        );
        thread::sleep(Duration::from_millis(60));
        engine.stop();
        assert!(rec.lock().unwrap().frames.contains(&(1, 42)));
    }

    #[test]
    fn alleen_gebruikte_universes_gaan_het_netwerk_op() {
        struct Uses(Mutex<Vec<u16>>);
        impl Renderer for Uses {
            fn render(&self, _: Instant, _: &mut [(u16, [u8; CHANNELS])]) {}
            fn used(&self) -> Option<Vec<u16>> {
                Some(self.0.lock().unwrap().clone())
            }
        }
        struct Net(TestOutput, Arc<Mutex<Vec<u16>>>);
        impl DmxOutput for Net {
            fn name(&self) -> String {
                "net".into()
            }
            fn send(&mut self, universe: u16, data: &[u8; CHANNELS]) -> io::Result<()> {
                self.0.send(universe, data)
            }
            fn release(&mut self, universes: &[u16]) {
                self.1.lock().unwrap().extend(universes);
            }
        }
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(4)));
        let uses = Arc::new(Uses(Mutex::new(vec![2])));
        let (net, usb): (Arc<Mutex<Recorded>>, Arc<Mutex<Recorded>>) = Default::default();
        let released: Arc<Mutex<Vec<u16>>> = Arc::default();
        let mut engine = OutputEngine::start_with(
            state.clone(),
            vec![
                Box::new(Net(TestOutput(net.clone()), released.clone())),
                Box::new(OwnOutput(TestOutput(usb.clone()))),
            ],
            44,
            Some(uses.clone()),
        );
        let seen = |r: &Arc<Mutex<Recorded>>| {
            r.lock().unwrap().frames.clear();
            thread::sleep(Duration::from_millis(200));
            let mut l: Vec<u16> = r.lock().unwrap().frames.iter().map(|f| f.0).collect();
            l.sort_unstable();
            l.dedup();
            l
        };
        assert_eq!(seen(&net), [2]);
        assert_eq!(seen(&usb), [1, 2, 3, 4], "een eigen adapter krijgt altijd alles");
        // Een los kanaal telt ook.
        state.write().unwrap().set(4, 1, 9).unwrap();
        thread::sleep(Duration::from_millis(100));
        assert_eq!(seen(&net), [2, 4]);
        // Niets meer in gebruik, en universe 4 bestaat niet meer: nog even nullen, dan stil.
        uses.0.lock().unwrap().clear();
        state.write().unwrap().resize(3);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(seen(&net), [2, 4]);
        assert!(net.lock().unwrap().frames.iter().all(|f| f.1 == 0), "op 0");
        assert!(released.lock().unwrap().is_empty());
        thread::sleep(LINGER);
        assert_eq!(seen(&net), [0u16; 0]);
        assert_eq!(*released.lock().unwrap(), [2, 4]);
        engine.stop();
    }

    struct Crashing;
    impl Renderer for Crashing {
        fn render(&self, _: Instant, _: &mut [(u16, [u8; CHANNELS])]) {
            panic!("expres kapot");
        }
    }

    #[test]
    fn uitvoer_loopt_door_als_de_show_crasht() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(1)));
        state.write().unwrap().set(1, 1, 9).unwrap();
        let rec = Arc::new(Mutex::new(Recorded::default()));
        let mut engine = OutputEngine::start_with(
            state,
            vec![Box::new(TestOutput(rec.clone()))],
            44,
            Some(Arc::new(Crashing)),
        );
        // Ruim wachten: op een drukke testmachine kan een paniek even duren.
        let start = Instant::now();
        while rec.lock().unwrap().frames.len() < 3 && start.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(20));
        }
        engine.stop();
        let r = rec.lock().unwrap();
        assert!(r.frames.len() >= 3, "frames gaan door: {}", r.frames.len());
        assert!(r.frames.iter().all(|f| *f == (1, 9)));
    }

    #[test]
    fn fouten_komen_in_de_status() {
        let state: SharedState = Arc::new(RwLock::new(DmxState::new(1)));
        let mut engine = OutputEngine::start(state, vec![Box::new(FailingOutput)], 44);
        thread::sleep(Duration::from_millis(60));
        let st = engine.status();
        engine.stop();
        assert_eq!(st.len(), 1);
        assert!(!st[0].ok);
        assert_eq!(st[0].last_error.as_deref(), Some("netwerk onbereikbaar"));
    }
}
