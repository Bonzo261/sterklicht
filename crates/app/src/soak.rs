//! Duurtest: de show draait lang achter elkaar terwijl er voortdurend wordt
//! bediend. Staat standaard uit; starten met
//!
//! ```text
//! SOAK_SECS=14400 cargo test --release -p sterklicht soak -- --ignored --nocapture
//! ```
//!
//! (14400 seconden = 4 uur). Controleert dat de uitvoer nooit stilvalt, dat er
//! geen fout optreedt en dat de show bewaard kan blijven worden.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use sterklicht_core::{DmxOutput, DmxState, OutputEngine, Renderer, CHANNELS};
use sterklicht_show::Show;

use crate::actions::{self, Action};
use crate::show::{ShowCmd, ShowControl, ShowRenderer};

#[derive(Default)]
struct Stats {
    frames: u64,
    last: Option<Instant>,
    max_gap: Duration,
}

struct Counter(Arc<Mutex<Stats>>);

impl DmxOutput for Counter {
    fn name(&self) -> String {
        "teller".into()
    }
    fn send(&mut self, universe: u16, _data: &[u8; CHANNELS]) -> io::Result<()> {
        if universe == 1 {
            let mut s = self.0.lock().unwrap();
            let now = Instant::now();
            if let Some(l) = s.last {
                s.max_gap = s.max_gap.max(now - l);
            }
            s.last = Some(now);
            s.frames += 1;
        }
        Ok(())
    }
}

fn cmd(show: &ShowControl, json: &str) -> Result<(), String> {
    let c: ShowCmd = serde_json::from_str(json).map_err(|e| e.to_string())?;
    show.apply(c).map(|_| ())
}

/// Eenvoudige pseudo-willekeur (altijd dezelfde reeks, dus herhaalbaar).
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

#[test]
#[ignore]
fn soak() {
    let secs: u64 = std::env::var("SOAK_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let show = ShowControl::new(Show::default(), None, 2);
    for c in [
        r#"{"op":"patch_add","count":24,"fixture":{"number":1,"type_key":"sterklicht/dimmer","mode":"1-kanaals","universe":1,"address":1}}"#,
        r#"{"op":"patch_add","count":8,"fixture":{"number":101,"type_key":"sterklicht/rgbw","mode":"4-kanaals","universe":2,"address":1}}"#,
    ] {
        cmd(&show, c).expect("patch");
    }
    let dmx = Arc::new(RwLock::new(DmxState::new(2)));
    let stats = Arc::new(Mutex::new(Stats::default()));
    let renderer: Arc<dyn Renderer> = Arc::new(ShowRenderer(show.core.clone()));
    let mut engine = OutputEngine::start_with(
        dmx.clone(),
        vec![Box::new(Counter(stats.clone()))],
        44,
        Some(renderer),
    );

    let stop = Arc::new(AtomicBool::new(false));
    // Net als de schermen: tien keer per seconde de uitvoer en de stand opvragen.
    let watcher = {
        let (show, stop) = (show.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let _ = show.output();
                let _ = show.playback();
                let _ = show.data();
                thread::sleep(Duration::from_millis(100));
            }
        })
    };

    let start = Instant::now();
    let mut rng = Rng(42);
    let mut ops = 0u64;
    let mut errors = 0u64;
    let mut last_report = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        let f = rng.next(32) + 1;
        let r = match rng.next(14) {
            0 => cmd(
                &show,
                &format!(
                    r#"{{"op":"command","text":"{f} thru {} @ {}"}}"#,
                    f + rng.next(8),
                    rng.next(101)
                ),
            ),
            1 => cmd(&show, r#"{"op":"command","text":"101 thru 108 @ vol"}"#),
            2 => cmd(&show, r#"{"op":"record","number":null,"mode":"track"}"#),
            3 | 4 => cmd(&show, r#"{"op":"go"}"#),
            5 => cmd(&show, r#"{"op":"back"}"#),
            6 => cmd(&show, r#"{"op":"pause"}"#),
            7 => cmd(&show, r#"{"op":"clear"}"#),
            8 => {
                let id = rng.next(5) + 1;
                cmd(
                    &show,
                    &format!(r#"{{"op":"store_sub","id":{id},"name":"S{id}","merge":false}}"#),
                )
            }
            9 => {
                actions::run(&show, Action::Sub(rng.next(5) as u32 + 1), Some(rng.next(256) as u8));
                Ok(())
            }
            10 => {
                actions::run(&show, Action::Grandmaster, Some(rng.next(256) as u8));
                Ok(())
            }
            11 => {
                if rng.next(20) == 0 {
                    actions::run(&show, Action::Blackout, None);
                }
                Ok(())
            }
            12 => {
                // De cuelijst niet eindeloos laten groeien.
                let cues = show.data().cues;
                if cues.len() > 40 {
                    cmd(&show, &format!(r#"{{"op":"delete_cue","number":"{}"}}"#, cues[0].number))
                } else {
                    Ok(())
                }
            }
            _ => {
                let mut dmx = dmx.write().unwrap();
                dmx.set(1, rng.next(512) as u16 + 1, rng.next(256) as u8).map_err(|e| e.to_string())
            }
        };
        if r.is_err() {
            errors += 1;
        }
        ops += 1;
        thread::sleep(Duration::from_millis(5));
        if last_report.elapsed() >= Duration::from_secs(60) {
            last_report = Instant::now();
            let s = stats.lock().unwrap();
            println!(
                "{:>6} s: {} frames, grootste gat {:?}, {} handelingen ({} geweigerd)",
                start.elapsed().as_secs(),
                s.frames,
                s.max_gap,
                ops,
                errors
            );
        }
    }
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    engine.stop();

    let s = stats.lock().unwrap();
    let expected = secs * 44;
    println!(
        "Klaar na {secs} s: {} frames (verwacht ~{expected}), grootste gat {:?}, {ops} handelingen ({errors} geweigerd)",
        s.frames, s.max_gap
    );
    assert!(s.frames >= expected * 9 / 10, "te weinig frames: {}", s.frames);
    assert!(s.max_gap < Duration::from_millis(250), "uitvoer viel {:?} stil", s.max_gap);
    // De show is nog te bewaren en weer in te lezen.
    let text = show.lock().show.to_json();
    assert!(Show::from_json(&text).is_ok());
}
