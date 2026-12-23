//! Een geluidsingang openen en er LTC uit lezen.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sterklicht_lang::tr;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, StreamConfig, StreamError};
use serde::Serialize;

use crate::ltc::{LtcChannels, LtcMsg};

/// Een geluidsingang van deze computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioInput {
    pub id: String,
    pub name: String,
}

/// Alle geluidsingangen, zonder de standaardingang.
pub fn inputs() -> Vec<AudioInput> {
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

enum Event {
    Time(LtcMsg, Instant),
    Lost(String),
}

/// Een open ingang. Bij het weggooien stopt het luisteren.
pub struct LtcInput {
    _stream: cpal::Stream,
    events: Receiver<Event>,
    loud: Arc<AtomicBool>,
}

impl LtcInput {
    /// Opent een ingang uit [`inputs`]; leeg is de standaardingang.
    pub fn open(id: &str) -> Result<Self, String> {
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
        match format {
            SampleFormat::I8 => Self::start::<i8>(&device, &config),
            SampleFormat::U8 => Self::start::<u8>(&device, &config),
            SampleFormat::I16 => Self::start::<i16>(&device, &config),
            SampleFormat::U16 => Self::start::<u16>(&device, &config),
            SampleFormat::I24 => Self::start::<cpal::I24>(&device, &config),
            SampleFormat::I32 => Self::start::<i32>(&device, &config),
            SampleFormat::F32 => Self::start::<f32>(&device, &config),
            SampleFormat::F64 => Self::start::<f64>(&device, &config),
            other => Err(
                tr!("geluidsformaat {other} wordt niet ondersteund" => "audio format {other} is not supported"),
            ),
        }
    }

    fn start<T: SizedSample>(device: &Device, config: &StreamConfig) -> Result<Self, String>
    where
        f32: FromSample<T>,
    {
        let (tx, events) = mpsc::channel();
        let loud = Arc::new(AtomicBool::new(false));
        let (channels, rate) = (config.channels.max(1) as usize, config.sample_rate);
        let mut reader = LtcChannels::new(rate, channels);
        let (heard, times): (_, Sender<Event>) = (loud.clone(), tx.clone());
        let stream = device
            .build_input_stream(
                config,
                move |data: &[T], _: &_| {
                    let now = Instant::now();
                    let frames = data.len() / channels;
                    for (i, frame) in data.chunks_exact(channels).enumerate() {
                        let samples = frame.iter().map(|s| f32::from_sample_(*s));
                        if let Some(m) = reader.read(samples) {
                            // Het blok is net vol; dit punt ligt dus iets terug.
                            let ago = (frames - i) as f64 / rate as f64;
                            let at = now.checked_sub(Duration::from_secs_f64(ago)).unwrap_or(now);
                            let _ = times.send(Event::Time(m, at));
                        }
                    }
                    if reader.loud() {
                        heard.store(true, Ordering::Relaxed);
                    }
                },
                move |e| match e {
                    // Een gemist stukje geluid herstelt zichzelf.
                    StreamError::BufferUnderrun => {}
                    e => drop(tx.send(Event::Lost(why(e)))),
                },
                None,
            )
            .map_err(why)?;
        stream.play().map_err(why)?;
        Ok(Self { _stream: stream, events, loud })
    }

    /// Wacht hooguit `timeout` op een tijd, met het moment waarop het beeld
    /// afgelopen was. Een fout betekent: opnieuw openen.
    pub fn poll(&self, timeout: Duration) -> Result<Option<(LtcMsg, Instant)>, String> {
        match self.events.recv_timeout(timeout) {
            Ok(Event::Time(m, at)) => Ok(Some((m, at))),
            Ok(Event::Lost(e)) => Err(e),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => {
                Err(tr("het luisteren is gestopt", "listening has stopped").into())
            }
        }
    }

    /// Kwam er geluid binnen sinds de vorige keer vragen?
    pub fn heard(&self) -> bool {
        self.loud.swap(false, Ordering::Relaxed)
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
