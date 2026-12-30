//! Locked tests for `Ditherer` quantization (`a4a_`) and dithered WAV save (`a4b_`).

use super::*;

// ---- wav-c-12-a: the Ditherer quantises one channel ----

#[test]
fn a4a_a_third_of_an_lsb_comes_through_on_average() {
    // Plain rounding turns 0.3 LSB into 0 every time; with dither the average is 0.3.
    let x = 0.3f32 / 32_768.0;
    let mut d = Ditherer::new(&on(), 0);
    let q: Vec<i32> = (0..100_000).map(|_| d.quantize(x, 16)).collect();
    assert!(q.iter().all(|v| (-1..=1).contains(v)));
    let mean = q.iter().map(|v| f64::from(*v)).sum::<f64>() / q.len() as f64;
    assert!((mean - 0.3).abs() < 0.01, "mean {mean}");
}

#[test]
fn a4a_full_scale_clamps() {
    let mut d = Ditherer::new(&on(), 0);
    for _ in 0..1000 {
        assert_eq!(d.quantize(1.0, 16), 32_767);
    }
    for _ in 0..1000 {
        let v = d.quantize(-1.0, 16);
        assert!(v == -32_768 || v == -32_767, "got {v}");
    }
}

#[test]
fn a4a_twenty_four_bits_stay_within_one_step() {
    let (mut a, mut b) = (Ditherer::new(&on(), 0), Ditherer::new(&on(), 0));
    let qa: Vec<i32> = (0..1000).map(|_| a.quantize(0.25, 24)).collect();
    let qb: Vec<i32> = (0..1000).map(|_| b.quantize(0.25, 24)).collect();
    assert_eq!(qa, qb, "the same settings and channel give the same values");
    assert!(qa.iter().all(|v| (2_097_151..=2_097_153).contains(v)));
    assert!(qa.contains(&2_097_151) && qa.contains(&2_097_153), "dither moves some values");
}

#[test]
fn a4a_nan_is_zero() {
    assert_eq!(Ditherer::new(&on(), 0).quantize(f32::NAN, 16), 0);
    assert_eq!(Ditherer::new(&off(), 0).quantize(f32::NAN, 16), 0);
}

// ---- wav-c-12-b: the dithered WAV save ----

#[test]
fn a4b_dither_off_is_plain_rounding() {
    let dir = TempDir::new("b-off");
    let frames = 2 * BLOCK_FRAMES + 123;
    let first = off_grid(frames);
    let second: Vec<f32> = first.iter().map(|x| -x).collect();
    let data = vec![first.clone(), second.clone()];
    save_bytes(&dir.0, "off.wav", &data, SampleType::Int16, off());
    let got = reopen_ints(&dir.0, "off.wav", 16);
    for (ch, samples) in [first, second].iter().enumerate() {
        for (i, x) in samples.iter().enumerate() {
            let want = (f64::from(*x) * 32768.0).round().clamp(-32768.0, 32767.0) as i32;
            assert_eq!(got[ch][i], want, "channel {ch} frame {i}");
        }
    }
}

#[test]
fn a4b_minus_90_dbfs_sine_gives_noise_not_steps() {
    let dir = TempDir::new("b-sine");
    let data = vec![sine_minus_90()];
    save_bytes(&dir.0, "off.wav", &data, SampleType::Int16, off());
    save_bytes(&dir.0, "on.wav", &data, SampleType::Int16, on());
    let off = &reopen_ints(&dir.0, "off.wav", 16)[0];
    let on = &reopen_ints(&dir.0, "on.wav", 16)[0];
    // Off: plain rounding, a stepped wave of -1, 0, 1 with strong odd harmonics
    // (computed: 5th 0.1709 LSB, 7th 0.188 LSB).
    assert!(off.iter().all(|v| (-1..=1).contains(v)));
    assert!(harmonic(off, 5) > 0.15, "off 5th {}", harmonic(off, 5));
    assert!(harmonic(off, 7) > 0.15, "off 7th {}", harmonic(off, 7));
    // On: the 1.036 LSB fundamental survives and the harmonics sink into the noise.
    let fundamental = harmonic(on, 1);
    assert!((fundamental - 1.036).abs() < 0.05, "on fundamental {fundamental}");
    for n in [3, 5, 7] {
        assert!(harmonic(on, n) < 0.03, "on harmonic {n}: {}", harmonic(on, n));
    }
}

#[test]
fn a4b_channel_k_uses_its_own_ditherer_for_the_whole_save() {
    let dir = TempDir::new("b-chan");
    let frames = 2 * BLOCK_FRAMES + 123;
    let data = vec![off_grid(frames), off_grid(frames)];
    save_bytes(&dir.0, "on.wav", &data, SampleType::Int16, on());
    let got = reopen_ints(&dir.0, "on.wav", 16);
    for (ch, samples) in data.iter().enumerate() {
        let mut d = Ditherer::new(&on(), ch);
        let want: Vec<i32> = samples.iter().map(|x| d.quantize(*x, 16)).collect();
        assert!(got[ch] == want, "channel {ch}");
    }
    assert!(got[0] != got[1], "identical channels get independent noise");
}

#[test]
fn a4b_dither_on_is_repeatable_and_changes_reduced_samples() {
    let dir = TempDir::new("b-repeat");
    let data = vec![off_grid(2 * BLOCK_FRAMES + 123)];
    let first = save_bytes(&dir.0, "a.wav", &data, SampleType::Int24, on());
    let second = save_bytes(&dir.0, "b.wav", &data, SampleType::Int24, on());
    let off = save_bytes(&dir.0, "c.wav", &data, SampleType::Int24, off());
    assert!(first == second, "two dithered saves of the same audio are identical");
    assert!(first != off, "dither on changes some 24-bit samples");
    assert_eq!(first.len(), off.len());
}

#[test]
fn a4b_dither_never_touches_float() {
    let dir = TempDir::new("b-float");
    let data = vec![off_grid(2 * BLOCK_FRAMES + 123)];
    let on = save_bytes(&dir.0, "on-f.wav", &data, SampleType::Float32, on());
    let off = save_bytes(&dir.0, "off-f.wav", &data, SampleType::Float32, off());
    assert!(on == off, "no dither at float sample type");
}
