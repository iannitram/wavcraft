//! Unit tests for crash-safe take writers, fake input capture, and oversized files.

use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use soundcraft_model::TrackId;

use crate::multitrack::MAX_IMPORT_FILE_BYTES;

use super::super::recorder::run_fake;
use super::super::*;
use super::{StopOnDrop, scratch, session, wait_until};

#[test]
fn a_take_file_is_readable_after_a_kill_mid_write() {
    let dir = scratch("crash");
    let p = dir.join("t.wav");
    let mut w = TakeWriter::create(&p, 1, 48_000).unwrap_or_else(|e| panic!("{e}"));
    // 1 s of audio in 0.01 s blocks: patched every 0.25 s.
    for k in 0..100 {
        w.write(&[fake_samples(0, k * 480, 480, 48_000)]).unwrap_or_else(|e| panic!("{e}"));
    }
    // No finish: the process "dies" here (the writer is leaked, nothing more is written).
    std::mem::forget(w);
    let (ch, rate, frames) = readable_frames(&p).unwrap_or_else(|| panic!("header"));
    assert_eq!((ch, rate), (1, 48_000));
    assert!(frames >= 36_000, "everything up to the last patch is there: {frames}");
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{e}"));
    let (_, buf) = soundcraft_audio_io::decode(&bytes, Some("wav")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(buf.frames() as u64, frames);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_fake_input_is_deterministic_and_the_recorder_writes_a_take() {
    assert_eq!(fake_samples(2, 100, 8, 48_000), fake_samples(2, 100, 8, 48_000));
    assert_ne!(fake_samples(0, 0, 8, 48_000), fake_samples(1, 0, 8, 48_000));
    let dir = scratch("rec");
    let plan = TakePlan { track: TrackId(1), inputs: vec![0], path: dir.join("x.wav") };
    // Not through the environment (tests share it): run the loop directly.
    let w = TakeWriter::create(&plan.path, 1, 48_000).unwrap_or_else(|e| panic!("{e}"));
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        let t0 = std::time::Instant::now();
        let h = s.spawn(|| run_fake(vec![(plan.clone(), w)], 48_000, &stop));
        let _stop_on_panic = StopOnDrop(&stop);
        // About 0.3 s of audio: wait until the take's header shows it, then stop.
        wait_until("the take to hold 9600 frames", Duration::from_secs(20), || readable_frames(&plan.path).is_some_and(|(_, _, f)| f >= 9_600));
        stop.store(true, Ordering::SeqCst);
        let out = h.join().unwrap_or_else(|_| panic!("thread"));
        let max_frames = (t0.elapsed().as_secs_f64() * 48_000.0).ceil() as u64 + FAKE_BLOCK as u64;
        assert!(out.failures.is_empty());
        assert!(
            out.written[0].frames >= 9_600 && out.written[0].frames <= max_frames,
            "wrote {} frames in {:?} (max {max_frames})",
            out.written[0].frames,
            t0.elapsed(),
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_failing_track_does_not_cost_the_other_tracks_their_take() {
    let dir = scratch("fail");
    let (pa, pb) = (dir.join("a.wav"), dir.join("b.wav"));
    let plan_a = TakePlan { track: TrackId(1), inputs: vec![0], path: pa.clone() };
    let plan_b = TakePlan { track: TrackId(2), inputs: vec![1], path: pb.clone() };
    let wa = TakeWriter::create(&pa, 1, 48_000).unwrap_or_else(|e| panic!("{e}"));
    let mut wb = TakeWriter::create(&pb, 1, 48_000).unwrap_or_else(|e| panic!("{e}"));
    // A write that fails, like a full disk: the handle can only read.
    wb.file = File::open(&pb).unwrap_or_else(|e| panic!("{e}"));
    let stop = AtomicBool::new(false);
    let report = std::thread::scope(|s| {
        let h = s.spawn(|| run_fake(vec![(plan_b.clone(), wb), (plan_a.clone(), wa)], 48_000, &stop));
        let _stop_on_panic = StopOnDrop(&stop);
        // The good track has its 9600 frames on disk (its header is patched every 0.25 s of audio).
        wait_until("the good track to hold 9600 frames", Duration::from_secs(20), || readable_frames(&pa).is_some_and(|(_, _, f)| f >= 9_600));
        stop.store(true, Ordering::SeqCst);
        h.join().unwrap_or_else(|_| panic!("thread"))
    });
    assert_eq!(report.failures.len(), 2, "the failed write, and the failed finish of that file: {:?}", report.failures);
    assert!(report.failures[0].contains("b.wav"));
    assert_eq!(report.written.len(), 1, "the good track's take is reported even though the other failed");
    assert_eq!(report.written[0].track, TrackId(1));
    assert!(report.written[0].frames >= 9_600);
    assert!(readable_frames(&pa).is_some_and(|(_, _, f)| f == report.written[0].frames), "its header was patched");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn place_take_in_rejects_oversized_file() -> std::io::Result<()> {
    let (mut m, a, _) = session();
    let dir = scratch("oversized");
    let path = dir.join("huge.wav");
    let f = File::create(&path)?;
    f.set_len(MAX_IMPORT_FILE_BYTES + 1)?;
    drop(f);
    let res = m.place_take_in(a, 0, &path, None);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(res.is_err());
    Ok(())
}
