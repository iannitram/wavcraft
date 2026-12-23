//! M2.6 (#1676): measure Episode Map 3-hour stereo 48 kHz build and post-delete rebuild times.
//!
//! Run with:
//! `cargo test --release -p wavcraft-testkit --test m2_episode_map_bench -- --ignored --nocapture`

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use wavcraft_core::doc::edit::{Crossfades, delete};
use wavcraft_core::episode_map;
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::{ChannelMask, Document};
use wavcraft_testkit::{KitOptions, LONG, write_kit};

const COLS: usize = 1920;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wavcraft-m2-6-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "3-hour kit file benchmark (run with --release -- --ignored --nocapture)"]
fn episode_map_3h_build_and_rebuild_times() {
    let scratch = TempDir::new("bench");
    let kit_dir = scratch.0.join("kit");
    let sessions_dir = scratch.0.join("sessions");
    std::fs::create_dir_all(&kit_dir).expect("create kit dir");
    std::fs::create_dir_all(&sessions_dir).expect("create sessions dir");

    write_kit(&kit_dir, &KitOptions { long: true, ..KitOptions::default() }).expect("write 3h kit");
    let wav = kit_dir.join(LONG);
    let opts = OpenOptions { sessions_root: Some(sessions_dir), ..OpenOptions::default() };

    // The issue times the build from the start of opening the file until the columns return.
    let build_start = Instant::now();
    let state = open(&wav, &opts, &mut |_| {}, &AtomicBool::new(false)).expect("open 3h wav");
    let doc = Document::from_state(wav.clone(), state.clone()).expect("build peaks for 3h doc");
    let peaks = doc.waveform_columns(0, 0.0, doc.frames() as f64, COLS);
    let classes = episode_map::columns(&peaks);
    let build_ms = build_start.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(classes.len(), COLS);

    let mid = state.len_frames() / 2;
    let ten_s = u64::from(state.sample_rate()) * 10;
    let edit = delete(&state, mid..mid + ten_s, ChannelMask::ALL, Crossfades::NONE).expect("delete 10 s");

    let rebuild_start = Instant::now();
    let doc_after = doc.after_step(edit.state).expect("rebuild peaks after delete");
    let peaks_after = doc_after.waveform_columns(0, 0.0, doc_after.frames() as f64, COLS);
    let classes_after = episode_map::columns(&peaks_after);
    let rebuild_ms = rebuild_start.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(classes_after.len(), COLS);

    println!("M2.6 3h Episode Map (1920 cols): build_ms={build_ms:.2} rebuild_ms={rebuild_ms:.2}");
    assert!(build_ms < 2000.0, "build_ms={build_ms:.2} exceeded 2000 ms limit");
    assert!(rebuild_ms < 500.0, "rebuild_ms={rebuild_ms:.2} exceeded 500 ms limit");
}
