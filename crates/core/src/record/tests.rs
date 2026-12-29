//! Unit tests for single-track WAV recording headers, depths, pause, and overflow.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::*;

mod fake_input;

/// Creates and returns an isolated temporary directory for a recording test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-record-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// (channels, rate, bits, data size from the header) read straight from the bytes.
fn header_of(path: &Path) -> (u16, u32, u16, u32, u64) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(&b[8..16], b"WAVEfmt ");
    assert_eq!(&b[36..40], b"data");
    let u16at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    assert_eq!(u32at(4), 36 + u32at(40), "RIFF size matches the data size");
    (u16at(22), u32at(24), u16at(34), u32at(40), b.len() as u64)
}

#[test]
fn take_names_are_utc_dates_and_never_collide() {
    assert_eq!(take_stem(0), "Take 1970-01-01 00.00.00");
    assert_eq!(take_stem(1_792_505_002), "Take 2026-10-20 14.03.22");
    assert_eq!(take_stem(951_782_400 + 86_399), "Take 2000-02-29 23.59.59");
    let dir = scratch("names");
    let a = create_take(&dir, RecFormat::default(), 1_792_505_002).unwrap();
    let b = create_take(&dir, RecFormat::default(), 1_792_505_002).unwrap();
    assert_ne!(a.path(), b.path());
    assert!(b.path().to_string_lossy().ends_with("Take 2026-10-20 14.03.22 (2).wav"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_take_is_never_overwritten() {
    let dir = scratch("exclusive");
    let path = dir.join("x.wav");
    std::fs::write(&path, b"precious").unwrap();
    assert!(TakeWriter::create(&path, RecFormat::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
    let _ = std::fs::remove_dir_all(&dir);
}

/// C022: the header is valid from the moment the file exists, and after each update it
/// covers everything written; a copy of the file taken then (what a kill leaves) reads whole.
#[test]
fn the_header_is_valid_at_every_moment() {
    let dir = scratch("header");
    let fmt = RecFormat { rate: 48_000, channels: 2, bits: 24, inputs: 0 };
    let mut w = create_take(&dir, fmt, 5).unwrap();
    assert_eq!(header_of(w.path()), (2, 48_000, 24, 0, 44), "valid and empty at once");
    w.write_frames(&vec![0.25; 2 * 1000]).unwrap();
    // Before an update the header still says 0: valid, but short.
    assert_eq!(header_of(w.path()).3, 0);
    w.update_header().unwrap();
    assert_eq!(header_of(w.path()), (2, 48_000, 24, 6_000, 44 + 6_000));
    // More data after the update: a kill now leaves the file longer than its header says,
    // and the header still describes a whole number of frames.
    w.write_frames(&vec![0.25; 2 * 500]).unwrap();
    let killed = dir.join("killed.wav");
    std::fs::copy(w.path(), &killed).unwrap();
    let (_, _, _, data, len) = header_of(&killed);
    assert_eq!(data, 6_000);
    assert_eq!(len, 44 + 9_000);
    assert_eq!(u64::from(data) % fmt.block_align(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn samples_are_converted_at_each_depth() {
    for (bits, width) in [(16u16, 2usize), (24, 3), (32, 4)] {
        let dir = scratch(&format!("depth{bits}"));
        let mut w = create_take(&dir, RecFormat { rate: 48_000, channels: 1, bits, inputs: 0 }, 1).unwrap();
        w.write_frames(&[1.0, -1.0, 0.5, 0.0, 2.0, f32::NAN]).unwrap();
        w.update_header().unwrap();
        let b = std::fs::read(w.path()).unwrap();
        let d = &b[44..];
        assert_eq!(d.len(), 6 * width);
        let at = |i: usize| -> f64 {
            let s = &d[i * width..(i + 1) * width];
            match bits {
                16 => f64::from(i16::from_le_bytes([s[0], s[1]])) / 32767.0,
                24 => f64::from(i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) / 8_388_607.0,
                _ => f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])),
            }
        };
        let tol = if bits == 32 { 0.0 } else { 1e-4 };
        let want = if bits == 32 { [1.0, -1.0, 0.5, 0.0, 2.0, 0.0] } else { [1.0, -1.0, 0.5, 0.0, 1.0, 0.0] };
        for (i, w) in want.iter().enumerate() {
            assert!((at(i) - w).abs() <= tol, "{bits}-bit sample {i}: {} vs {w}", at(i));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_paused_take_holds_only_what_was_recorded() {
    let dir = scratch("paused");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 16, inputs: 0 };
    let ring = Ring::new(48_000, 1);
    let rec = Recorder::start(create_take(&dir, fmt, 11).unwrap(), ring.clone()).unwrap();
    ring.push(&[0.5; 4_800]);
    ring.set_paused(true);
    ring.push(&[0.5; 9_600]);
    ring.set_paused(false);
    let resume_at = ring.accepted_frames();
    ring.push(&[0.5; 2_400]);
    let take = rec.stop();
    assert_eq!((take.frames, take.dropped_frames, resume_at), (7_200, 0, 4_800));
    assert_eq!(header_of(&take.path).3, 14_400);
    let _ = std::fs::remove_dir_all(&dir);
}

/// C035: a writer that falls behind a small ring loses frames, counts them, and the take
/// is still a readable WAV holding exactly the frames that were kept.
#[test]
fn an_overflow_is_counted_and_the_take_stays_readable() {
    let dir = scratch("overflow");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 16, inputs: 0 };
    let ring = Ring::new(1_000, 1);
    let rec = Recorder::start_stalled(create_take(&dir, fmt, 12).unwrap(), ring.clone(), Duration::from_secs(1)).unwrap();
    for _ in 0..10 {
        ring.push(&[0.5; 480]);
    }
    crate::mtrecord::wait_until("the writer to drain the ring after its stall", Duration::from_secs(20), || rec.status().frames >= 1_000);
    ring.push(&[0.5; 480]);
    let take = rec.stop();
    assert_eq!(take.dropped_frames, 4_800 - 1_000);
    assert_eq!(take.frames + take.dropped_frames, 5_280);
    assert_eq!(u64::from(header_of(&take.path).3), take.frames * 2);
    assert_eq!(take.error, None);
    let _ = std::fs::remove_dir_all(&dir);
}
