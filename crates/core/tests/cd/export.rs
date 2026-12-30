//! Tests for CD WAV/CUE export, cancellation cleanup, and safe file replacement.

use super::*;

#[test]
fn export_writes_one_wav_of_the_layouts_length_and_a_cue_and_converts() {
    let d = TempDir::new("export");
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.5), "stereo");
    l.add(doc(&d.0.join("b"), 22_050, 1, 22_050 + 100, 0.25), "mono22");
    l.set_pause(1, 0.5).unwrap();
    let w = l.warnings();
    assert!(w.len() == 1 && w[0].contains("Track 2") && w[0].contains("22050 Hz") && w[0].contains("mono to stereo"), "{w:?}");
    let out = d.0.join("out");
    let r = l.export(&out, "disc", &mut |_| {}, &AtomicBool::new(false)).unwrap();
    // 150 + 75 + 38 + 76 frames (22150 source frames are 44300 samples, 75.3 CD frames).
    assert_eq!(r.total_frames, 339);
    let bytes = std::fs::read(&r.wav).unwrap();
    assert_eq!(bytes.len() as u64, 44 + 339 * 588 * 4);
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 44_100);
    assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(bytes[34..36].try_into().unwrap()), 16);
    let sample = |frame: usize, ch: usize| i16::from_le_bytes(bytes[44 + (frame * 2 + ch) * 2..][..2].try_into().unwrap());
    assert_eq!(sample(100, 0), 0, "the first pause is silence");
    assert_eq!(sample(150 * 588 + 10, 0), 16384);
    let m = (150 + 75 + 38) * 588 + 100;
    assert_eq!((sample(m, 0), sample(m, 1)), (8192, 8192), "mono became stereo at the same level");
    assert_eq!(sample(338 * 588 + 587, 0), 0, "the padding after the audio is silence");
    let cue = std::fs::read_to_string(&r.cue).unwrap();
    assert!(cue.contains("INDEX 01 00:02:00") && cue.contains("INDEX 00 00:03:00") && cue.contains("INDEX 01 00:03:38"), "{cue}");
    // No temporary file is left behind.
    assert!(std::fs::read_dir(&out).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("wavcraft-tmp")));
}

#[test]
fn a_cancelled_or_invalid_export_leaves_nothing() {
    let d = TempDir::new("cancel");
    let mut l = CdLayout::default();
    assert!(l.export(&d.0.join("o"), "x", &mut |_| {}, &AtomicBool::new(false)).is_err(), "no tracks");
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.5), "a");
    l.tracks[0].isrc = "bad".into();
    assert!(l.export(&d.0.join("o"), "x", &mut |_| {}, &AtomicBool::new(false)).is_err(), "bad ISRC");
    l.tracks[0].isrc.clear();
    assert!(l.export(&d.0.join("o"), "x", &mut |_| {}, &AtomicBool::new(true)).is_err(), "cancelled");
    let left: Vec<_> = std::fs::read_dir(d.0.join("o")).map(|r| r.map(|e| e.unwrap().file_name()).collect()).unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn an_existing_wav_survives_a_failed_export() {
    let d = TempDir::new("keep");
    let out = d.0.join("o");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("x.wav"), b"old").unwrap();
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.5), "a");
    assert!(l.export(&out, "x", &mut |_| {}, &AtomicBool::new(true)).is_err());
    assert_eq!(std::fs::read(out.join("x.wav")).unwrap(), b"old");
}

/// The export replaces files as a save does: a link stays a link and the bits are kept.
#[cfg(unix)]
#[test]
fn export_over_old_files_keeps_their_bits_and_links() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = TempDir::new("overwrite");
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.5), "one");
    let (out, real) = (d.0.join("out"), d.0.join("real.wav"));
    std::fs::create_dir_all(&out).unwrap();
    symlink(&real, out.join("disc.wav")).unwrap();
    for path in [&real, &out.join("disc.cue")] {
        std::fs::write(path, "old").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    l.export(&out, "disc", &mut |_| {}, &AtomicBool::new(false)).unwrap();
    assert!(std::fs::symlink_metadata(out.join("disc.wav")).unwrap().file_type().is_symlink());
    assert_eq!(&std::fs::read(&real).unwrap()[..4], b"RIFF");
    for path in [&real, &out.join("disc.cue")] {
        assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600, "{path:?}");
    }
}
