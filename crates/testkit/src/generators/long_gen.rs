//! Long-duration and huge-file synthetic audio generators for the test kit.

use std::f64::consts::TAU;
use std::io;
use std::path::{Path, PathBuf};

use super::tone_gen::TONE_LIST;
use crate::kit::{HUGE, HUGE_FRAMES, LONG, TONES, TONES_TXT};
use crate::rng::Rng;
use crate::wav::{Encoding, sine, write_wav};

/// 10 minutes of quiet hiss (about -65 dBFS RMS) holding four tones of 50 ms to 20 s at -6 dBFS
/// peak, each with 1 ms fades, 48 kHz mono 16-bit, and a sidecar listing them. The spectrogram's
/// "nothing lost when zoomed out" check, by eye.
pub(crate) fn tones(dir: &Path, seed: u64) -> io::Result<Vec<PathBuf>> {
    let rate = 48_000u32;
    let mut rng = Rng::new(seed, TONES);
    let spans: Vec<(u64, u64, u32)> =
        TONE_LIST.iter().map(|(start, len, hz)| ((start * f64::from(rate)) as u64, (len * f64::from(rate)) as u64, *hz)).collect();
    let fade = u64::from(rate) / 1_000;
    let wav = write_wav(&dir.join(TONES), 1, rate, Encoding::Int16, 600 * u64::from(rate), |n, out| {
        let mut v = rng.signed() * 0.001;
        for (start, len, hz) in &spans {
            if n >= *start && n < start + len {
                let k = (n - start).min(start + len - 1 - n);
                let ramp = if k < fade { 0.5 - 0.5 * (std::f64::consts::PI * k as f64 / fade as f64).cos() } else { 1.0 };
                v += 0.5 * ramp * sine(*hz, n - start, rate);
            }
        }
        out.push(v);
    })?;
    let mut text = format!("# {TONES}: tones in -65 dBFS hiss, 48000 Hz mono 16-bit\n# start_s length_s hz\n");
    for (start, len, hz) in TONE_LIST {
        text.push_str(&format!("{start} {len} {hz}\n"));
    }
    let txt = dir.join(TONES_TXT);
    std::fs::write(&txt, text)?;
    Ok(vec![wav, txt])
}

/// One-pole low-pass state.
#[derive(Debug, Clone, Copy, Default)]
struct OnePole {
    y: f64,
}

impl OnePole {
    /// Advance the one-pole low-pass filter by one sample `x` with coefficient `a`.
    fn run(&mut self, x: f64, a: f64) -> f64 {
        self.y += a * (x - self.y);
        self.y
    }
}

/// The coefficient of a one-pole low-pass at `hz` for `rate`.
fn pole(hz: f64, rate: f64) -> f64 {
    1.0 - (-TAU * hz / rate).exp()
}

/// 3 hours, 48 kHz stereo 16-bit (about 2 GB): two "speakers" taking turns. Each turn is band-
/// limited noise (about 150 Hz to 3 kHz) shaped into syllables at 3 to 6 per second, at about
/// -20 dBFS RMS while talking, 0.4 to 4 s long, with 0.15 to 1.5 s gaps. The other channel hears
/// the talker at -20 dB, and both always carry room noise at about -65 dBFS RMS. Not speech: a
/// load with the shape of a two-person podcast, for speed and memory.
pub(crate) fn long(dir: &Path, seed: u64) -> io::Result<PathBuf> {
    let rate = 48_000.0;
    let frames = 3 * 3600 * 48_000u64;
    let mut turns = Rng::new(seed, "long-turns");
    let mut noise = [Rng::new(seed, "long-noise-l"), Rng::new(seed, "long-noise-r")];
    let mut voice = Rng::new(seed, "long-voice");
    let (low, high) = (pole(3_000.0, rate), pole(150.0, rate));
    let (mut lp, mut hp) = (OnePole::default(), OnePole::default());
    // The current turn: who talks (0, 1, or 2 for a gap), until which frame, at what syllable rate.
    let (mut talker, mut until, mut syllables) = (2usize, 0u64, 4.0f64);
    let mut phase = 0.0f64;
    write_wav(&dir.join(LONG), 2, 48_000, Encoding::Int16, frames, |n, out| {
        if n >= until {
            if talker == 2 {
                talker = turns.below(2) as usize;
                until = n + (turns.range(0.4, 4.0) * rate) as u64;
                syllables = turns.range(3.0, 6.0);
            } else {
                talker = 2;
                until = n + (turns.range(0.15, 1.5) * rate) as u64;
            }
        }
        let band = {
            let x = voice.signed();
            let l = lp.run(x, low);
            l - hp.run(l, high)
        };
        let speech = if talker < 2 {
            phase = (phase + syllables / rate).fract();
            // Syllables: a rectified sine envelope, so each one rises and falls.
            band * 0.6 * (std::f64::consts::PI * phase).sin()
        } else {
            0.0
        };
        let [nl, nr] = &mut noise;
        let (l, r) = (nl.signed() * 0.001, nr.signed() * 0.001);
        let (gl, gr) = match talker {
            0 => (1.0, 0.1),
            1 => (0.1, 1.0),
            _ => (0.0, 0.0),
        };
        out.extend([l + speech * gl, r + speech * gr]);
    })
}

/// The value the huge file's right channel holds at frame `n`, as a 24-bit integer: a counter
/// that wraps every 2^24 frames (5.8 minutes), so any frame's position can be checked.
pub fn huge_counter(n: u64) -> i32 {
    (n % (1 << 24)) as i32 - (1 << 23)
}

/// 4 h 10 min, 48 kHz stereo 24-bit, as RF64: a 440 Hz sine at -12 dBFS on the left, and the
/// frame counter [`huge_counter`] on the right. Proves files over 4 GiB (and past the old 2^30
/// sample decode limit) open.
pub(crate) fn huge(dir: &Path) -> io::Result<PathBuf> {
    let table: Vec<f64> = (0..48_000u64).map(|n| 0.25 * sine(440, n, 48_000)).collect();
    write_wav(&dir.join(HUGE), 2, 48_000, Encoding::Int24, HUGE_FRAMES, |n, out| {
        out.extend([table.get((n % 48_000) as usize).copied().unwrap_or(0.0), f64::from(huge_counter(n)) / f64::from(1u32 << 23)]);
    })
}
