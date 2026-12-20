//! Test kit file manifest, options, and top-level [`write_kit`] entry point.

use std::io;
use std::path::{Path, PathBuf};

use crate::generators::{clicks, huge, left_right, long, pink, ramp, speech_plus_noise, tone, tones};
use crate::rng::DEFAULT_SEED;

pub const TONE: &str = "tone-1k-m20-48k-stereo-16.wav";
pub const TONE_AIFF: &str = "tone-1k-m20-48k-stereo-16.aiff";
pub const TONE_FLAC: &str = "tone-1k-m20-48k-stereo-16.flac";
pub const PINK: &str = "pink-48k-mono-24.wav";
pub const LR: &str = "lr-different-48k-stereo-float.wav";
pub const CLICKS: &str = "clicks-44k1-mono-16.wav";
pub const CLICKS_TXT: &str = "clicks-44k1-mono-16.txt";
pub const RAMP: &str = "ramp-48k-mono-16.wav";
pub const TONES: &str = "tones-10min-48k-mono-16.wav";
pub const TONES_TXT: &str = "tones-10min-48k-mono-16.txt";
pub const LONG: &str = "long-3h-48k-stereo-16.wav";
/// Over 4 GiB, so written as RF64: 4 h 10 min of 48 kHz stereo 24-bit (4.32 GB).
pub const HUGE: &str = "huge-4h10m-48k-stereo-24-rf64.wav";
/// The huge file's length in frames.
pub const HUGE_FRAMES: u64 = (4 * 3600 + 10 * 60) * 48_000;
pub const SPEECH_CLEAN: &str = "speech-clean.wav";
pub const SPEECH_SNR10: &str = "speech-plus-noise-snr10.wav";
pub const SPEECH_SNR20: &str = "speech-plus-noise-snr20.wav";
pub const SPEECH_TXT: &str = "speech-plus-noise.txt";

/// What a kit audio file should open as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expect {
    pub name: &'static str,
    pub channels: usize,
    pub sample_rate: u32,
    pub frames: usize,
}

/// The audio files [`write_kit`] writes without speech input, with what each should open as.
pub fn expected(long: bool) -> Vec<Expect> {
    let e = |name, channels, sample_rate, frames| Expect { name, channels, sample_rate, frames };
    let mut files = vec![
        e(TONE, 2, 48_000, 10 * 48_000),
        e(TONE_AIFF, 2, 48_000, 10 * 48_000),
        e(TONE_FLAC, 2, 48_000, 10 * 48_000),
        e(PINK, 1, 48_000, 60 * 48_000),
        e(LR, 2, 48_000, 30 * 48_000),
        e(CLICKS, 1, 44_100, 60 * 44_100),
        e(RAMP, 1, 48_000, 10 * 48_000),
        e(TONES, 1, 48_000, 600 * 48_000),
    ];
    if long {
        files.push(e(LONG, 2, 48_000, 3 * 3600 * 48_000));
    }
    files
}

/// What to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitOptions {
    /// Same seed, same bytes.
    pub seed: u64,
    /// Also write the 3-hour file (about 2 GB).
    pub long: bool,
    /// Also write the 4 h 10 min RF64 file (about 4.3 GB).
    pub huge: bool,
    /// A clean speech WAV and a noise WAV to mix at 10 and 20 dB SNR.
    pub speech: Option<(PathBuf, PathBuf)>,
}

impl Default for KitOptions {
    fn default() -> Self {
        KitOptions { seed: DEFAULT_SEED, long: false, huge: false, speech: None }
    }
}

/// Write the kit into `dir` (made if missing). Returns the paths written, in order.
pub fn write_kit(dir: &Path, opts: &KitOptions) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    let seed = opts.seed;
    written.extend(tone(dir)?);
    written.push(pink(dir, seed)?);
    written.push(left_right(dir)?);
    written.extend(clicks(dir, seed)?);
    written.push(ramp(dir)?);
    written.extend(tones(dir, seed)?);
    if opts.long {
        written.push(long(dir, seed)?);
    }
    if opts.huge {
        written.push(huge(dir)?);
    }
    if let Some((speech, noise)) = &opts.speech {
        written.extend(speech_plus_noise(dir, speech, noise)?);
    }
    Ok(written)
}
