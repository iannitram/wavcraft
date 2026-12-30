//! Edge-case tests for take recovery: partial frames, damaged headers, empty takes, orphans, and discard.

use super::*;

#[test]
fn a_partial_frame_at_the_end_is_kept_not_cut() {
    let dir = scratch("partial");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 24, inputs: 0 };
    let path = crashed_take(&dir, fmt, 1_000, 500);
    {
        use std::io::Write;
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(&[1, 2]).unwrap();
    }
    let len = std::fs::metadata(&path).unwrap().len();
    let found = unfinished_takes(&dir);
    assert_eq!(found[0].frames, 1_500);
    repair_take(&found[0]).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), len, "the two stray bytes are still there");
    assert_eq!(open(&path, &dir).frames(), 1_500, "and the take still opens");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_header_is_rebuilt_from_the_marker() {
    let dir = scratch("damaged");
    let fmt = RecFormat { rate: 44_100, channels: 1, bits: 16, inputs: 0 };
    let path = crashed_take(&dir, fmt, 2_000, 1_000);
    {
        use std::io::{Seek, Write};
        let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        f.seek(std::io::SeekFrom::Start(0)).unwrap();
        f.write_all(&[0u8; 44]).unwrap();
    }
    let found = unfinished_takes(&dir);
    assert_eq!((found.len(), found[0].fmt, found[0].frames), (1, fmt, 3_000));
    repair_take(&found[0]).unwrap();
    let doc = open(&path, &dir);
    assert_eq!((doc.frames(), doc.sample_rate()), (3_000, 44_100));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_take_with_no_audio_keeps_its_file_and_loses_only_the_marker() {
    let dir = scratch("empty");
    let w = create_take(&dir, RecFormat::default(), 7).unwrap();
    let path = w.path().to_path_buf();
    drop(w);
    assert!(unfinished_takes(&dir).is_empty());
    assert!(path.exists(), "the file is never deleted by a scan");
    assert!(!marker_path(&path).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_marker_without_its_take_is_left_alone() {
    let dir = scratch("orphan");
    let marker = dir.join("Take x.wav.recording");
    std::fs::write(&marker, "WavCraft unfinished take\nrate=48000\nch=1\nbits=24\n").unwrap();
    assert!(unfinished_takes(&dir).is_empty());
    assert!(marker.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn discard_removes_the_take_and_its_marker_only_when_asked() {
    let dir = scratch("discard");
    let path = crashed_take(&dir, RecFormat::default(), 100, 10);
    let other = dir.join("keep me.wav");
    std::fs::write(&other, b"x").unwrap();
    let found = unfinished_takes(&dir);
    assert!(path.exists());
    discard_take(&found[0]).unwrap();
    assert!(!path.exists() && !marker_path(&path).exists());
    assert!(other.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
