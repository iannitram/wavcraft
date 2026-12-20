use super::registry::db_to_gain;
use super::*;

fn tone(params: &[f64], rate: u32, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    Tones.source(params, rate, 0, 1).fill(&mut out);
    out
}

fn peak(x: &[f32]) -> f64 {
    x.iter().fold(0.0f64, |m, v| m.max(f64::from(v.abs())))
}
fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}
fn noise(color: f64, amp: f64, seed: u64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    Noise.source(&[color, amp, 1.0], 48000, 0, seed).fill(&mut out);
    out
}

#[test]
fn defaults_validate_and_parse() {
    for g in all() {
        assert!(validate(*g, &defaults(*g)).is_ok(), "{}", g.id());
    }
    let p = parse_params(&Tones, "freq=1000 wave=square amp=-12 dur=2").unwrap();
    assert_eq!(&p[..4], &[1000.0, 2.0, -12.0, 2.0]);
    assert!(parse_params(&Tones, "freq=5").is_err());
    assert!(parse_params(&Noise, "color=blue").is_err());
}

#[test]
fn a_sine_has_the_asked_peak_and_period() {
    let x = tone(&[480.0, 0.0, -6.0, 1.0, 0.0, 0.0, 0.0, 0.0], 48000, 4800);
    let want = db_to_gain(-6.0);
    assert!((peak(&x) - want).abs() < 1e-3, "peak {}", peak(&x));
    // 480 Hz at 48 kHz: 100 samples a cycle, so the signal repeats exactly.
    for i in 0..4000 {
        assert!((x[i] - x[i + 100]).abs() < 1e-4);
    }
    assert!(x[0].abs() < 1e-6, "starts at zero");
    assert!((rms(&x) - want / 2f64.sqrt()).abs() < 1e-3);
}

#[test]
fn chunked_fill_equals_one_fill() {
    let p = [441.0, 1.0, -3.0, 1.0, 50.0, 0.0, 25.0, 0.0];
    let whole = tone(&p, 44100, 10_000);
    let mut s = Tones.source(&p, 44100, 0, 0);
    let mut parts = vec![0.0f32; 10_000];
    for c in parts.chunks_mut(777) {
        s.fill(c);
    }
    assert_eq!(whole, parts);
}

#[test]
fn harmonics_stay_under_the_ceiling_and_wave_shapes_differ() {
    for wave in 0..4 {
        let x = tone(&[200.0, f64::from(wave), -6.0, 1.0, 100.0, 100.0, 100.0, 100.0], 48000, 48000);
        assert!(peak(&x) <= db_to_gain(-6.0) + 1e-6, "wave {wave} peak {}", peak(&x));
    }
    let sq = tone(&[100.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], 48000, 480);
    assert!(sq.iter().all(|v| (v.abs() - 1.0).abs() < 1e-6));
    let saw = tone(&[100.0, 3.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], 48000, 960);
    assert!(saw[0] < -0.99 && saw[1] > saw[0] && saw[479] > 0.99 && saw[481] < -0.98, "a rising ramp, 480 samples a cycle");
    let tri = tone(&[100.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], 48000, 480);
    assert!((peak(&tri) - 1.0).abs() < 1e-3 && tri[0] < -0.99);
}

#[test]
fn a_harmonic_past_nyquist_is_left_out() {
    let a = tone(&[10_000.0, 0.0, 0.0, 1.0, 0.0, 100.0, 0.0, 0.0], 44100, 1000);
    let b = tone(&[10_000.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], 44100, 1000);
    assert_eq!(a, b, "the 3rd harmonic (30 kHz) would fold back");
}

#[test]
fn noise_is_repeatable_by_seed_and_differs_by_channel() {
    assert_eq!(noise(0.0, -6.0, 7, 1000), noise(0.0, -6.0, 7, 1000));
    assert_ne!(noise(0.0, -6.0, 7, 1000), noise(0.0, -6.0, 8, 1000));
    let mut a = vec![0.0; 100];
    let mut b = vec![0.0; 100];
    Noise.source(&[0.0, -6.0, 1.0], 48000, 0, 7).fill(&mut a);
    Noise.source(&[0.0, -6.0, 1.0], 48000, 1, 7).fill(&mut b);
    assert_ne!(a, b);
}

#[test]
fn noise_stays_under_its_ceiling_and_is_not_silent() {
    for color in 0..3 {
        let x = noise(f64::from(color), -12.0, 3, 480_000);
        let (p, r) = (peak(&x), rms(&x));
        eprintln!("color {color}: peak {p:.4} rms {r:.4} (ceiling {:.4})", db_to_gain(-12.0));
        assert!(p <= db_to_gain(-12.0) + 1e-6);
        assert!(r > db_to_gain(-12.0) * 0.1, "color {color} too quiet: {r}");
        let mean = x.iter().map(|v| f64::from(*v)).sum::<f64>() / x.len() as f64;
        assert!(mean.abs() < 0.02, "color {color} has a DC offset of {mean}");
    }
}

#[test]
fn colors_tilt_the_spectrum() {
    // The share of the energy in the sample-to-sample difference falls from white to brown.
    let ratio = |x: &[f32]| {
        let d: f64 = x.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum();
        d / x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()
    };
    let (w, p, b) = (ratio(&noise(0.0, 0.0, 5, 200_000)), ratio(&noise(1.0, 0.0, 5, 200_000)), ratio(&noise(2.0, 0.0, 5, 200_000)));
    eprintln!("difference ratios: white {w:.3} pink {p:.3} brown {b:.3}");
    assert!(w > 1.5 && p < w * 0.5 && b < p * 0.5, "{w} {p} {b}");
}
