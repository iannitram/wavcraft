//! Frequency response and gain-slider tests for Graphic EQ.

use super::*;

#[test]
fn all_zero_is_bit_identical() {
    let tmp = TempDir::new("zero");
    let data = vec![sine(1000.0, BLOCK_FRAMES + 123), sine(300.0, BLOCK_FRAMES + 123)];
    let d = doc(&tmp.0, &data);
    for bands in 0..3 {
        let out = run(&d, &settings(bands, &[], 0.0));
        for (c, want) in data.iter().enumerate() {
            assert_eq!(&read(&out, c), want, "bands choice {bands}, channel {c}");
        }
    }
}

#[test]
fn ten_band_one_khz_boost_is_local() {
    // Band 6 of the 10-band layout is 1 kHz.
    let p = settings(0, &[(6, 12.0)], 0.0);
    let at_1k = gain_db(&p, 1000.0, "g1k");
    assert!((at_1k - 12.0).abs() <= 1.0, "1 kHz moved {at_1k} dB");
    for hz in [125.0, 8000.0] {
        let g = gain_db(&p, hz, &format!("g{hz}"));
        assert!(g.abs() < 1.0, "{hz} Hz moved {g} dB");
    }
}

#[test]
fn thirty_band_all_up_six_has_bounded_ripple() {
    let gains: Vec<(usize, f64)> = (1..=30).map(|n| (n, 6.0)).collect();
    let p = settings(2, &gains, 0.0);
    for hz in [100.0, 180.0, 440.0, 1000.0, 1900.0, 3500.0, 7000.0, 10_000.0] {
        let g = gain_db(&p, hz, &format!("r{hz}"));
        assert!((g - 6.0).abs() <= 1.5, "{hz} Hz moved {g} dB");
    }
}

#[test]
fn the_top_slider_is_a_treble_shelf_heard_at_48k() {
    // Catches: a top band (>22k / >25k) skipped above 0.45 x the rate, so its slider does nothing.
    for (bands, top) in [(1, 20), (2, 30)] {
        let p = settings(bands, &[(top, 8.0)], 0.0);
        let high = gain_db(&p, 19_000.0, &format!("shelf{bands}"));
        assert!(high > 5.0, "{top} bands: 19 kHz moved only {high} dB");
        let low = gain_db(&p, 1000.0, &format!("shelf-low{bands}"));
        assert!(low.abs() < 0.5, "{top} bands: 1 kHz moved {low} dB");
    }
}

#[test]
fn bands_beyond_the_chosen_count_are_ignored() {
    // 10 bands chosen: sliders 11..30 do nothing.
    let p = settings(0, &[(20, 24.0), (30, 24.0)], 0.0);
    let tmp = TempDir::new("ignored");
    let data = vec![sine(1000.0, 5000)];
    assert_eq!(read(&run(&doc(&tmp.0, &data), &p), 0), data[0]);
}

#[test]
fn master_gain_applies() {
    let g = gain_db(&settings(0, &[], -6.0), 1000.0, "master");
    assert!((g + 6.0).abs() < 0.05, "master moved {g} dB");
}
