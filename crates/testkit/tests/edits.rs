//! Task 04 acceptance tests on kit files: test 1 on `ramp`, 9b and 9c (one-channel Delete and Cut
//! on `lr-different`), and test 10, the long test (`#[ignore]`: run it explicitly, in release,
//! through the build gate, with the 3-hour kit file present).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "edits/channels_and_long.rs"]
mod channels_and_long;
#[path = "edits/ramp.rs"]
mod ramp;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_testkit::{KitOptions, write_kit};

const NONE: Crossfades = Crossfades::NONE;

/// The kit, written once per run into the temp folder.
fn kit() -> &'static Path {
    static KIT: OnceLock<PathBuf> = OnceLock::new();
    KIT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("wavcraft-edit-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_kit(&dir, &KitOptions::default()).unwrap();
        dir
    })
}

/// Returns the per-process temporary session folder path for edit tests.
fn sessions() -> PathBuf {
    std::env::temp_dir().join(format!("wavcraft-edit-sessions-{}", std::process::id()))
}

/// Opens `path` using the edit test session root.
fn load(path: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// Reads every channel of `doc` into raw `f32::to_bits` vectors.
fn content(doc: &DocState) -> Vec<Vec<u32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v.iter().map(|x| x.to_bits()).collect()
        })
        .collect()
}
