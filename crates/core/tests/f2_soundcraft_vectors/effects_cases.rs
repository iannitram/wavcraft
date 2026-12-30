//! Parametric EQ and DeEsser comparison tests against SoundCraft DSP references.

use soundcraft_dsp::biquad::FilterType;
use wavcraft_core::store::BLOCK_FRAMES;

use super::{EQ_ALL_BANDS, SHELF_Q, TOL, TempDir, biquad_reference, doc, max_diff, mixed_tone, plugin_reference, run};

#[test]
fn parametric_eq_matches_the_shared_biquad_with_every_band_on() {
    let tmp = TempDir::new("eq-all");
    let x = mixed_tone(3 * BLOCK_FRAMES + 777);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let got = run("parametric_eq", EQ_ALL_BANDS, &d);
    let want = biquad_reference(
        &x,
        &[
            (FilterType::LowShelf, 100.0, SHELF_Q, 6.0),
            (FilterType::Peak, 1000.0, 1.0, 6.0),
            (FilterType::Peak, 2500.0, 2.0, -4.0),
            (FilterType::HighShelf, 8000.0, SHELF_Q, 3.0),
        ],
    );
    let worst = max_diff(&got[0], &want);
    assert!(worst < TOL, "Parametric EQ differs from the shared biquad by {worst}");
    let moved = max_diff(&want, &x);
    assert!(moved > 0.05, "the reference barely changed the input ({moved}), so the test proves nothing");
}

#[test]
fn parametric_eq_leaves_out_a_band_at_zero_db() {
    let tmp = TempDir::new("eq-one");
    let x = mixed_tone(3 * BLOCK_FRAMES + 777);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let got = run("parametric_eq", "mid1_freq=1000 mid1_gain_db=6 mid1_q=1", &d);
    let want = biquad_reference(&x, &[(FilterType::Peak, 1000.0, 1.0, 6.0)]);
    let worst = max_diff(&got[0], &want);
    assert!(worst < TOL, "Parametric EQ with one band differs from the shared biquad by {worst}");
}

#[test]
fn deesser_multiband_matches_the_shared_plugin() {
    let tmp = TempDir::new("deess-mono");
    let x = mixed_tone(40_000);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    // Bandwidth 0 puts the band edge on the frequency, as the shared plugin takes it.
    let got = run("deesser", "frequency_hz=6000 bandwidth_hz=0 threshold_db=-30 amount_db=10", &d);
    let want = plugin_reference(std::slice::from_ref(&x));
    let worst = max_diff(&got[0], &want[0]);
    assert!(worst < TOL, "DeEsser differs from the shared plugin by {worst}");
    let acted = max_diff(&want[0], &x);
    assert!(acted > 0.01, "the shared plugin barely changed the input ({acted}), so the test proves nothing");
}

#[test]
fn deesser_multiband_matches_the_shared_plugin_on_two_channels() {
    let tmp = TempDir::new("deess-stereo");
    let left = mixed_tone(40_000);
    let right: Vec<f32> = left.iter().map(|s| s * 0.5).collect();
    let d = doc(&tmp.0, &[left.clone(), right.clone()]);
    // Bandwidth 0 puts the band edge on the frequency, as the shared plugin takes it.
    let got = run("deesser", "frequency_hz=6000 bandwidth_hz=0 threshold_db=-30 amount_db=10", &d);
    let want = plugin_reference(&[left, right]);
    assert_eq!(got.len(), 2, "the de-esser gave the wrong channel count");
    for (c, (g, w)) in got.iter().zip(&want).enumerate() {
        let worst = max_diff(g, w);
        assert!(worst < TOL, "DeEsser channel {c} differs from the shared plugin by {worst}");
    }
}
