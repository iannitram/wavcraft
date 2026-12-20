use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use soundcraft_model::time::Range;
use soundcraft_model::{BitDepthSetting, ClipContent, TrackId};

use crate::multitrack::{MAX_IMPORT_FILE_BYTES, Multitrack};

use super::recorder::run_fake;
use super::*;

/// Poll `ready` until it holds, failing after `timeout`. Tests wait on what the recorder has
/// written, not on a fixed wall-clock sleep: a slow runner just takes longer to get there.
pub(crate) fn wait_until(what: &str, timeout: Duration, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < timeout, "timed out after {timeout:?} waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Sets the recorder's `stop` when dropped. A test keeps one of these alive across its waits:
/// when `wait_until` panics, unwinding drops it and the fake input thread exits, so the scope
/// joins instead of hanging.
struct StopOnDrop<'a>(&'a AtomicBool);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-rec-{}-{name}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
    d
}

fn session() -> (Multitrack, TrackId, TrackId) {
    let mut m = Multitrack::new("Rec", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(Some("Vox"), 1).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(Some("Gtr"), 2).unwrap_or_else(|e| panic!("{e}"));
    (m, a, b)
}

fn write_take(path: &Path, frames: usize, ch: usize) {
    let mut w = TakeWriter::create(path, ch, 48_000).unwrap_or_else(|e| panic!("{e}"));
    let block: Vec<Vec<f32>> = (0..ch).map(|c| fake_samples(c, 0, frames, 48_000)).collect();
    w.write(&block).unwrap_or_else(|e| panic!("{e}"));
    w.finish().unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn arming_picks_the_input_channel_and_plans_take_files() {
    let (mut m, a, b) = session();
    assert!(m.arm_track(a, Some(0)).is_err(), "channels count from 1");
    m.arm_track(a, Some(3)).unwrap_or_else(|e| panic!("{e}"));
    m.arm_track(b, Some(5)).unwrap_or_else(|e| panic!("{e}"));
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    assert_eq!((t.mixer.record_arm, input_label(&t.mixer.input).as_str()), (true, "In 3"));
    assert_eq!(input_label(&m.session.track(b).unwrap_or_else(|| panic!("t")).mixer.input), "In 5-6");
    let dir = scratch("plan");
    let plan = m.plan_takes(&dir, 8);
    assert_eq!(plan.len(), 2);
    assert_eq!((plan[0].inputs.clone(), plan[1].inputs.clone()), (vec![2], vec![4, 5]));
    assert!(plan[0].path.ends_with("Vox_take01.wav"));
    assert_eq!(m.plan_takes(&dir, 4)[1].inputs, vec![0, 1], "wrapped to the device's channels");
    m.disarm_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.plan_takes(&dir, 8).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_take_is_placed_at_the_record_start() {
    let (mut m, a, _) = session();
    let dir = scratch("place");
    let p = dir.join("Vox_take01.wav");
    write_take(&p, 24_000, 1);
    let info = m.place_take(a, 96_000, &p).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((info.number, info.start, info.length, info.playlist), (1, 96_000, 24_000, 0));
    let c = &m.session.track(a).unwrap_or_else(|| panic!("t")).clips()[0];
    assert_eq!((c.start, c.length, c.name.as_str()), (96_000, 24_000, "Vox take 01"));
    // A take that doesn't overlap shares the playlist.
    let p2 = dir.join("Vox_take02.wav");
    write_take(&p2, 1_000, 1);
    let i2 = m.place_take(a, 0, &p2).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((i2.number, i2.playlist), (2, 0));
    assert_eq!(m.session.track(a).map(|t| t.clips().len()), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn takes_over_the_same_range_are_numbered_and_stacked_newest_on_top() {
    let (mut m, a, b) = session();
    let dir = scratch("stack");
    let mut infos = Vec::new();
    for n in 1..=3 {
        let p = dir.join(format!("Vox_take{n:02}.wav"));
        write_take(&p, 12_000, 1);
        infos.push(m.place_take(a, 48_000, &p).unwrap_or_else(|e| panic!("{e}")));
    }
    assert_eq!(infos.iter().map(|i| (i.number, i.playlist)).collect::<Vec<_>>(), vec![(1, 0), (2, 1), (3, 2)]);
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    assert_eq!((t.playlists.len(), t.active_playlist), (3, 2));
    assert_eq!(t.clips().len(), 1);
    assert_eq!(t.clips()[0].name, "Vox take 03");
    assert_eq!(t.playlists[0].clips[0].name, "Vox take 01", "older takes stay on their playlists");
    // Numbering is per track.
    let p = dir.join("Gtr_take01.wav");
    write_take(&p, 12_000, 2);
    assert_eq!(m.place_take(b, 0, &p).unwrap_or_else(|e| panic!("{e}")).number, 1);
    // Planned file names continue the numbering.
    m.arm_track(a, Some(1)).unwrap_or_else(|e| panic!("{e}"));
    std::fs::remove_file(dir.join("Vox_take03.wav")).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.plan_takes(&dir, 8)[0].path.ends_with("Vox_take04.wav"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stacking_keeps_the_clips_the_new_take_does_not_cover() {
    let (mut m, a, _) = session();
    let dir = scratch("keep");
    let (p1, p2, p3) = (dir.join("a.wav"), dir.join("b.wav"), dir.join("c.wav"));
    write_take(&p1, 1_000, 1);
    write_take(&p2, 1_000, 1);
    write_take(&p3, 1_000, 1);
    m.place_take(a, 0, &p1).unwrap_or_else(|e| panic!("{e}"));
    m.place_take(a, 10_000, &p2).unwrap_or_else(|e| panic!("{e}"));
    m.place_take(a, 500, &p3).unwrap_or_else(|e| panic!("{e}"));
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    assert_eq!(t.active_playlist, 1);
    // The first clip (0..1000) is covered from 500 on: its first half stays.
    assert_eq!(t.clips().iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 500), (500, 1_000), (10_000, 1_000)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn punch_range_is_validated_and_gives_the_preroll_start() {
    let mut p = Punch::new(96_000);
    assert!(p.set(10, 10).is_err() && p.set(-1, 5).is_err() && p.set(20, 10).is_err());
    assert_eq!((p.active(), p.record_start()), (None, None), "off until switched on");
    p.set(480_000, 960_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.active(), None);
    p.on = true;
    assert_eq!(p.active(), Some(Range::new(480_000, 960_000)));
    assert_eq!(p.record_start(), Some(384_000), "2 s of pre-roll");
    p.set(48_000, 96_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.record_start(), Some(0), "pre-roll does not go before 0");
}

#[test]
fn a_take_is_clipped_to_the_punch_range() {
    let r = Some(Range::new(1_000, 2_000));
    assert_eq!(clip_in_punch(0, 5_000, None), Some((0, 0, 5_000)));
    assert_eq!(clip_in_punch(0, 5_000, r), Some((1_000, 1_000, 1_000)), "pre-roll and tail cut");
    assert_eq!(clip_in_punch(1_500, 200, r), Some((1_500, 0, 200)), "stopped inside the range");
    assert_eq!(clip_in_punch(1_500, 5_000, r), Some((1_500, 0, 500)), "started inside the range");
    assert_eq!(clip_in_punch(0, 1_000, r), None, "stopped before the range");
    assert_eq!(clip_in_punch(2_000, 100, r), None, "started after it");
}

#[test]
fn a_punched_take_replaces_only_the_range_and_keeps_the_old_take_underneath() {
    let (mut m, a, _) = session();
    let dir = scratch("punch");
    let (p1, p2) = (dir.join("Vox_take01.wav"), dir.join("Vox_take02.wav"));
    write_take(&p1, 48_000, 1); // 1 s at 0
    write_take(&p2, 48_000, 1); // a take recorded from 0 s (pre-roll), punch 0.25..0.5 s
    m.place_take(a, 0, &p1).unwrap_or_else(|e| panic!("{e}"));
    let info = m.place_take_in(a, 0, &p2, Some(Range::new(12_000, 24_000))).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((info.start, info.length, info.number, info.playlist), (12_000, 12_000, 2, 1));
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    let c = t.clips();
    assert_eq!(c.len(), 3, "the old take's head and tail stay, the punch is the new take");
    assert_eq!(c.iter().map(|k| (k.start, k.length)).collect::<Vec<_>>(), vec![(0, 12_000), (12_000, 12_000), (24_000, 24_000)]);
    assert_eq!(c[1].name, "Vox take 02");
    assert_eq!(t.playlists[0].clips[0].length, 48_000, "the old take is intact underneath");
    // A take that misses the range places nothing.
    let p3 = dir.join("Vox_take03.wav");
    write_take(&p3, 100, 1);
    assert!(m.place_take_in(a, 0, &p3, Some(Range::new(12_000, 24_000))).is_err());
    assert_eq!(m.takes.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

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
fn a_take_over_part_of_a_clip_keeps_the_rest_of_that_clip() {
    let (mut m, a, _) = session();
    let dir = scratch("partial");
    let (back, t1, t2) = (dir.join("back.wav"), dir.join("t1.wav"), dir.join("t2.wav"));
    write_take(&back, 10_000, 1);
    write_take(&t1, 1_000, 1);
    write_take(&t2, 1_000, 1);
    m.place_take(a, 0, &back).unwrap_or_else(|e| panic!("{e}"));
    // Over the start of the backing: the rest of it stays, from where the take ends.
    m.place_take(a, 0, &t1).unwrap_or_else(|e| panic!("{e}"));
    let clips = m.session.track(a).unwrap_or_else(|| panic!("t")).clips().to_vec();
    assert_eq!(clips.iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 1_000), (1_000, 9_000)]);
    match &clips[1].content {
        ClipContent::Audio { offset, .. } => assert_eq!(*offset, 1_000, "the remainder plays the same audio it did"),
        other => panic!("{other:?}"),
    }
    // Inside the remainder: it is split in two around the take.
    m.place_take(a, 4_000, &t2).unwrap_or_else(|e| panic!("{e}"));
    let clips = m.session.track(a).unwrap_or_else(|| panic!("t")).clips().to_vec();
    assert_eq!(clips.iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 1_000), (1_000, 3_000), (4_000, 1_000), (5_000, 5_000)]);
    match &clips[3].content {
        ClipContent::Audio { offset, .. } => assert_eq!(*offset, 5_000),
        other => panic!("{other:?}"),
    }
    let ids: std::collections::HashSet<_> = clips.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), clips.len(), "every clip has its own id");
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
