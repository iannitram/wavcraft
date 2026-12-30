//! Tests for `verify_export` loudness/peak reporting, overshoot detection, and bad paths.

use super::*;

#[test]
fn verify_export_reports_decoded_loudness_and_peak_at_128_and_192() {
    // Catches: a stub that returns fixed numbers, the PCM measurement instead of the decoded one,
    // or a wrong target. Both bitrates must land within 0.3 LU of -16 and agree within 0.05 with
    // the independent decode-and-measure.
    let dir = TempDir::new("main");
    let signal = speech_like(4.0, -1.0);
    for bitrate in [128u32, 192] {
        let mp3 = encode(&dir.0, "main", &signal, bitrate);
        let v = verify_export(&mp3).unwrap_or_else(|e| panic!("{bitrate} kbps: verify_export: {e}"));

        assert_eq!(v.target_lufs, -16.0, "{bitrate} kbps: target for stereo");
        assert!((v.integrated_lufs + 16.0).abs() <= 0.3, "{bitrate} kbps: decoded integrated {} LUFS is not within 0.3 of -16", v.integrated_lufs);

        let m = reference(&mp3, &dir.0, &bitrate.to_string());
        assert!(
            (v.integrated_lufs - m.integrated_lufs).abs() <= 0.05,
            "{bitrate} kbps: verify integrated {} vs measure {}",
            v.integrated_lufs,
            m.integrated_lufs
        );
        assert!(
            (v.true_peak_dbtp - m.true_peak_dbtp).abs() <= 0.05,
            "{bitrate} kbps: verify true peak {} vs measure {}",
            v.true_peak_dbtp,
            m.true_peak_dbtp
        );
        assert!(v.pass, "{bitrate} kbps: expected pass, lufs={} peak={} suggestion={:?}", v.integrated_lufs, v.true_peak_dbtp, v.suggestion);
    }
}

#[test]
fn a_quieter_export_gets_different_numbers() {
    // Catches: a constant or default stub (both files would read the same) and a target that is
    // not read from the decoded channel count.
    let dir = TempDir::new("quiet");
    let loud = verify_export(&encode(&dir.0, "loud", &speech_like(4.0, -1.0), 192)).unwrap();
    let quiet_mp3 = encode(&dir.0, "quiet", &speech_like(4.0, -7.0), 192);
    let quiet = verify_export(&quiet_mp3).unwrap();

    assert!(
        (loud.integrated_lufs - quiet.integrated_lufs - 6.0).abs() <= 0.3,
        "loud {} LUFS and quiet {} LUFS do not differ by 6",
        loud.integrated_lufs,
        quiet.integrated_lufs
    );
    let m = reference(&quiet_mp3, &dir.0, "quiet-ref");
    assert!(
        (quiet.integrated_lufs - m.integrated_lufs).abs() <= 0.05,
        "quiet verify integrated {} vs measure {}",
        quiet.integrated_lufs,
        m.integrated_lufs
    );
    assert!(!quiet.pass, "a -22 LUFS export should not pass the -16 LUFS target");
}

#[test]
fn mp3_overshoot_fails_and_suggests_a_lower_ceiling() {
    // Catches: a pass flag that ignores the decoded true peak, and a missing suggestion. MP3
    // quantization pushes this -1.0 dBFS signal above -0.8 dBTP at both bitrates.
    let dir = TempDir::new("overshoot");
    let signal = square_like(4.0, -1.0);
    for bitrate in [128u32, 192] {
        let mp3 = encode(&dir.0, "overshoot", &signal, bitrate);
        let v = verify_export(&mp3).unwrap();
        assert!(v.true_peak_dbtp > -0.8, "{bitrate} kbps: expected decoded peak above -0.8, got {}", v.true_peak_dbtp);
        assert!(!v.pass, "{bitrate} kbps: peak {} dBTP should fail", v.true_peak_dbtp);
        let suggestion = v.suggestion.as_deref().unwrap_or_else(|| panic!("{bitrate} kbps: no suggestion"));
        assert!(suggestion.contains("-1.5 dBTP"), "{bitrate} kbps: suggestion {suggestion:?} does not name -1.5 dBTP");
    }
}

#[test]
fn a_missing_or_non_mp3_path_is_an_error() {
    let dir = TempDir::new("errors");
    assert!(verify_export(&dir.0.join("missing.mp3")).is_err(), "a missing path should be an error");

    let junk = dir.0.join("junk.mp3");
    std::fs::write(&junk, b"this is not an MP3 file").unwrap();
    assert!(verify_export(&junk).is_err(), "a non-MP3 file should be an error");
}
