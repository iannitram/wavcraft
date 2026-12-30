//! Export size estimation tests for PCM and FLAC formats.

use super::*;

#[test]
fn f87_pcm_estimates_are_exact_for_every_format_and_type() {
    let t = TempDir::new("est");
    let frames = 2 * BLOCK_FRAMES + 77;
    let doc = doc_from(&t.0.join("store"), &exact(16, frames));
    for format in [SaveFormat::Wav, SaveFormat::Aiff] {
        for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
            for kind in AiffKind::ALL {
                let est = estimate_size(&doc, format, ty, kind).unwrap();
                assert!(est.exact);
                let path = t.0.join(format!("{}-{}-{}.{}", format.key(), ty.key(), kind.key(), format.extension()));
                save_aiff_kind(&doc, &path, format, ty, kind, &mut |_| {}).unwrap();
                assert_eq!(est.bytes, std::fs::metadata(&path).unwrap().len(), "{format:?} {ty:?} {kind:?}");
            }
        }
    }
}

#[test]
fn f87_an_odd_length_pcm_estimate_counts_the_pad_byte() {
    let t = TempDir::new("odd");
    let doc = doc_from(&t.0.join("store"), &[vec![0.25; 1001]]); // mono 24-bit: 3003 data bytes
    for format in [SaveFormat::Wav, SaveFormat::Aiff] {
        let est = estimate_size(&doc, format, SampleType::Int24, AiffKind::Aiff).unwrap();
        let path = t.0.join(format!("o.{}", format.extension()));
        save(&doc, &path, format, SampleType::Int24, &mut |_| {}).unwrap();
        assert_eq!(est.bytes, std::fs::metadata(&path).unwrap().len());
    }
}

#[test]
fn f87_flac_estimate_is_labelled_and_close() {
    let t = TempDir::new("flac");
    let frames = 40 * BLOCK_FRAMES + 5;
    let doc = doc_from(&t.0.join("store"), &music_like(frames));
    for ty in [SampleType::Int16, SampleType::Int24] {
        let est = estimate_size(&doc, SaveFormat::Flac, ty, AiffKind::Aiff).unwrap();
        assert!(!est.exact);
        let path = t.0.join(format!("a{}.flac", ty.key()));
        save(&doc, &path, SaveFormat::Flac, ty, &mut |_| {}).unwrap();
        let actual = std::fs::metadata(&path).unwrap().len() as f64;
        let ratio = est.bytes as f64 / actual;
        assert!((0.85..1.15).contains(&ratio), "{ty:?}: estimate {} vs actual {actual}", est.bytes);
    }
    assert!(estimate_size(&doc, SaveFormat::Flac, SampleType::Float32, AiffKind::Aiff).is_err());
}

#[test]
fn f87_estimate_tracks_the_format_and_type() {
    let t = TempDir::new("track");
    let doc = doc_from(&t.0.join("store"), &exact(16, 10_000));
    let size = |f, ty| estimate_size(&doc, f, ty, AiffKind::Aiff).unwrap().bytes;
    assert!(size(SaveFormat::Wav, SampleType::Int16) < size(SaveFormat::Wav, SampleType::Int24));
    assert!(size(SaveFormat::Wav, SampleType::Int24) < size(SaveFormat::Wav, SampleType::Int32));
    assert_eq!(size(SaveFormat::Wav, SampleType::Int32), size(SaveFormat::Aiff, SampleType::Int32) - 54 + 44); // WAV 44-byte header vs AIFF 54
}
