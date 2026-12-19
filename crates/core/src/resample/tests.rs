use std::f64::consts::PI;

use super::*;

fn sine(freq: f64, rate: u32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() as f32).collect()
}

/// Frequency from the spacing of rising zero crossings (linear interpolation between samples).
fn measure_hz(x: &[f32], rate: u32) -> f64 {
    let mut crossings = Vec::new();
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            let frac = f64::from(-x[i - 1]) / f64::from(x[i] - x[i - 1]);
            crossings.push(i as f64 - 1.0 + frac);
        }
    }
    let n = crossings.len();
    assert!(n > 10, "too few crossings: {n}");
    (n - 1) as f64 * f64::from(rate) / (crossings[n - 1] - crossings[0])
}

#[test]
fn a_sine_keeps_its_frequency_and_level() {
    // Measured: 1 kHz and 10 kHz, 44.1 -> 48 kHz and 48 -> 44.1 kHz, both qualities.
    for (q, tol_hz, tol_amp) in [(Quality::High, 0.05, 1e-3), (Quality::Fast, 0.1, 2e-2)] {
        for (a, b) in [(44_100u32, 48_000u32), (48_000, 44_100), (22_050, 48_000)] {
            for f in [1_000.0, 10_000.0f64.min(0.3 * f64::from(a.min(b)))] {
                let input = sine(f, a, a as usize);
                let r = Resampler::new(a, b, q);
                let n = r.out_frames(0.0, input.len() as f64) as usize;
                let mut out = vec![0.0f32; n];
                r.render(&input, 0.0, 0, &mut out);
                let hz = measure_hz(&out[2_000..n - 2_000], b);
                assert!((hz - f).abs() < tol_hz, "{q:?} {a}->{b} {f} Hz measured {hz}");
                let worst = out[2_000..n - 2_000]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (f64::from(*v) - (2.0 * PI * f * (i + 2_000) as f64 / f64::from(b)).sin()).abs())
                    .fold(0.0, f64::max);
                assert!(worst < tol_amp, "{q:?} {a}->{b} {f} Hz worst error {worst}");
            }
        }
    }
}

#[test]
fn above_the_new_nyquist_is_removed_when_going_down() {
    let input = sine(20_000.0, 48_000, 48_000);
    let r = Resampler::new(48_000, 32_000, Quality::High);
    let n = r.out_frames(0.0, input.len() as f64) as usize;
    let mut out = vec![0.0f32; n];
    r.render(&input, 0.0, 0, &mut out);
    let peak = out[2_000..n - 2_000].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak < 0.01, "a 20 kHz tone must not alias into 32 kHz output: peak {peak}");
}

#[test]
fn dc_passes_at_unity_everywhere() {
    let input = vec![0.5f32; 4_000];
    for q in [Quality::Fast, Quality::High] {
        let r = Resampler::new(44_100, 48_000, q);
        let mut out = vec![0.0f32; 3_000];
        r.render(&input, 100.0, 0, &mut out);
        assert!(out[100..2_800].iter().all(|v| (v - 0.5).abs() < 1e-4), "{q:?}");
    }
}

#[test]
fn identical_rates_copy_exactly() {
    let input: Vec<f32> = (0..100).map(|i| i as f32 * 0.01).collect();
    let r = Resampler::new(48_000, 48_000, Quality::High);
    assert!(r.is_identity());
    let mut out = vec![9.0f32; 10];
    r.render(&input, 20.0, 0, &mut out);
    assert_eq!(out, input[20..30]);
    // Past the end is silence.
    let mut tail = vec![9.0f32; 4];
    r.render(&input, 98.0, 0, &mut tail);
    assert_eq!(tail, [input[98], input[99], 0.0, 0.0]);
}

#[test]
fn position_maps_between_rates_and_back() {
    let r = Resampler::new(44_100, 48_000, Quality::High);
    // One second of output is 44,100 input frames: exactly.
    assert_eq!(r.doc_position(0.0, 48_000), 44_100.0);
    assert_eq!(r.doc_position(1_000.0, 96_000), 1_000.0 + 88_200.0);
    // And the count of output frames covering a range.
    assert_eq!(r.out_frames(0.0, 44_100.0), 48_000);
    assert_eq!(r.out_frames(10.0, 10.0), 0);
    let down = Resampler::new(48_000, 44_100, Quality::Fast);
    assert_eq!(down.out_frames(0.0, 48_000.0), 44_100);
    assert!((down.doc_position(5.0, 44_100) - 48_005.0).abs() < 1e-6);
}

#[test]
fn no_drift_over_a_long_run() {
    // Position maths for ten hours of output: the mapped position equals the exact rational
    // value to far better than a thousandth of a frame (measured against integer arithmetic).
    let r = Resampler::new(44_100, 48_000, Quality::High);
    for hours in [1u64, 10] {
        let n = hours * 3_600 * 48_000;
        let exact = n as f64 * 44_100.0 / 48_000.0; // n * 441 / 480, n a multiple of 480
        assert_eq!(r.doc_position(0.0, n), exact);
        assert_eq!(r.doc_position(0.0, n), (n / 480 * 441) as f64);
    }
    // Rendered in 1,000-frame chunks for a minute, the last sample still sits on the sine's
    // phase and the chunks equal a single render, bit for bit.
    let input = sine(1_000.0, 44_100, 44_100 * 61);
    let total = 48_000 * 60;
    let mut whole = vec![0.0f32; total];
    r.render(&input, 0.0, 0, &mut whole);
    let mut chunked = vec![0.0f32; total];
    for (i, c) in chunked.chunks_mut(1_000).enumerate() {
        r.render(&input, 0.0, (i * 1_000) as u64, c);
    }
    assert_eq!(whole, chunked);
    let k = total - 1;
    let want = (2.0 * PI * 1_000.0 * k as f64 / 48_000.0).sin();
    assert!((f64::from(whole[k]) - want).abs() < 1e-3, "phase after a minute: {} vs {want}", whole[k]);
}

#[test]
fn quality_words_round_trip() {
    assert_eq!(Quality::parse(" HIGH "), Some(Quality::High));
    assert_eq!(Quality::parse("fast"), Some(Quality::Fast));
    assert_eq!(Quality::parse("best"), None);
    assert_eq!(Quality::parse(Quality::Fast.as_str()), Some(Quality::Fast));
}
