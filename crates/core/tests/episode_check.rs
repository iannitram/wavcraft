//! K2: Episode Check detectors (clipping, true peak, DC offset, dead air, loudness drift, mains
//! hum, plosives), on synthetic audio. The speech-like signal is generated here (it is not a recording). A copy with four
//! planted faults must report each one within 50 ms of where it was planted, and the clean copy
//! must report nothing. Runs that cross the 64 K-frame chunk joins must come out whole.
//!
//! K1: `scan_with` stops when cancelled and reports progress from 0 to 1.

use wavcraft_core::check::{self, Config, Finding, Kind, Report};
use wavcraft_core::spectrogram::Samples;

#[path = "episode_check/drift_hum_plosive.rs"]
mod drift_hum_plosive;
#[path = "episode_check/every_fault.rs"]
mod every_fault;
#[path = "episode_check/planted_faults.rs"]
mod planted_faults;
#[path = "episode_check/progress_and_cancel.rs"]
mod progress_and_cancel;

pub(crate) const RATE: u32 = 48_000;
pub(crate) const SECONDS: f64 = 20.0;
pub(crate) const TOLERANCE: u64 = 2_400; // 50 ms
pub(crate) const PI_F: f64 = std::f64::consts::PI;
const LONG: f64 = 240.0;

/// Convert `seconds` to the nearest frame index at [`RATE`].
pub(crate) fn frame(seconds: f64) -> u64 {
    (seconds * f64::from(RATE)).round() as u64
}

/// A speech-like channel: a harmonic voice in 1.5 s phrases with 0.5 s gaps. The gaps hold a
/// noise floor of about -50 dBFS (peaks at 0.003), so no stretch of the clean signal is quiet
/// enough, for long enough, to be dead air. Voice peaks stay near 0.35.
pub(crate) fn speechlike(seed: u32, f0: f64) -> Vec<f32> {
    speechlike_for(seed, f0, SECONDS, 0.5)
}

/// [`speechlike`] for `seconds` seconds, with `gap` seconds of each 2 s period left to the noise
/// floor, and the envelope swings 20 % instead of 50 %. Gaps and deep dips pull the gated integrated
/// loudness above the short-term level of the voice, so the loudness drift tests use none.
pub(crate) fn speechlike_for(seed: u32, f0: f64, seconds: f64, gap: f64) -> Vec<f32> {
    let mut lcg = seed;
    let total = frame(seconds) as usize;
    (0..total)
        .map(|n| {
            lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.003;
            let t = n as f64 / f64::from(RATE);
            let phrase = t % 2.0;
            if phrase >= 2.0 - gap {
                return noise as f32;
            }
            let swing = if gap == 0.0 { 0.2 } else { 0.5 };
            let envelope = (1.0 - swing) - swing * (2.0 * PI_F * phrase / (2.0 - gap)).cos();
            // The pitch swings 15 Hz around f0 at 0.7 Hz; this is the phase that gives that pitch.
            let phase = 2.0 * PI_F * f0 * t - 15.0 / 0.7 * (2.0 * PI_F * 0.7 * t).cos();
            let voice: f64 = (1..=8).map(|k| (f64::from(k) * phase).sin() / f64::from(k)).sum();
            (envelope * 0.12 * voice + noise) as f32
        })
        .collect()
}

/// The clean two-channel 20 s test signal.
pub(crate) fn clean() -> (Vec<f32>, Vec<f32>) {
    (speechlike(1, 120.0), speechlike(2, 150.0))
}

/// The clean two-channel 240 s continuous test signal without phrase gaps.
pub(crate) fn long_clean() -> (Vec<f32>, Vec<f32>) {
    (speechlike_for(1, 120.0, LONG, 0.0), speechlike_for(2, 150.0, LONG, 0.0))
}

/// Run Episode Check with default settings at [`RATE`] over two sample slices.
pub(crate) fn scan(ch0: &[f32], ch1: &[f32]) -> Report {
    let cfg = Config::new(RATE);
    let (a, b): (&[f32], &[f32]) = (ch0, ch1);
    let sources: [&dyn Samples; 2] = [&a, &b];
    check::scan(&sources, &cfg)
}

/// Assert that `got` is within [`TOLERANCE`] frames (50 ms) of `want`.
pub(crate) fn assert_near(what: &str, got: u64, want: u64) {
    let diff = got.abs_diff(want);
    assert!(diff <= TOLERANCE, "{what}: reported {got}, planted {want} (off by {diff} frames, limit {TOLERANCE})");
}

/// Filter `report` findings down to those matching `kind`.
pub(crate) fn of_kind(report: &Report, kind: Kind) -> Vec<Finding> {
    report.findings.iter().filter(|f| f.kind == kind).copied().collect()
}

/// Add mains hum (the fundamental and harmonics 2x to 5x) to `ch` from `from` to `to` seconds.
pub(crate) fn add_hum(ch: &mut [f32], hz: f64, from: f64, to: f64) {
    let first = frame(from) as usize;
    for (i, x) in ch[first..frame(to) as usize].iter_mut().enumerate() {
        let t = (first + i) as f64 / f64::from(RATE);
        let hum: f64 = (1..=5).map(|k| (if k == 1 { 0.02 } else { 0.01 }) * (2.0 * PI_F * hz * f64::from(k) * t).sin()).sum();
        *x += hum as f32;
    }
}

/// Overwrite `ch` from `from` to `to` seconds with the noise floor of [`speechlike_for`]: uniform
/// noise at 0.003, from `seed`.
pub(crate) fn set_noise_floor(ch: &mut [f32], seed: u32, from: f64, to: f64) {
    let mut lcg = seed;
    for x in &mut ch[frame(from) as usize..frame(to) as usize] {
        lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x = ((f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.003) as f32;
    }
}
