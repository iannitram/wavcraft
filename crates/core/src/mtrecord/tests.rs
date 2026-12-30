//! Unit tests for multitrack recording arming, take placement, and stacking.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use soundcraft_model::{BitDepthSetting, TrackId};

use crate::multitrack::Multitrack;

use super::*;

mod punch;
mod recorder_io;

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

/// Creates and returns an isolated temporary directory for a test.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-rec-{}-{name}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
    d
}

/// Builds a two-track 48 kHz multitrack session for recording tests.
fn session() -> (Multitrack, TrackId, TrackId) {
    let mut m = Multitrack::new("Rec", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(Some("Vox"), 1).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(Some("Gtr"), 2).unwrap_or_else(|e| panic!("{e}"));
    (m, a, b)
}

/// Writes a deterministic take WAV file of the given length and channel count.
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
