//! Sound as the brain wants it: 24 kHz mono, 16 bit, in pieces of 40 ms.

pub const RATE: u32 = 24_000;
/// 40 ms.
pub const CHUNK: usize = 960;

/// Turns what a microphone gives into chunks.
pub struct Feed {
    channels: usize,
    step: f64,
    /// Where the next sample falls between the last two, 0 to 1 (or more).
    at: f64,
    last: f32,
    /// A one-pole low pass against aliasing, when the rate goes down.
    smooth: f32,
    low: [f32; 2],
    out: Vec<i16>,
}

impl Feed {
    pub fn new(rate: u32, channels: u16) -> Feed {
        let step = f64::from(rate) / f64::from(RATE);
        let cut = 10_000.0_f32;
        let smooth = if rate > RATE {
            1.0 - (-2.0 * std::f32::consts::PI * cut / rate as f32).exp()
        } else {
            1.0
        };
        Feed {
            channels: usize::from(channels).max(1),
            step,
            at: 0.0,
            last: 0.0,
            smooth,
            low: [0.0; 2],
            out: vec![],
        }
    }

    /// Interleaved samples in, whole chunks out with their loudness (0 to 1).
    pub fn push(&mut self, samples: &[f32]) -> Vec<(Vec<u8>, f32)> {
        for frame in samples.chunks_exact(self.channels) {
            let mut s = frame.iter().sum::<f32>() / self.channels as f32;
            for l in &mut self.low {
                *l += self.smooth * (s - *l);
                s = *l;
            }
            while self.at < 1.0 {
                let v = self.last + (s - self.last) * self.at as f32;
                self.out.push((v.clamp(-1.0, 1.0) * 32767.0) as i16);
                self.at += self.step;
            }
            self.at -= 1.0;
            self.last = s;
        }
        let mut chunks = vec![];
        while self.out.len() >= CHUNK {
            let c: Vec<i16> = self.out.drain(..CHUNK).collect();
            chunks.push((c.iter().flat_map(|s| s.to_le_bytes()).collect(), level(&c)));
        }
        chunks
    }
}

/// How loud it looks on the companion: 0 for a quiet room, 1 for a loud voice.
fn level(c: &[i16]) -> f32 {
    let mean = c.iter().map(|s| (f32::from(*s) / 32768.0).powi(2)).sum::<f32>() / c.len() as f32;
    let db = 10.0 * mean.max(1e-9).log10();
    ((db + 50.0) / 35.0).clamp(0.0, 1.0)
}

/// The agent's voice (24 kHz mono) at the rate the speakers run at.
pub fn for_speakers(pcm: &[u8], rate: u32) -> Vec<f32> {
    let s: Vec<f32> = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
        .collect();
    if s.is_empty() {
        return vec![];
    }
    let step = f64::from(RATE) / f64::from(rate);
    let n = (s.len() as f64 / step) as usize;
    (0..n)
        .map(|i| {
            let at = i as f64 * step;
            let k = at as usize;
            let (a, b) = (s[k.min(s.len() - 1)], s[(k + 1).min(s.len() - 1)]);
            a + (b - a) * at.fract() as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, rate: u32, channels: usize, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .flat_map(|i| {
                let v = (i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.5;
                std::iter::repeat_n(v, channels)
            })
            .collect()
    }

    #[test]
    fn keeps_time_and_pitch_from_any_microphone() {
        for (rate, ch) in [(48_000, 2), (44_100, 1), (16_000, 1), (24_000, 1)] {
            let mut f = Feed::new(rate, ch);
            let mut pcm = vec![];
            for part in tone(440.0, rate, ch.into(), 1.0).chunks(1024 * usize::from(ch)) {
                for (c, l) in f.push(part) {
                    assert_eq!(c.len(), CHUNK * 2);
                    assert!((0.0..=1.0).contains(&l));
                    pcm.extend(c);
                }
            }
            let s: Vec<i16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
            assert!((s.len() as i64 - 24_000).abs() <= CHUNK as i64, "{rate}: {}", s.len());
            let ups = s.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count() as f64 / (s.len() as f64 / 24_000.0);
            assert!((ups - 440.0).abs() < 4.0, "{rate}: {ups} Hz");
        }
    }

    #[test]
    fn a_quiet_room_is_quiet() {
        let mut f = Feed::new(24_000, 1);
        assert_eq!(f.push(&vec![0.0; 960])[0].1, 0.0);
        assert!(f.push(&tone(300.0, 24_000, 1, 0.04))[0].1 > 0.7);
    }

    #[test]
    fn the_voice_fits_the_speakers() {
        let pcm: Vec<u8> = (0..2400i16).flat_map(|i| i.to_le_bytes()).collect();
        assert_eq!(for_speakers(&pcm, 48_000).len(), 4800);
        assert!(for_speakers(&[], 48_000).is_empty());
    }
}
