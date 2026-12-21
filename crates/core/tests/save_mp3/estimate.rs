//! CBR size estimation and validation tests for MP3 export.

use super::silent_doc;
use wavcraft_core::mp3_options::Mp3Options;
use wavcraft_core::save::{AiffKind, SampleType, SaveFormat, estimate_mp3_size, estimate_size};

#[test]
fn the_mp3_estimate_is_the_cbr_size() {
    let dir = std::env::temp_dir().join(format!("wavcraft-mp3-cbr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 10 s, 44.1 kHz stereo: 192 kbps is 240000 bytes (estimate_size uses the default rate).
    let stereo = silent_doc(&dir, 441_000, 44_100, 2);
    let est = estimate_size(&stereo, SaveFormat::Mp3, SampleType::Int16, AiffKind::Aiff).unwrap();
    assert!((237_600..=242_400).contains(&est.bytes), "{}", est.bytes);
    assert!(!est.exact);
    // 5 s, 48 kHz, mono mix at 128 kbps: 80000 bytes.
    let mono = silent_doc(&dir, 240_000, 48_000, 2);
    let est = estimate_mp3_size(&mono, Mp3Options { bitrate_kbps: 128, mono: true }).unwrap();
    assert!((79_200..=80_800).contains(&est.bytes), "{}", est.bytes);
    assert!(!est.exact);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_mp3_estimate_refuses_what_the_save_would() {
    let dir = std::env::temp_dir().join(format!("wavcraft-mp3-refuse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 96 kHz is resampled to 48 kHz and keeps the same duration, so the CBR size estimate succeeds.
    let rate = silent_doc(&dir, 96_000, 96_000, 2);
    let est = estimate_mp3_size(&rate, Mp3Options::default()).unwrap();
    assert!((23_700..=24_300).contains(&est.bytes), "{}", est.bytes);
    let six_ch = silent_doc(&dir, 48_000, 48_000, 6);
    let err = estimate_mp3_size(&six_ch, Mp3Options::default()).unwrap_err();
    assert!(err.to_string().contains("mono or stereo"), "{err}");
    let bitrate = silent_doc(&dir, 44_100, 44_100, 2);
    let err = estimate_mp3_size(&bitrate, Mp3Options { bitrate_kbps: 100, mono: false }).unwrap_err();
    assert!(err.to_string().contains("100 kbps"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
