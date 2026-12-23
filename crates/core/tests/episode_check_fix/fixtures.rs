//! Synthetic speech-like signals and planted episode faults for K4.4 check-fix tests.

use super::{LONG, PI_F, RATE, frame};

/// A speech-like channel: a harmonic voice in 1.5 s phrases with 0.5 s gaps. The gaps hold a
/// noise floor of about -50 dBFS (peaks at 0.003), so no stretch of the clean signal is quiet
/// enough, for long enough, to be dead air. Voice peaks stay near 0.35.
fn speechlike_for(seed: u32, f0: f64, seconds: f64, gap: f64) -> Vec<f32> {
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

/// Synthesizes a clean 240-second two-channel speech-like signal.
fn long_clean() -> (Vec<f32>, Vec<f32>) {
    (speechlike_for(1, 120.0, LONG, 0.0), speechlike_for(2, 150.0, LONG, 0.0))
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
fn set_noise_floor(ch: &mut [f32], seed: u32, from: f64, to: f64) {
    let mut lcg = seed;
    for x in &mut ch[frame(from) as usize..frame(to) as usize] {
        lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x = ((f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.003) as f32;
    }
}

/// The 240 s two-channel signal with all seven faults at fixed times (K2.3). Returns their planted
/// ranges in frames, in this order: clipping, true peak, DC, dead air, hum, drift, plosive.
pub(crate) fn every_fault() -> (Vec<f32>, Vec<f32>, [(u64, u64); 7]) {
    let (mut ch0, mut ch1) = long_clean();

    // A realistic clip: one positive hump of a 50 Hz wave (480 frames) of amplitude 1.4, flattened
    // at full scale. The flat top is 237 frames (about 5 ms), within DeClipper's repair limit (256),
    // and the scan sees one Clipping finding (its minimum run is 2 frames). The planted range is
    // the top. DeClipper never writes below a clipped sample, so a flat top between quiet
    // neighbours would come back unchanged; a clipped peak has neighbours that rise towards it.
    let hump = frame(3.0) as usize;
    for (i, x) in ch0[hump..hump + 480].iter_mut().enumerate() {
        *x = ((1.4 * (PI_F * i as f64 / 480.0).sin()) as f32).min(1.0);
    }
    let mut top = ch0[hump..hump + 480].iter().enumerate().filter(|(_, x)| **x >= 1.0).map(|(i, _)| (hump + i) as u64);
    let clip = (top.clone().next().unwrap_or(0), top.next_back().map_or(0, |t| t + 1));

    let tp = (frame(7.0), frame(8.0));
    for n in tp.0..tp.1 {
        let phase = std::f64::consts::FRAC_PI_4 + (n as f64) * std::f64::consts::FRAC_PI_2;
        ch1[n as usize] = (0.95 * phase.sin()) as f32;
    }

    let dc = (frame(12.0), frame(14.0));
    for x in &mut ch0[dc.0 as usize..dc.1 as usize] {
        *x += 0.1;
    }

    let dead = (frame(16.0), frame(19.5));
    ch0[dead.0 as usize..dead.1 as usize].fill(0.0);
    ch1[dead.0 as usize..dead.1 as usize].fill(0.0);

    let hum = (frame(30.0), frame(40.0));
    add_hum(&mut ch0, 50.0, 30.0, 40.0);

    let drift = (frame(101.0), frame(113.0));
    for ch in [&mut ch0, &mut ch1] {
        for x in &mut ch[drift.0 as usize..drift.1 as usize] {
            *x *= 2.818_383;
        }
    }

    set_noise_floor(&mut ch0, 3, 65.5, 66.0);
    let plosive = (frame(65.55), frame(65.63));
    for n in 0..plosive.1 - plosive.0 {
        let t = n as f64 / f64::from(RATE);
        ch0[(plosive.0 + n) as usize] += (0.3 * (-t / 0.025).exp() * (2.0 * PI_F * 40.0 * t).sin()) as f32;
    }
    (ch0, ch1, [clip, tp, dc, dead, hum, drift, plosive])
}

/// A tone at fs/4: samples `amp * sin(phase + n pi/2)` over `from..to` of `ch`. At phase pi/4 the
/// samples are 0.707 of the peak and the true peak (between them) is `amp`; at pi/2 a sample is the peak.
pub(crate) fn quarter_tone(ch: &mut [f32], from: usize, to: usize, amp: f64, phase: f64) {
    for (n, x) in ch[from..to].iter_mut().enumerate() {
        *x = (amp * (phase + n as f64 * PI_F / 2.0).sin()) as f32;
    }
}
