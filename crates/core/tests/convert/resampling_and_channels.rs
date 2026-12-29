//! Resampling accuracy, block continuity, channel conversion, and validation tests.

use super::*;

#[test]
fn a_sine_resampled_up_matches_the_ideal_sine() {
    let t = TempDir::new("up");
    let doc = doc_at(&t.0, 44_100, &[sine(44_100, 1000.0, 44_100, 0.5)]);
    let out = run(&doc, &rate(48_000));
    assert_eq!((out.sample_rate(), out.len_frames()), (48_000, 48_000));
    let got = &content(&out)[0];
    let want = sine(48_000, 1000.0, 48_000, 0.5);
    let err: Vec<f32> = got.iter().zip(&want).map(|(a, b)| a - b).collect();
    // Away from the two ends (where the file stops) the error is far below the signal.
    let db = rms_db(&err, 2_000, 46_000);
    assert!(db < -80.0, "error {db:.1} dB re full scale");
}

#[test]
fn a_sine_resampled_down_keeps_its_level_and_a_tone_above_the_new_nyquist_is_removed() {
    let t = TempDir::new("down");
    let doc = doc_at(&t.0, 48_000, &[sine(48_000, 3000.0, 96_000, 0.5), sine(48_000, 12_000.0, 96_000, 0.5)]);
    let out = run(&doc, &rate(16_000));
    assert_eq!(out.len_frames(), 32_000);
    let c = content(&out);
    let kept = rms_db(&c[0], 2_000, 30_000);
    assert!((kept - rms_db(&sine(16_000, 3000.0, 32_000, 0.5), 2_000, 30_000)).abs() < 0.05, "3 kHz level {kept:.2} dB");
    let alias = rms_db(&c[1], 2_000, 30_000);
    assert!(alias < -80.0, "12 kHz tone leaves {alias:.1} dB behind");
}

#[test]
fn every_quality_gives_the_right_length_and_a_steady_level() {
    let t = TempDir::new("q");
    let doc = doc_at(&t.0, 44_100, &[vec![0.25; 30_000]]);
    for q in Quality::ALL {
        let out = run(&doc, &ConvertSettings { rate: Some(22_050), quality: q, ..ConvertSettings::default() });
        assert_eq!(out.len_frames(), 15_000, "{q:?}");
        let c = &content(&out)[0];
        assert!(c[1_000..14_000].iter().all(|v| (v - 0.25).abs() < 1e-4), "{q:?}: DC held");
    }
}

#[test]
fn blocks_of_a_long_file_join_without_a_seam() {
    // Three blocks in, so the resampler's history crosses the block joins.
    let n = BLOCK_FRAMES * 3 + 123;
    let t = TempDir::new("long");
    let doc = doc_at(&t.0, 44_100, &[sine(44_100, 440.0, n, 0.5)]);
    let out = run(&doc, &rate(48_000));
    assert_eq!(out.len_frames(), (n as u64 * 48_000 + 22_050) / 44_100);
    let got = &content(&out)[0];
    let want = sine(48_000, 440.0, got.len(), 0.5);
    let err: Vec<f32> = got.iter().zip(&want).map(|(a, b)| a - b).collect();
    assert!(rms_db(&err, 1_000, got.len() - 1_000) < -80.0);
    // The result was written as whole blocks of the store, never one whole-file buffer.
    assert!(out.channel(0).unwrap().piece_count() >= 3);
}

#[test]
fn mono_to_stereo_duplicates_and_shares_the_blocks() {
    let t = TempDir::new("m2s");
    let data = sine(48_000, 220.0, 1000, 0.5);
    let doc = doc_at(&t.0, 48_000, std::slice::from_ref(&data));
    let out = run(&doc, &ConvertSettings { channels: Some(2), ..ConvertSettings::default() });
    assert_eq!((out.channel_count(), out.len_frames()), (2, 1000));
    let c = content(&out);
    assert_eq!(c[0], data);
    assert_eq!(c[1], data);
    assert_eq!(out.source().channels, 2);
    // Both channels point at the same blocks: no second copy on disk.
    assert!(Arc::ptr_eq(out.channel(0).unwrap(), out.channel(1).unwrap()));
}

#[test]
fn stereo_to_mono_mixes_by_percent() {
    let t = TempDir::new("s2m");
    let l: Vec<f32> = (0..500).map(|n| n as f32 / 1000.0).collect();
    let r: Vec<f32> = (0..500).map(|n| -0.5 + n as f32 / 2000.0).collect();
    let doc = doc_at(&t.0, 48_000, &[l.clone(), r.clone()]);
    let mono = |pct: Vec<f32>| content(&run(&doc, &ConvertSettings { channels: Some(1), mix_pct: pct, ..ConvertSettings::default() }))[0].clone();
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    let mean: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) / 2.0).collect();
    assert!(near(&mono(vec![]), &mean), "default is half and half");
    assert!(near(&mono(vec![100.0, 0.0]), &l), "left only");
    assert!(near(&mono(vec![0.0, 100.0]), &r), "right only");
    let mix: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.25 * a + 0.75 * b).collect();
    assert!(near(&mono(vec![25.0, 75.0]), &mix));
}

#[test]
fn channel_changes_with_no_mapping_and_bad_numbers_are_refused() {
    let t = TempDir::new("bad");
    let doc = doc_at(&t.0, 48_000, &[vec![0.1; 100], vec![0.2; 100]]);
    let go = |s: ConvertSettings| convert::convert(&doc, &s, &AtomicBool::new(false), &mut |_| {}).unwrap_err().to_string();
    assert!(go(ConvertSettings { channels: Some(3), ..ConvertSettings::default() }).contains("not supported"));
    assert!(go(ConvertSettings { channels: Some(1), mix_pct: vec![100.0], ..ConvertSettings::default() }).contains("percentages"));
    assert!(go(rate(0)).contains("not a usable"));
    assert!(go(rate(9_999_999)).contains("not a usable"));
}
