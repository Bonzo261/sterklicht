//! Een geluidsingang openen en er LTC, de maat van de muziek of allebei uit
//! lezen. Een ingang kan vaak maar één keer open, dus delen ze hem.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, StreamConfig, StreamError};
use serde::Serialize;
use sterklicht_lang::tr;

use crate::beat::{Beat, BeatFinder};
use crate::ltc::{LtcChannels, LtcMsg};

/// Een geluidsingang van deze computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioInput {
    pub id: String,
    pub name: String,
}

/// Alle geluidsingangen, zonder de standaardingang.
pub fn inputs() -> Vec<AudioInput> {
    // De telefoon luistert (nog) niet mee.
    if cfg!(target_os = "android") {
        return Vec::new();
    }
    let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
    let mut out: Vec<AudioInput> = devices
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            let name = d.description().ok()?.name().to_string();
            usable(&id).then_some(AudioInput { id, name })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// ALSA noemt elke ingang op een stuk of tien manieren. We houden er één over:
/// met omzetting naar elk formaat, en op naam van de kaart, want de nummers
/// wisselen bij het insteken.
fn usable(id: &str) -> bool {
    let Some(pcm) = id.strip_prefix("alsa:") else { return true };
    pcm.strip_prefix("plughw:CARD=").is_some_and(|c| !c.starts_with(|c: char| c.is_ascii_digit()))
}

/// Een foutmelding in gewone woorden, met de technische reden als die er is.
fn why(e: impl std::fmt::Display) -> String {
    let e = e.to_string();
    if e.contains("no longer available") {
        return tr(
            "de geluidsingang is er niet, of een ander programma gebruikt hem",
            "the audio input is not there, or another program is using it",
        )
        .into();
    }
    match e.split_once("error has occurred: ") {
        Some((_, reason)) => {
            tr!("de geluidsingang doet het niet ({reason})" => "the audio input is not working ({reason})")
        }
        None => {
            tr!("de geluidsingang doet het niet ({e})" => "the audio input is not working ({e})")
        }
    }
}

/// Wat we uit een ingang willen halen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Want {
    pub ltc: bool,
    /// De maat, uit dit kanaal (vanaf 1); 0 is alle kanalen samen.
    pub beat: Option<u16>,
}

/// Wat er op een ingang gehoord is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Heard {
    /// Een LTC-beeld dat op dit moment afgelopen was.
    Time(LtcMsg, Instant),
    /// De maat, met het moment van de laatste tel.
    Beat { bpm: f32, at: Instant },
}

/// Iemand tikt mee: stuurt het zoeken naar de maat bij.
#[derive(Debug, Clone, Copy)]
pub enum Steer {
    /// Op dit moment viel een tel.
    Tap(Instant),
    /// Zoek een tempo in deze buurt.
    Tempo(f32),
}

enum Event {
    Heard(Heard),
    Lost(String),
}

/// Een open ingang. Bij het weggooien stopt het luisteren.
pub struct SoundInput {
    _stream: cpal::Stream,
    events: Receiver<Event>,
    steer: Sender<Steer>,
    loud: Arc<AtomicBool>,
    /// Hoe hard de muziek is (f32, 0..=1).
    level: Arc<AtomicU32>,
}

/// Haalt uit de samples wat we willen weten.
struct Listener {
    ltc: Option<LtcChannels>,
    beat: Option<(u16, BeatFinder)>,
    rate: f64,
    steer: Receiver<Steer>,
}

impl Listener {
    fn new(want: Want, rate: u32, channels: usize, steer: Receiver<Steer>) -> Self {
        Self {
            ltc: want.ltc.then(|| LtcChannels::new(rate, channels)),
            beat: want.beat.map(|c| (c, BeatFinder::new(rate))),
            rate: rate as f64,
            steer,
        }
    }

    /// Een blok geluid dat om `now` binnen was; `frames` geeft per moment de
    /// samples van alle kanalen.
    fn read<I: Iterator<Item = f32> + Clone>(
        &mut self,
        now: Instant,
        count: usize,
        frames: impl Iterator<Item = I>,
        mut out: impl FnMut(Heard),
    ) {
        while let Ok(s) = self.steer.try_recv() {
            let Some((_, f)) = &mut self.beat else { continue };
            match s {
                Steer::Tap(at) => {
                    // Dit blok heeft hij nog niet gehoord.
                    let block = (count as f64 / self.rate) as f32;
                    f.tap(now.saturating_duration_since(at).as_secs_f32() - block);
                }
                Steer::Tempo(bpm) => f.hint(Some(bpm)),
            }
        }
        for (i, frame) in frames.enumerate() {
            // Het blok is net vol; dit punt ligt dus iets terug.
            let back = |more: f64| {
                let ago = (count - i) as f64 / self.rate + more;
                now.checked_sub(Duration::from_secs_f64(ago.max(0.0))).unwrap_or(now)
            };
            if let Some((channel, finder)) = &mut self.beat {
                let x = match *channel {
                    0 => {
                        let (sum, n) = frame.clone().fold((0.0, 0), |(s, n), x| (s + x, n + 1));
                        sum / n.max(1) as f32
                    }
                    c => frame.clone().nth(c as usize - 1).unwrap_or(0.0),
                };
                if let Some(Beat { bpm, ago }) = finder.read(x) {
                    out(Heard::Beat { bpm, at: back(ago as f64) });
                }
            }
            if let Some(m) = self.ltc.as_mut().and_then(|l| l.read(frame)) {
                out(Heard::Time(m, back(0.0)));
            }
        }
    }
}

impl SoundInput {
    /// Opent een ingang uit [`inputs`]; leeg is de standaardingang.
    pub fn open(id: &str, want: Want) -> Result<Self, String> {
        if cfg!(target_os = "android") {
            return Err(tr(
                "de telefoon kan niet meeluisteren",
                "the phone cannot listen to sound",
            )
            .into());
        }
        let host = cpal::default_host();
        let device = if id.is_empty() {
            host.default_input_device().ok_or(tr(
                "deze computer heeft geen geluidsingang",
                "this computer has no audio input",
            ))?
        } else {
            let id = id.parse().map_err(|_| {
                tr("deze geluidsingang bestaat niet", "this audio input does not exist")
            })?;
            host.device_by_id(&id)
                .ok_or(tr("deze geluidsingang is er niet", "this audio input is not there"))?
        };
        let config = device.default_input_config().map_err(why)?;
        let format = config.sample_format();
        let config = config.config();
        if let Some(c) = want.beat.filter(|c| *c > config.channels) {
            // Tijdcode op dezelfde ingang moet dan wel doorlopen.
            if !want.ltc {
                let n = config.channels;
                return Err(
                    tr!("deze ingang heeft geen kanaal {c} (wel 1 tot en met {n})" => "this input has no channel {c} (it has 1 to {n})"),
                );
            }
        }
        match format {
            SampleFormat::I8 => Self::start::<i8>(&device, &config, want),
            SampleFormat::U8 => Self::start::<u8>(&device, &config, want),
            SampleFormat::I16 => Self::start::<i16>(&device, &config, want),
            SampleFormat::U16 => Self::start::<u16>(&device, &config, want),
            SampleFormat::I24 => Self::start::<cpal::I24>(&device, &config, want),
            SampleFormat::I32 => Self::start::<i32>(&device, &config, want),
            SampleFormat::F32 => Self::start::<f32>(&device, &config, want),
            SampleFormat::F64 => Self::start::<f64>(&device, &config, want),
            other => Err(
                tr!("geluidsformaat {other} wordt niet ondersteund" => "audio format {other} is not supported"),
            ),
        }
    }

    fn start<T: SizedSample>(
        device: &Device,
        config: &StreamConfig,
        want: Want,
    ) -> Result<Self, String>
    where
        f32: FromSample<T>,
    {
        let (tx, events) = mpsc::channel();
        let (steer, steer_rx) = mpsc::channel();
        let loud = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicU32::new(0));
        let channels = config.channels.max(1) as usize;
        let mut listener = Listener::new(want, config.sample_rate, channels, steer_rx);
        let (heard, music, lost) = (loud.clone(), level.clone(), tx.clone());
        let stream = device
            .build_input_stream(
                config,
                move |data: &[T], _: &_| {
                    let frames = data
                        .chunks_exact(channels)
                        .map(|f| f.iter().map(|s| f32::from_sample_(*s)));
                    listener.read(Instant::now(), data.len() / channels, frames, |h| {
                        let _ = tx.send(Event::Heard(h));
                    });
                    if listener.ltc.as_ref().is_some_and(LtcChannels::loud) {
                        heard.store(true, Ordering::Relaxed);
                    }
                    if let Some((_, f)) = &listener.beat {
                        music.store(f.level().to_bits(), Ordering::Relaxed);
                    }
                },
                move |e| match e {
                    // Een gemist stukje geluid herstelt zichzelf.
                    StreamError::BufferUnderrun => {}
                    e => drop(lost.send(Event::Lost(why(e)))),
                },
                None,
            )
            .map_err(why)?;
        stream.play().map_err(why)?;
        Ok(Self { _stream: stream, events, steer, loud, level })
    }

    /// Wat er sinds de vorige keer gehoord is, het oudste eerst. Een fout
    /// betekent: opnieuw openen.
    pub fn next(&self) -> Result<Option<Heard>, String> {
        match self.events.try_recv() {
            Ok(Event::Heard(h)) => Ok(Some(h)),
            Ok(Event::Lost(e)) => Err(e),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err(tr("het luisteren is gestopt", "listening has stopped").into())
            }
        }
    }

    pub fn steer(&self, s: Steer) {
        let _ = self.steer.send(s);
    }

    /// Kwam er voor LTC geluid binnen sinds de vorige keer vragen?
    pub fn heard(&self) -> bool {
        self.loud.swap(false, Ordering::Relaxed)
    }

    /// Hoe hard de muziek nu is (RMS), 0..=1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_keer_per_ingang() {
        assert!(usable("alsa:plughw:CARD=PCH,DEV=0"));
        assert!(!usable("alsa:plughw:CARD=0,DEV=0"));
        assert!(!usable("alsa:hw:CARD=PCH,DEV=0"));
        assert!(!usable("alsa:default"));
        assert!(usable("wasapi:{0.0.1.00000000}.{abc}"));
    }
}
