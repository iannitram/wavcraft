//! Tone, pink-noise, click, stereo L/R, and ramp audio generators.

use std::io;
use std::path::{Path, PathBuf};

use soundcraft_audio_io::{BitDepth, EncodeOptions, FileFormat};

use crate::kit::{CLICKS, CLICKS_TXT, LR, PINK, RAMP, TONE, TONE_AIFF, TONE_FLAC};
use crate::rng::Rng;
use crate::wav::{Encoding, invalid, sine, write_wav};

/// The tones in the 10-minute file: (start in seconds, length in seconds, Hz).
pub const TONE_LIST: [(f64, f64, u32); 4] = [(60.0, 0.05, 3_000), (180.0, 1.0, 1_000), (300.0, 5.0, 500), (420.0, 20.0, 6_000)];

/// 10 s of 1 kHz at -20 dBFS peak (amplitude 0.1), 48 kHz stereo 16-bit, plus AIFF and FLAC copies.
pub(crate) fn tone(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let wav = write_wav(&dir.join(TONE), 2, 48_000, Encoding::Int16, 10 * 48_000, |n, out| {
        let v = 0.1 * sine(1_000, n, 48_000);
        out.extend([v, v]);
    })?;
    // The copies hold the WAV's own samples, read back through the decoder WavCraft uses.
    let bytes = std::fs::read(&wav)?;
    let (_, audio) = soundcraft_audio_io::decode(&bytes, Some("wav")).map_err(|e| invalid(&e.to_string()))?;
    let mut paths = vec![wav];
    for (name, format) in [(TONE_AIFF, FileFormat::Aiff), (TONE_FLAC, FileFormat::Flac)] {
        let opts = EncodeOptions { format, bit_depth: BitDepth::Int16, dither: false, bwf: None };
        let encoded = soundcraft_audio_io::encode(&audio, &opts).map_err(|e| invalid(&e.to_string()))?;
        let path = dir.join(name);
        std::fs::write(&path, encoded)?;
        paths.push(path);
    }
    Ok(paths)
}

/// The level of `x` as RMS in dBFS (a full-scale square wave reads 0).
pub fn rms_dbfs(x: &[f64]) -> f64 {
    let power = x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64;
    10.0 * power.max(1e-30).log10()
}

/// 60 s of pink noise at -30 dBFS RMS, 48 kHz mono 24-bit. Voss-McCartney: 16 rows of white
/// noise, row `k` redrawn every `2^k` samples, summed with one fresh white value per sample.
pub(crate) fn pink(dir: &Path, seed: u64) -> io::Result<PathBuf> {
    let frames = 60 * 48_000usize;
    let mut rng = Rng::new(seed, PINK);
    let mut rows = [0.0f64; 16];
    for r in rows.iter_mut() {
        *r = rng.signed();
    }
    let mut x: Vec<f64> = (0..frames)
        .map(|n| {
            if n > 0 {
                let k = (n.trailing_zeros() as usize).min(rows.len() - 1);
                if let Some(r) = rows.get_mut(k) {
                    *r = rng.signed();
                }
            }
            rows.iter().sum::<f64>() + rng.signed()
        })
        .collect();
    let mean = x.iter().sum::<f64>() / frames as f64;
    x.iter_mut().for_each(|v| *v -= mean);
    let gain = 10f64.powf((-30.0 - rms_dbfs(&x)) / 20.0);
    write_wav(&dir.join(PINK), 1, 48_000, Encoding::Int24, frames as u64, |n, out| out.push(x.get(n as usize).copied().unwrap_or(0.0) * gain))
}

/// 30 s, 440 Hz on the left and 660 Hz on the right, each at -6 dBFS peak, 48 kHz 32-bit float.
pub(crate) fn left_right(dir: &Path) -> io::Result<PathBuf> {
    write_wav(&dir.join(LR), 2, 48_000, Encoding::Float32, 30 * 48_000, |n, out| {
        out.extend([0.5 * sine(440, n, 48_000), 0.5 * sine(660, n, 48_000)]);
    })
}

/// Where the clicks go in a file of `frames` frames: the edges, both sides of the waveform
/// peaks' block and level boundaries and of a second, then 40 places chosen by the seed.
/// Sorted, no repeats. The values alternate +0.5 and -0.5 of full scale (16384 and -16384).
pub fn click_positions(seed: u64, frames: u64) -> Vec<(u64, i32)> {
    let mut rng = Rng::new(seed, CLICKS);
    let mut at: Vec<u64> =
        vec![0, 1, 31, 32, 33, 127, 128, 1_023, 1_024, 44_099, 44_100, 44_101, frames / 2, frames.saturating_sub(2), frames.saturating_sub(1)];
    at.extend((0..40).map(|_| rng.below(frames)));
    at.retain(|f| *f < frames);
    at.sort_unstable();
    at.dedup();
    at.iter().enumerate().map(|(i, &f)| (f, if i % 2 == 0 { 16_384 } else { -16_384 })).collect()
}

/// 60 s of digital silence with one-sample clicks, 44.1 kHz mono 16-bit, and a sidecar listing them.
pub(crate) fn clicks(dir: &Path, seed: u64) -> io::Result<Vec<PathBuf>> {
    let frames = 60 * 44_100u64;
    let positions = click_positions(seed, frames);
    let mut next = positions.iter().peekable();
    let wav = write_wav(&dir.join(CLICKS), 1, 44_100, Encoding::Int16, frames, |n, out| {
        let value = match next.peek() {
            Some((at, value)) if *at == n => {
                next.next();
                f64::from(*value) / 32_768.0
            }
            _ => 0.0,
        };
        out.push(value);
    })?;
    let mut text = format!("# {CLICKS}: one-sample clicks in silence, 44100 Hz mono 16-bit, {frames} frames\n# frame value\n");
    for (at, value) in &positions {
        text.push_str(&format!("{at} {value}\n"));
    }
    let txt = dir.join(CLICKS_TXT);
    std::fs::write(&txt, text)?;
    Ok(vec![wav, txt])
}

/// The value sample `n` of the ramp file holds: `(n mod 65536) - 32768`.
pub fn ramp_value(n: u64) -> i32 {
    (n % 65_536) as i32 - 32_768
}

/// 10 s where sample `n` holds the 16-bit value `(n mod 65536) - 32768`, 48 kHz mono.
pub(crate) fn ramp(dir: &Path) -> io::Result<PathBuf> {
    write_wav(&dir.join(RAMP), 1, 48_000, Encoding::Int16, 10 * 48_000, |n, out| out.push(f64::from(ramp_value(n)) / 32_768.0))
}
