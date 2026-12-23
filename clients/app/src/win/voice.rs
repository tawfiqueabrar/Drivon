//! The microphone and the speakers (WASAPI, through cpal), and the voices
//! that come with Windows.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, Sample, SampleFormat, Stream, StreamConfig};
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, w};

use crate::audio::{Feed, RATE, Sound, for_speakers, listen};
use crate::engine::MicChunk;

fn name(d: &cpal::Device) -> String {
    d.description().map(|d| d.name().to_string()).unwrap_or_default()
}

/// Windows' privacy settings for the microphone: for the user, and for
/// desktop apps. A value that is missing was never changed, so it allows.
pub fn mic_allowed() -> bool {
    let store = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
    let desktop = w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged"
    );
    [
        (HKEY_LOCAL_MACHINE, store),
        (HKEY_CURRENT_USER, store),
        (HKEY_CURRENT_USER, desktop),
    ]
    .into_iter()
    .all(|(root, key)| {
        let mut value = [0u16; 16];
        let mut bytes = size_of_val(&value) as u32;
        // SAFETY: the buffer and its size in bytes belong together.
        let r = unsafe {
            RegGetValueW(
                root,
                key,
                w!("Value"),
                RRF_RT_REG_SZ,
                None,
                Some(value.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        r.is_err() || !String::from_utf16_lossy(&value).starts_with("Deny")
    })
}

pub fn mics() -> Vec<String> {
    let mut out: Vec<String> = cpal::default_host()
        .input_devices()
        .map(|d| d.map(|d| name(&d)).filter(|n| !n.is_empty()).collect())
        .unwrap_or_default();
    out.dedup();
    out
}

/// Closes the microphone when dropped.
struct Open(Arc<AtomicBool>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

const DENIED: &str = "The microphone could not be opened. Check that it is plugged in, and that Windows Settings, \
                      Privacy & security, Microphone lets desktop apps use it.";

/// Windows reports these while the sound goes on: a few lost milliseconds (the
/// PC was busy), or a thread without its extra priority.
fn harmless(e: &cpal::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
    )
}

fn open(wanted: &str) -> Result<(Stream, Feed, Receiver<Sound>), String> {
    let host = cpal::default_host();
    let chosen = (!wanted.is_empty())
        .then(|| host.input_devices().ok()?.find(|d| name(d) == wanted))
        .flatten();
    // One that was unplugged: the default takes its place.
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or("No microphone was found.")?;
    let config = device.default_input_config().map_err(|e| format!("{DENIED} ({e})"))?;
    let feed = Feed::new(config.sample_rate(), config.channels());
    let (tx, rx) = channel();
    let stream = input(&device, config.sample_format(), config.into(), tx)?;
    stream.play().map_err(|e| format!("{DENIED} ({e})"))?;
    Ok((stream, feed, rx))
}

pub fn mic(wanted: &str, to: Box<dyn FnMut(MicChunk) + Send>) -> Result<Box<dyn Any + Send>, String> {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(path) = std::env::var_os("DRIVON_MIC_FILE") {
        return recording(&path, stop, to);
    }
    let (ready, opened) = channel::<Result<(), String>>();
    let wanted = wanted.to_string();
    let end = stop.clone();
    // The stream lives and ends on a thread of its own.
    std::thread::Builder::new()
        .name("microphone".into())
        .spawn(move || {
            let first = match open(&wanted) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            let _ = ready.send(Ok(()));
            listen(first, || open(&wanted), &end, to);
        })
        .map_err(|e| format!("microphone: {e}"))?;
    opened
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err(DENIED.into()))?;
    Ok(Box::new(Open(stop)))
}

/// For tests on a PC with no microphone: a file of 16-bit mono samples at
/// `RATE`, at the speed of speech, over and over.
fn recording(
    path: &std::ffi::OsStr,
    stop: Arc<AtomicBool>,
    mut to: Box<dyn FnMut(MicChunk) + Send>,
) -> Result<Box<dyn Any + Send>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read DRIVON_MIC_FILE: {e}"))?;
    let samples: Vec<f32> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
        .collect();
    let end = stop.clone();
    std::thread::spawn(move || {
        let mut feed = Feed::new(RATE, 1);
        for part in samples.chunks(RATE as usize / 25).cycle() {
            if end.load(Ordering::SeqCst) {
                return;
            }
            for c in feed.push(part) {
                to(Ok(c));
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    Ok(Box::new(Open(stop)))
}

fn input(d: &cpal::Device, format: SampleFormat, config: StreamConfig, tx: Sender<Sound>) -> Result<Stream, String> {
    macro_rules! open {
        ($t:ty) => {{
            let failed = tx.clone();
            d.build_input_stream::<$t, _, _>(
                config,
                move |s: &[$t], _: &_| {
                    let _ = tx.send(Ok(s.iter().map(|x| f32::from_sample(*x)).collect()));
                },
                move |e| {
                    if !harmless(&e) {
                        let _ = failed.send(Err(e.to_string()));
                    }
                },
                None,
            )
        }};
    }
    match format {
        SampleFormat::F32 => open!(f32),
        SampleFormat::I16 => open!(i16),
        SampleFormat::I32 => open!(i32),
        SampleFormat::U16 => open!(u16),
        SampleFormat::U8 => open!(u8),
        SampleFormat::F64 => open!(f64),
        f => {
            return Err(format!(
                "This microphone uses a sound format DriVon does not know ({f})."
            ));
        }
    }
    .map_err(|e| format!("{DENIED} ({e})"))
}

enum Say {
    /// 24 kHz mono PCM16, as it arrives.
    Pcm(Vec<u8>),
    Text {
        text: String,
        voice: String,
        rate: f64,
    },
}

/// Plays the agent's voice.
pub struct Speaker {
    tx: Sender<(u64, Say)>,
    /// Goes up when it has to be quiet: what was queued before is dropped.
    round: Arc<AtomicU64>,
    queue: Arc<Mutex<VecDeque<f32>>>,
    until: Arc<Mutex<Instant>>,
}

impl Speaker {
    pub fn start() -> Speaker {
        let (tx, rx) = channel::<(u64, Say)>();
        let round = Arc::new(AtomicU64::new(0));
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let until = Arc::new(Mutex::new(Instant::now()));
        let (r, q, u) = (round.clone(), queue.clone(), until.clone());
        let _ = std::thread::Builder::new().name("speaker".into()).spawn(move || {
            let mut out: Option<(Stream, u32)> = None;
            // Set when the speakers ended: they are opened again for the next sound.
            let lost = Arc::new(AtomicBool::new(false));
            for (n, say) in rx {
                if n != r.load(Ordering::SeqCst) {
                    continue;
                }
                let (pcm, rate) = match say {
                    Say::Pcm(p) => (p, RATE),
                    Say::Text { text, voice, rate } => match synthesize(&text, &voice, rate) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("voice: {e}");
                            continue;
                        }
                    },
                };
                if lost.swap(false, Ordering::SeqCst) {
                    out = None;
                }
                if out.is_none() {
                    out = open_speakers(q.clone(), lost.clone())
                        .map_err(|e| eprintln!("speakers: {e}"))
                        .ok();
                }
                let Some((_, speakers)) = &out else { continue };
                if n != r.load(Ordering::SeqCst) {
                    continue; // hushed while it was made
                }
                // for_speakers reads its input as 24 kHz: scale for others.
                let to = (f64::from(*speakers) * f64::from(RATE) / f64::from(rate)) as u32;
                let samples = for_speakers(&pcm, to);
                let mut q = q.lock().unwrap_or_else(|e| e.into_inner());
                q.extend(samples);
                let left = Duration::from_secs_f64(q.len() as f64 / f64::from(*speakers));
                *u.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now() + left + Duration::from_millis(250);
            }
        });
        Speaker {
            tx,
            round,
            queue,
            until,
        }
    }

    fn send(&self, s: Say) {
        let _ = self.tx.send((self.round.load(Ordering::SeqCst), s));
    }

    pub fn play(&self, pcm: Vec<u8>) {
        self.send(Say::Pcm(pcm));
    }

    pub fn speak(&self, text: &str, voice: &str, rate: f64) {
        self.hush();
        self.send(Say::Text {
            text: text.chars().take(1500).collect(),
            voice: voice.into(),
            rate,
        });
    }

    pub fn hush(&self) {
        self.round.fetch_add(1, Ordering::SeqCst);
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.until.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    pub fn sounding(&self) -> bool {
        *self.until.lock().unwrap_or_else(|e| e.into_inner()) > Instant::now()
    }
}

fn open_speakers(queue: Arc<Mutex<VecDeque<f32>>>, lost: Arc<AtomicBool>) -> Result<(Stream, u32), String> {
    let device = cpal::default_host().default_output_device().ok_or("no speakers")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let (rate, channels, format) = (
        config.sample_rate(),
        usize::from(config.channels()),
        config.sample_format(),
    );
    let config: StreamConfig = config.into();
    macro_rules! open {
        ($t:ty) => {
            device.build_output_stream::<$t, _, _>(
                config,
                move |out: &mut [$t], _: &_| {
                    let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                    for frame in out.chunks_mut(channels) {
                        let v = <$t>::from_sample(q.pop_front().unwrap_or(0.0));
                        frame.fill(v);
                    }
                },
                move |e| {
                    if !harmless(&e) {
                        eprintln!("speakers: {e}");
                        lost.store(true, Ordering::SeqCst);
                    }
                },
                None,
            )
        };
    }
    let stream = match format {
        SampleFormat::F32 => open!(f32),
        SampleFormat::I16 => open!(i16),
        SampleFormat::I32 => open!(i32),
        f => return Err(format!("unknown sound format {f}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

pub fn voices() -> Vec<String> {
    let read = || -> windows::core::Result<Vec<String>> {
        let mut out = vec![];
        for v in SpeechSynthesizer::AllVoices()? {
            out.push(format!("{} ({})", v.DisplayName()?, v.Language()?));
        }
        Ok(out)
    };
    read().unwrap_or_default()
}

/// The text as PCM16 mono, and its rate.
fn synthesize(text: &str, voice: &str, rate: f64) -> Result<(Vec<u8>, u32), String> {
    let run = || -> windows::core::Result<Vec<u8>> {
        let s = SpeechSynthesizer::new()?;
        for v in SpeechSynthesizer::AllVoices()? {
            if format!("{} ({})", v.DisplayName()?, v.Language()?) == voice {
                s.SetVoice(&v)?;
                break;
            }
        }
        s.Options()?.SetSpeakingRate(rate.clamp(0.5, 2.0))?;
        let stream = s.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.join()?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    wav(&run().map_err(|e| e.to_string())?).ok_or_else(|| "Windows made a sound file of an unknown kind".into())
}

/// The samples of a PCM16 WAV file, its first channel.
fn wav(b: &[u8]) -> Option<(Vec<u8>, u32)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.get(..4)? != b"RIFF" {
        return None;
    }
    let (mut at, mut format) = (12, None);
    loop {
        let (id, size) = (b.get(at..at + 4)?, u32_at(at + 4)? as usize);
        let body = at + 8;
        if id == b"fmt " {
            format = Some((usize::from(u16_at(body + 2)?), u32_at(body + 4)?, u16_at(body + 14)?));
        } else if id == b"data" {
            let (channels, rate, 16) = format? else { return None };
            let data = &b[body..(body + size).min(b.len())];
            let first = data
                .chunks_exact(channels.max(1) * 2)
                .flat_map(|f| [f[0], f[1]])
                .collect();
            return Some((first, rate));
        }
        at = body + size + size % 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_in_the_sound_is_not_the_end_of_the_microphone() {
        assert!(harmless(&ErrorKind::Xrun.into()));
        assert!(harmless(&ErrorKind::RealtimeDenied.into()));
        assert!(!harmless(&ErrorKind::StreamInvalidated.into()));
        assert!(!harmless(&ErrorKind::DeviceNotAvailable.into()));
    }

    #[test]
    fn windows_can_speak() {
        // SAFETY: a COM apartment for this thread.
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
        };
        if voices().is_empty() {
            eprintln!("skipped: this Windows has no voices");
            return;
        }
        let (pcm, rate) = synthesize("Hello", "", 1.0).unwrap();
        assert!(
            rate >= 8000 && pcm.len() > rate as usize / 4,
            "{} bytes at {rate} Hz",
            pcm.len()
        );
    }
}
