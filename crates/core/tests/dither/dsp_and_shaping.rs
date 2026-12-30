//! Spectral, correlation, noise-shaping, clipping, and determinism tests for [`Ditherer`].

use super::*;

#[test]
fn with_dither_off_conversion_is_exact_rounding() {
    let x: Vec<f32> =
        (0..70_000).map(|i| ((i as f32 * 0.37).sin() * 1.2) + (i % 7) as f32 * 1e-5).chain([f32::NAN, f32::INFINITY, f32::NEG_INFINITY]).collect();
    for bits in [16, 24] {
        let got = run(&DitherSettings::default(), &x, bits);
        let want: Vec<i32> = x.iter().map(|&v| quantize(v, bits)).collect();
        assert_eq!(got, want, "{bits}-bit");
    }
}

#[test]
fn triangular_dither_keeps_a_100_db_tone_that_plain_rounding_loses() {
    let n = 1 << 16;
    let (x, bin) = tone(n, 1e-5); // -100 dBFS: 0.33 LSB at 16 bits, below the rounding threshold
    let plain = run(&DitherSettings::default(), &x, 16);
    assert!(plain.iter().all(|&q| q == 0), "plain rounding makes silence of it");

    let q = run(&settings(DitherType::Triangular, Shaping::None), &x, 16);
    let y: Vec<f64> = q.iter().map(|&v| f64::from(v) / 32768.0).collect();
    let spec = power(&y);
    let tone_power: f64 = spec[bin - 1..=bin + 1].iter().sum();
    // Noise floor: the mean power per bin well away from the tone, scaled to the tone's 3 bins.
    let floor = spec[3000..20000].iter().sum::<f64>() / 17_000.0 * 3.0;
    let margin = db(tone_power / floor);
    assert!(margin > 25.0, "the tone stands {margin:.1} dB above the noise");

    // The error is uncorrelated with the input; without dither it is the input, negated.
    let corr = correlation(&error_lsb(&x, &q, 16), &as_f64(&x));
    assert!(corr.abs() < 0.03, "TPDF error/input correlation {corr:.4}");
    let plain_corr = correlation(&error_lsb(&x, &plain, 16), &as_f64(&x));
    assert!(plain_corr < -0.99, "plain rounding error is the signal: {plain_corr:.4}");
}

#[test]
fn rectangular_dither_also_decorrelates_and_is_quieter_than_triangular() {
    let (x, _) = tone(1 << 16, 1e-5);
    let rect = error_lsb(&x, &run(&settings(DitherType::Rectangular, Shaping::None), &x, 16), 16);
    let tri = error_lsb(&x, &run(&settings(DitherType::Triangular, Shaping::None), &x, 16), 16);
    assert!(correlation(&rect, &as_f64(&x)).abs() < 0.03);
    let ms = |e: &[f64]| e.iter().map(|v| v * v).sum::<f64>() / e.len() as f64;
    // Theory: triangular 1/4 LSB^2 whatever the signal; rectangular at most 1/6, and it varies with
    // the signal (noise modulation: a quiet input gets less), which is why triangular is the default.
    assert!(ms(&rect) < 1.0 / 6.0 + 0.01 && ms(&rect) < ms(&tri) - 0.05, "rectangular error power {}", ms(&rect));
    assert!((ms(&tri) - 0.25).abs() < 0.01, "triangular error power {}", ms(&tri));
}

#[test]
fn noise_shaping_moves_noise_energy_up_in_frequency() {
    let n = 1 << 18;
    let x: Vec<f32> = (0..n).map(|i| (0.1 * (2.0 * PI * 1000.0 * i as f64 / RATE).sin()) as f32).collect();
    let spectrum = |sh| {
        let e = error_lsb(&x, &run(&settings(DitherType::Triangular, sh), &x, 16), 16);
        let w = welch(&e);
        (band(&w, 20.0, 6000.0), band(&w, 18_000.0, 24_000.0))
    };
    let (flat_lo, flat_hi) = spectrum(Shaping::None);
    let (light_lo, light_hi) = spectrum(Shaping::Light);
    let (strong_lo, strong_hi) = spectrum(Shaping::Strong);
    let light_cut = db(flat_lo / light_lo);
    let strong_cut = db(flat_lo / strong_lo);
    assert!(light_cut > 4.0, "light shaping cuts 20 Hz-6 kHz by {light_cut:.1} dB");
    assert!(strong_cut > light_cut + 3.0 && strong_cut > 9.0, "strong shaping cuts it by {strong_cut:.1} dB");
    let (light_up, strong_up) = (db(light_hi / flat_hi), db(strong_hi / flat_hi));
    assert!(light_up > 3.0, "light shaping raises 18-24 kHz by {light_up:.1} dB");
    assert!(strong_up > light_up + 2.0, "strong shaping raises it by {strong_up:.1} dB");
}

#[test]
fn shaped_output_does_not_wind_up_when_it_clips() {
    let x: Vec<f32> = (0..100_000).map(|i| if (i / 50) % 2 == 0 { 3.0 } else { -3.0 }).collect();
    for sh in [Shaping::Light, Shaping::Strong] {
        let mut d = Ditherer::new(&settings(DitherType::Triangular, sh), 0);
        let mut sink = vec![0; x.len()];
        d.process(&x, 16, &mut sink);
        assert!(sink.iter().all(|&v| (-32768..=32767).contains(&v)));
        // Right after the overload ends the output is silence again, give or take a few LSB.
        let mut out = vec![0; 1000];
        d.process(&vec![0.0; 1000], 16, &mut out);
        assert!(out.iter().all(|v| v.abs() <= 8), "{sh:?}: the error feedback stayed bounded");
    }
}

#[test]
fn output_is_deterministic_per_seed_and_the_same_in_chunks() {
    let (x, _) = tone(1 << 14, 0.25);
    let s = settings(DitherType::Triangular, Shaping::Strong);
    let whole = run(&s, &x, 16);
    assert_eq!(whole, run(&s, &x, 16), "same seed, same output");
    let other = run(&DitherSettings { seed: 7, ..s }, &x, 16);
    assert_ne!(whole, other, "another seed, another noise");
    let mut d = Ditherer::new(&s, 0);
    let mut chunked = vec![0; x.len()];
    let mut at = 0usize;
    for len in [1, 100, 4096, 333, 5000, usize::MAX] {
        let end = at.saturating_add(len).min(x.len());
        d.process(&x[at..end], 16, &mut chunked[at..end]);
        at = end;
    }
    assert_eq!(whole, chunked, "filter and noise state carry across chunks");
    let mut ch1 = vec![0; x.len()];
    Ditherer::new(&s, 1).process(&x, 16, &mut ch1);
    assert_ne!(whole, ch1, "channels have their own noise");
}
