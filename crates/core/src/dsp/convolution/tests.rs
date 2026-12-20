use super::{convolution_reverb, convolve};

fn assert_close(actual: &[f32], expected: &[f32], tolerance: f32) {
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        assert!((actual - expected).abs() <= tolerance, "{actual} vs {expected}");
    }
}

fn lcg(seed: u64, count: usize) -> Vec<f32> {
    let modulus = 1u64 << 31;
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = (state * 1_103_515_245 + 12_345) % modulus;
            (state as f64 / modulus as f64 * 2.0 - 1.0) as f32
        })
        .collect()
}

fn direct(a: &[f32], b: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0f64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &h) in b.iter().enumerate() {
            out[i + j] += f64::from(x) * f64::from(h);
        }
    }
    out.iter().map(|&v| v as f32).collect()
}

const IR5: [f32; 5] = [0.5, -0.25, 0.125, 0.0625, -0.03125];

#[test]
fn convolve_delta_ir_returns_input() {
    assert_close(&convolve(&[1.0, 2.0, 3.0], &[1.0]), &[1.0, 2.0, 3.0], 1e-6);
}

#[test]
fn convolve_delay_ir_shifts_by_two() {
    assert_close(&convolve(&[1.0, 2.0, 3.0], &[0.0, 0.0, 1.0]), &[0.0, 0.0, 1.0, 2.0, 3.0], 1e-6);
}

#[test]
fn convolve_known_small_example() {
    assert_close(&convolve(&[1.0, 2.0, 3.0], &[0.0, 1.0, 0.5]), &[0.0, 1.0, 2.5, 4.0, 1.5], 1e-6);
}

#[test]
fn convolve_input_shorter_than_ir() {
    assert_close(&convolve(&[1.0, 2.0], &[1.0, 2.0, 3.0, 4.0]), &[1.0, 4.0, 7.0, 10.0, 8.0], 1e-6);
}

#[test]
fn convolve_lcg_known_values() {
    let x = lcg(1, 12);
    let expected = [
        0.0138701, -0.331194, -0.0257516, 0.0508772, 0.341125, -0.547097, 0.494546, -0.402956, 0.113106, -0.395263, -0.276604, 0.0203226, -0.0954322,
        -0.0561459, 0.0122122, 0.00689705,
    ];
    assert_close(&convolve(&x, &IR5), &expected, 1e-5);
}

#[test]
fn convolve_matches_direct_on_1000_samples() {
    let x = lcg(7, 1000);
    let ir = lcg(99, 9);
    assert_close(&convolve(&x, &ir), &direct(&x, &ir), 1e-5);
}

#[test]
fn convolve_doubling_ir_doubles_output() {
    let x = lcg(1, 12);
    let doubled: Vec<f32> = IR5.iter().map(|s| s * 2.0).collect();
    let single: Vec<f32> = convolve(&x, &IR5).iter().map(|s| s * 2.0).collect();
    assert_close(&convolve(&x, &doubled), &single, 1e-5);
}

#[test]
fn convolve_commutes() {
    let x = lcg(1, 12);
    assert_close(&convolve(&x, &IR5), &convolve(&IR5, &x), 1e-5);
}

#[test]
fn convolve_output_length_is_n_plus_m_minus_1() {
    for (n, m) in [(1, 1), (3, 5), (12, 5), (100, 33), (257, 300), (300, 300)] {
        let out = convolve(&lcg(3, n), &lcg(4, m));
        assert_eq!(out.len(), n + m - 1);
    }
}

#[test]
fn convolve_crosses_power_of_two_257_300() {
    let x = lcg(5, 257);
    let ir = lcg(6, 300);
    assert_close(&convolve(&x, &ir), &direct(&x, &ir), 1e-5);
}

#[test]
fn convolve_empty_input_returns_empty() {
    assert!(convolve(&[], &[1.0, 2.0]).is_empty());
    assert!(convolve(&[], &[]).is_empty());
}

#[test]
fn convolve_empty_ir_returns_empty() {
    assert!(convolve(&[1.0, 2.0], &[]).is_empty());
}

#[test]
fn reverb_mix_zero_returns_dry_padded() {
    let out = convolution_reverb(&[1.0, 2.0, 3.0], &[0.0, 0.0, 1.0], 0.0, false);
    assert_close(&out, &[1.0, 2.0, 3.0, 0.0, 0.0], 1e-6);
}

#[test]
fn reverb_mix_one_returns_wet_only() {
    let out = convolution_reverb(&[1.0, 2.0, 3.0], &[0.0, 0.0, 1.0], 1.0, false);
    assert_close(&out, &[0.0, 0.0, 1.0, 2.0, 3.0], 1e-6);
}

#[test]
fn reverb_mix_half_blends() {
    let out = convolution_reverb(&[1.0, 2.0, 3.0], &[0.0, 0.0, 1.0], 0.5, false);
    assert_close(&out, &[0.5, 1.0, 2.0, 1.0, 1.5], 1e-6);
}

#[test]
fn reverb_mix_clamped_and_nan_is_zero() {
    let x = [1.0, 2.0, 3.0];
    let ir = [0.0, 0.0, 1.0];
    let wet = convolution_reverb(&x, &ir, 1.0, false);
    let dry = convolution_reverb(&x, &ir, 0.0, false);
    assert_close(&convolution_reverb(&x, &ir, 2.0, false), &wet, 1e-6);
    assert_close(&convolution_reverb(&x, &ir, -1.0, false), &dry, 1e-6);
    assert_close(&convolution_reverb(&x, &ir, f32::NAN, false), &dry, 1e-6);
}

#[test]
fn reverb_normalize_ir_scales_to_unit_energy() {
    let normalized = convolution_reverb(&[1.0], &[3.0, 4.0], 1.0, true);
    assert_close(&normalized, &[0.6, 0.8], 1e-6);
    let energy: f32 = normalized.iter().map(|s| s * s).sum();
    assert!((energy - 1.0).abs() <= 1e-6);
    assert_close(&convolution_reverb(&[1.0], &[3.0, 4.0], 1.0, false), &[3.0, 4.0], 1e-6);
}

#[test]
fn reverb_empty_cases_return_empty() {
    assert!(convolution_reverb(&[], &[1.0], 0.5, true).is_empty());
    assert!(convolution_reverb(&[1.0], &[], 0.5, true).is_empty());
}

#[test]
fn reverb_zero_ir_normalize_has_no_nan() {
    let out = convolution_reverb(&[1.0, 2.0], &[0.0, 0.0], 1.0, true);
    assert_eq!(out.len(), 3);
    assert!(out.iter().all(|s| s.is_finite() && *s == 0.0));
}
