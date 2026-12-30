//! Integrated loudness, gating, loudness range, and intersample true-peak tests.

use super::*;

#[test]
fn a_1khz_stereo_sine_at_minus_20_dbfs_reads_minus_20_lufs() {
    let t = TempDir::new("sine");
    let s = sine(20.0, 1000.0, -20.0);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let m = run(&doc, 0..doc.len_frames());
    assert!((m.integrated_lufs + 20.0).abs() < 0.1, "{m:?}");
    assert!((m.sample_peak_dbfs + 20.0).abs() < 0.01, "{m:?}");
    assert!((m.true_peak_dbtp + 20.0).abs() < 0.3, "{m:?}");
    assert!(m.range_lu < 0.2, "a steady tone has no range: {m:?}");
    assert_eq!(m.frames, doc.len_frames());
}

#[test]
fn one_channel_reads_three_db_lower_than_two() {
    let t = TempDir::new("mono");
    let s = sine(10.0, 1000.0, -20.0);
    let doc = doc_from(&t.0, &[s.clone(), vec![0.0; s.len()]]);
    let m = run(&doc, 0..doc.len_frames());
    assert!((m.integrated_lufs + 23.01).abs() < 0.1, "{m:?}");
}

#[test]
fn silence_is_gated_out_and_so_is_a_passage_far_below_the_rest() {
    let t = TempDir::new("gate");
    let loud = sine(10.0, 1000.0, -20.0);
    let quiet = sine(10.0, 1000.0, -45.0);
    let mut l = loud.clone();
    l.extend(vec![0.0; 10 * RATE as usize]);
    l.extend(&quiet);
    let doc = doc_from(&t.0, &[l.clone(), l]);
    let m = run(&doc, 0..doc.len_frames());
    // Absolute gate (-70) drops the silence; relative gate (10 LU under the rest) drops the -45 passage.
    assert!((m.integrated_lufs + 20.0).abs() < 0.15, "{m:?}");
}

#[test]
fn loudness_range_of_two_levels_ten_db_apart_is_about_ten_lu() {
    let t = TempDir::new("lra");
    let mut l = sine(30.0, 1000.0, -30.0);
    l.extend(sine(30.0, 1000.0, -20.0));
    let doc = doc_from(&t.0, &[l.clone(), l]);
    let m = run(&doc, 0..doc.len_frames());
    assert!((m.range_lu - 10.0).abs() < 0.5, "{m:?}");
}

#[test]
fn true_peak_sees_what_the_samples_miss() {
    let t = TempDir::new("tp");
    // A sine at a quarter of the sample rate, 45 degrees in: every sample is +-0.7071 of the
    // peak, but the waveform between them reaches the full peak.
    let a = 0.9f64;
    let s: Vec<f32> = (0..RATE as usize * 5).map(|n| (a * (PI * n as f64 / 2.0 + PI / 4.0).sin()) as f32).collect();
    let doc = doc_from(&t.0, &[s]);
    let m = run(&doc, 0..doc.len_frames());
    let want_sample = 20.0 * (a * 0.5f64.sqrt()).log10();
    let want_true = 20.0 * a.log10();
    assert!((m.sample_peak_dbfs - want_sample).abs() < 0.01, "{m:?}");
    // The true peak is the full amplitude: this is the worst case for the 12-tap-a-phase 4x
    // interpolator in soundcraft-dsp (a quarter of the sample rate, 45 degrees), so it may read a
    // little high but not low. The window is -0.1 dB to +0.6 dB around the analytic -0.92 dBTP.
    assert!(m.true_peak_dbtp > want_true - 0.1 && m.true_peak_dbtp < want_true + 0.6, "true peak {} vs {want_true}: {m:?}", m.true_peak_dbtp);
    assert!(m.true_peak_dbtp > m.sample_peak_dbfs + 2.5);
}
