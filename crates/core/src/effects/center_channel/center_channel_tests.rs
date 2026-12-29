use super::super::{open_stream, parse_params};
use super::*;

const RATE: u32 = 48_000;

fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((s >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.2
        })
        .collect()
}

/// The left channel's level change in dB through `args`, for the same noise with the right
/// channel `right` times as loud.
fn change(args: &str, right: f32) -> f64 {
    let l = noise(48_000, 1);
    let r: Vec<f32> = l.iter().map(|v| v * right).collect();
    let (mut a, mut b) = (vec![0.0f32; l.len()], vec![0.0f32; l.len()]);
    open_stream(&CenterChannel, &parse_params(&CenterChannel, args).unwrap(), 2, RATE).unwrap().process_block(&[&l, &r], &mut [&mut a, &mut b]);
    let power = |v: &[f32]| v[20_000..40_000].iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
    10.0 * (power(&a) / power(&l)).log10()
}

#[test]
fn panned_noise_gets_the_measured_level() {
    // (level difference in dB, change in dB) through Audition's (Default).
    for (apart, want) in [(0.0, 0.0), (1.0, 0.0), (2.0, -2.5), (3.0, -6.03), (4.0, -12.05), (5.0, -30.0), (20.0, -30.0)] {
        let got = change("", 10f32.powf(-apart / 20.0));
        assert!((got - want).abs() < 0.1, "{apart} dB apart: {got}, wanted {want}");
    }
}

#[test]
fn overlapping_blocks_add_up_to_the_input() {
    for args in ["side_db=0", "side_db=0 overlays=5 window_width=100", "side_db=0 overlays=3 fft_size=2"] {
        let p = parse_params(&CenterChannel, args).unwrap();
        let (l, late) = (noise(30_000, 3), Extractor::new(&p, 2, RATE));
        let late = super::super::compressors::Latent::latency(&late);
        let (mut a, mut b) = (vec![0.0f32; l.len()], vec![0.0f32; l.len()]);
        open_stream(&CenterChannel, &p, 2, RATE).unwrap().process_block(&[&l, &l], &mut [&mut a, &mut b]);
        for (n, (y, x)) in a[late..].iter().zip(&l).enumerate() {
            assert!((x - y).abs() < 1e-5, "{args}: frame {n}: {y}, wanted {x}");
        }
    }
}

#[test]
fn surround_finds_what_center_does_not() {
    assert!(change("extract=3", -1.0).abs() < 0.1);
    assert!((change("extract=3", 1.0) + 30.0).abs() < 0.2);
    assert!((change("extract=0", -1.0) + 30.0).abs() < 0.2);
}

#[test]
fn a_single_channel_passes_through() {
    let x = noise(9000, 5);
    let mut y = vec![0.0f32; x.len()];
    open_stream(&CenterChannel, &parse_params(&CenterChannel, "").unwrap(), 1, RATE).unwrap().process_block(&[&x], &mut [&mut y]);
    assert_eq!(x, y);
}

#[test]
fn named_frequency_ranges_match_audition() {
    let high_voice = parse_params(&CenterChannel, "range=1").unwrap();
    assert_eq!(range_hz(&high_voice), (140.0, 20_000.0));
}
