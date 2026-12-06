//! Koppeling tussen een bedieningspaneel (nu de BCF2000) en de DMX-kanalen.
//!
//! De 8 faders van het paneel bedienen een "bank" van 8 kanalen in één
//! universe. Zo werkt het paneel:
//!
//! - fader 1–8: kanaal (begin van de bank + 0..7);
//! - bovenste knoppenrij 1–8: kanaal aan op vol, of weer uit; het lampje
//!   brandt als het kanaal aan staat;
//! - onderste knoppenrij 5 en 6: vorige / volgende universe;
//! - onderste knoppenrij 7 en 8: vorige / volgende 8 kanalen.
//!
//! Verandert een kanaal ergens anders (op een scherm, of "Alles uit"), dan
//! bewegen de motorfaders mee. Een fader die net is aangeraakt, krijgt even
//! geen terugkoppeling, zodat de motor niet tegen je hand in duwt.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use sterklicht_control::{ControlEvent, Feedback, SharedSurface, SurfaceMsg};
use sterklicht_core::SharedState;
use tokio::sync::broadcast;

use crate::web::{to_json, ServerMsg};

/// Aantal faders per bank.
pub const BANK: u16 = 8;
/// Hoogste beginkanaal van een bank (505–512).
pub const LAST_BANK_START: u16 = 512 - BANK + 1;

/// Hoe lang een aangeraakte fader geen terugkoppeling krijgt.
const HANDS_OFF: Duration = Duration::from_millis(300);

const BTN_UNIVERSE_DOWN: u8 = 12;
const BTN_UNIVERSE_UP: u8 = 13;
const BTN_BANK_DOWN: u8 = 14;
const BTN_BANK_UP: u8 = 15;

/// Wat de schermen over het paneel weten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SurfaceInfo {
    /// Naam van het verbonden paneel, of `None` als er geen is.
    pub name: Option<String>,
    pub universe: u16,
    pub first_channel: u16,
    pub size: u16,
}

impl SurfaceInfo {
    pub fn new() -> Self {
        Self { name: None, universe: 1, first_channel: 1, size: BANK }
    }
}

pub type SharedInfo = Arc<Mutex<SurfaceInfo>>;

/// Rondt een beginkanaal af naar het begin van een bank (1, 9, 17, …).
pub fn bank_start(channel: u16) -> u16 {
    let c = channel.clamp(1, 512);
    ((c - 1) / BANK) * BANK + 1
}

/// De logica van de koppeling, los van MIDI en threads (zodat hij te testen is).
pub struct Link {
    dmx: SharedState,
    info: SharedInfo,
    universes: u16,
    last_fader: [Option<u8>; 8],
    last_led: [Option<bool>; 8],
    touched: [Option<Instant>; 8],
    /// Knoppen waarvan het lampje uit moet (bank-knoppen).
    clear_leds: Vec<u8>,
}

impl Link {
    pub fn new(dmx: SharedState, info: SharedInfo, universes: u16) -> Self {
        Self {
            dmx,
            info,
            universes,
            last_fader: [None; 8],
            last_led: [None; 8],
            touched: [None; 8],
            clear_leds: Vec::new(),
        }
    }

    fn bank(&self) -> (u16, u16) {
        let i = self.info.lock().map(|i| i.clone()).unwrap_or_else(|_| SurfaceInfo::new());
        (i.universe, i.first_channel)
    }

    fn value(&self, universe: u16, channel: u16) -> u8 {
        self.dmx.read().ok().and_then(|d| d.universe(universe).ok()?.get(channel).ok()).unwrap_or(0)
    }

    fn set(&self, universe: u16, channel: u16, value: u8) -> Option<ServerMsg> {
        let mut d = self.dmx.write().ok()?;
        d.set(universe, channel, value).ok()?;
        Some(ServerMsg::Set { universe, channel, value })
    }

    fn info_msg(&self) -> ServerMsg {
        ServerMsg::Surface(
            self.info.lock().map(|i| i.clone()).unwrap_or_else(|_| SurfaceInfo::new()),
        )
    }

    /// Verwerkt een melding van het paneel. Geeft de berichten voor de schermen terug.
    pub fn handle(&mut self, msg: SurfaceMsg, now: Instant) -> Vec<ServerMsg> {
        match msg {
            SurfaceMsg::Connected(name) => {
                if let Ok(mut i) = self.info.lock() {
                    i.name = Some(name);
                }
                // Alles opnieuw naar het paneel sturen.
                self.last_fader = [None; 8];
                self.last_led = [None; 8];
                self.touched = [None; 8];
                self.clear_leds =
                    vec![BTN_UNIVERSE_DOWN, BTN_UNIVERSE_UP, BTN_BANK_DOWN, BTN_BANK_UP];
                vec![self.info_msg()]
            }
            SurfaceMsg::Disconnected => {
                if let Ok(mut i) = self.info.lock() {
                    i.name = None;
                }
                vec![self.info_msg()]
            }
            SurfaceMsg::Event(ev) => self.event(ev, now),
        }
    }

    fn event(&mut self, ev: ControlEvent, now: Instant) -> Vec<ServerMsg> {
        let (universe, first) = self.bank();
        match ev {
            ControlEvent::Fader { index, level } if index < 8 => {
                let i = index as usize;
                self.touched[i] = Some(now);
                self.last_fader[i] = Some(level);
                self.set(universe, first + index as u16, level).into_iter().collect()
            }
            ControlEvent::Button { index, pressed: true } if index < 8 => {
                let ch = first + index as u16;
                let new = if self.value(universe, ch) > 0 { 0 } else { 255 };
                self.set(universe, ch, new).into_iter().collect()
            }
            ControlEvent::Button { index, pressed: true }
                if (BTN_UNIVERSE_DOWN..=BTN_BANK_UP).contains(&index) =>
            {
                // Lampje weer uit: dan werkt de knop ook als hij als schakelaar staat ingesteld.
                self.clear_leds.push(index);
                let (u, f) = match index {
                    BTN_UNIVERSE_DOWN => (universe.saturating_sub(1).max(1), first),
                    BTN_UNIVERSE_UP => ((universe + 1).min(self.universes), first),
                    BTN_BANK_DOWN => (universe, first.saturating_sub(BANK).max(1)),
                    _ => (universe, (first + BANK).min(LAST_BANK_START)),
                };
                self.move_bank(u, f)
            }
            _ => Vec::new(),
        }
    }

    /// Verplaatst de bank (ook vanaf een scherm). Geeft het bericht voor de schermen.
    pub fn move_bank(&mut self, universe: u16, first: u16) -> Vec<ServerMsg> {
        set_bank(&self.info, self.universes, universe, first);
        vec![self.info_msg()]
    }

    /// Wat er naar het paneel moet om het gelijk te trekken met de DMX.
    pub fn feedback(&mut self, now: Instant) -> Vec<Feedback> {
        let (universe, first) = self.bank();
        let mut out = Vec::new();
        for index in self.clear_leds.drain(..) {
            out.push(Feedback::Button { index, lit: false });
        }
        for i in 0..8u8 {
            let v = self.value(universe, first + i as u16);
            let k = i as usize;
            let hands_on = self.touched[k].is_some_and(|t| now.duration_since(t) < HANDS_OFF);
            if !hands_on && self.last_fader[k] != Some(v) {
                self.last_fader[k] = Some(v);
                out.push(Feedback::Fader { index: i, level: v });
            }
            let lit = v > 0;
            if self.last_led[k] != Some(lit) {
                self.last_led[k] = Some(lit);
                out.push(Feedback::Button { index: i, lit });
            }
        }
        out
    }
}

/// Zet de bank, binnen de grenzen. Geeft `false` als de universe niet bestaat.
pub fn set_bank(info: &SharedInfo, universes: u16, universe: u16, first: u16) -> bool {
    if universe < 1 || universe > universes {
        return false;
    }
    if let Ok(mut i) = info.lock() {
        i.universe = universe;
        i.first_channel = bank_start(first);
    }
    true
}

/// Start de thread die paneel en DMX aan elkaar knoopt.
pub fn spawn(
    mut link: Link,
    events: Receiver<SurfaceMsg>,
    surface: SharedSurface,
    screens: broadcast::Sender<String>,
) {
    thread::Builder::new()
        .name("paneel".into())
        .spawn(move || {
            let mut connected = false;
            let mut failed = false;
            loop {
                let first = match events.recv_timeout(Duration::from_millis(20)) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                for m in first.into_iter().chain(events.try_iter()) {
                    match &m {
                        SurfaceMsg::Connected(_) => {
                            connected = true;
                            failed = false;
                        }
                        SurfaceMsg::Disconnected => connected = false,
                        SurfaceMsg::Event(_) => {}
                    }
                    for out in link.handle(m, Instant::now()) {
                        let _ = screens.send(to_json(&out));
                    }
                }
                if !connected {
                    continue;
                }
                let fb = link.feedback(Instant::now());
                if fb.is_empty() {
                    continue;
                }
                let Ok(mut guard) = surface.lock() else { return };
                let Some(dev) = guard.as_mut() else { continue };
                for f in fb {
                    if let Err(e) = dev.send(f) {
                        if !failed {
                            log::warn!("Kan niet naar {} sturen: {e}", dev.name());
                            failed = true;
                        }
                    }
                }
            }
        })
        .expect("kan de paneel-thread niet starten");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::RwLock;
    use sterklicht_core::DmxState;

    fn link() -> Link {
        let dmx = Arc::new(RwLock::new(DmxState::new(2)));
        Link::new(dmx, Arc::new(Mutex::new(SurfaceInfo::new())), 2)
    }

    fn connect(l: &mut Link, now: Instant) {
        l.handle(SurfaceMsg::Connected("BCF2000".into()), now);
        l.feedback(now);
    }

    fn fader(index: u8, level: u8) -> SurfaceMsg {
        SurfaceMsg::Event(ControlEvent::Fader { index, level })
    }

    fn button(index: u8) -> SurfaceMsg {
        SurfaceMsg::Event(ControlEvent::Button { index, pressed: true })
    }

    #[test]
    fn banken_beginnen_op_veelvouden_van_8_plus_1() {
        assert_eq!(bank_start(1), 1);
        assert_eq!(bank_start(8), 1);
        assert_eq!(bank_start(9), 9);
        assert_eq!(bank_start(512), 505);
        assert_eq!(bank_start(0), 1);
    }

    #[test]
    fn fader_zet_kanaal_in_de_bank() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        let out = l.handle(fader(2, 200), now);
        assert!(matches!(out[..], [ServerMsg::Set { universe: 1, channel: 3, value: 200 }]));
        assert_eq!(l.value(1, 3), 200);
    }

    #[test]
    fn motorfader_volgt_het_scherm_maar_niet_je_hand() {
        let mut l = link();
        let t0 = Instant::now();
        connect(&mut l, t0);
        // Op een scherm gezet: de motorfader moet mee.
        l.dmx.write().unwrap().set(1, 1, 128).unwrap();
        let fb = l.feedback(t0);
        assert!(fb.contains(&Feedback::Fader { index: 0, level: 128 }));
        assert!(fb.contains(&Feedback::Button { index: 0, lit: true }));
        // Zelf aan de fader: geen terugkoppeling van dezelfde waarde.
        l.handle(fader(1, 90), t0);
        assert!(l.feedback(t0).iter().all(|f| !matches!(f, Feedback::Fader { index: 1, .. })));
        // Tijdens het vasthouden verandert het scherm de waarde: pas na de pauze terug.
        l.dmx.write().unwrap().set(1, 2, 10).unwrap();
        assert!(l
            .feedback(t0 + Duration::from_millis(100))
            .iter()
            .all(|f| !matches!(f, Feedback::Fader { index: 1, .. })));
        let later = l.feedback(t0 + Duration::from_millis(400));
        assert!(later.contains(&Feedback::Fader { index: 1, level: 10 }));
    }

    #[test]
    fn knop_zet_kanaal_vol_en_weer_uit() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.handle(button(4), now);
        assert_eq!(l.value(1, 5), 255);
        l.handle(button(4), now);
        assert_eq!(l.value(1, 5), 0);
        // Loslaten doet niets.
        l.handle(SurfaceMsg::Event(ControlEvent::Button { index: 4, pressed: false }), now);
        assert_eq!(l.value(1, 5), 0);
    }

    #[test]
    fn bank_en_universe_verschuiven_binnen_de_grenzen() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.handle(button(BTN_BANK_DOWN), now);
        assert_eq!(l.bank(), (1, 1));
        l.handle(button(BTN_BANK_UP), now);
        assert_eq!(l.bank(), (1, 9));
        l.handle(fader(0, 50), now);
        assert_eq!(l.value(1, 9), 50);
        l.handle(button(BTN_UNIVERSE_UP), now);
        l.handle(button(BTN_UNIVERSE_UP), now);
        assert_eq!(l.bank(), (2, 9));
        for _ in 0..70 {
            l.handle(button(BTN_BANK_UP), now);
        }
        assert_eq!(l.bank(), (2, 505));
        l.handle(button(BTN_UNIVERSE_DOWN), now);
        assert_eq!(l.bank(), (1, 505));
        // De lampjes van de bankknoppen gaan weer uit.
        assert!(l
            .feedback(now)
            .contains(&Feedback::Button { index: BTN_UNIVERSE_DOWN, lit: false }));
    }

    #[test]
    fn nieuwe_bank_zet_de_motorfaders_goed() {
        let mut l = link();
        let now = Instant::now();
        connect(&mut l, now);
        l.dmx.write().unwrap().set(1, 10, 77).unwrap();
        l.handle(button(BTN_BANK_UP), now);
        let fb = l.feedback(now);
        assert!(fb.contains(&Feedback::Fader { index: 1, level: 77 }));
    }

    #[test]
    fn ongeldige_universe_wordt_geweigerd() {
        let info = Arc::new(Mutex::new(SurfaceInfo::new()));
        assert!(!set_bank(&info, 2, 3, 1));
        assert!(!set_bank(&info, 2, 0, 1));
        assert!(set_bank(&info, 2, 2, 20));
        assert_eq!(info.lock().unwrap().first_channel, 17);
    }
}
