//! Task 07, first part: the action table and the Editor that runs it, without a window.
//! Numbers in the test names refer to task 07's acceptance tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "actions/basic_edits.rs"]
mod basic_edits;
#[path = "actions/channels_and_select.rs"]
mod channels_and_select;
#[path = "actions/insert_file.rs"]
mod insert_file;
#[path = "actions/markers_edits.rs"]
mod markers_edits;
#[path = "actions/markers_manage.rs"]
mod markers_manage;
#[path = "actions/navigation_and_repeat.rs"]
mod navigation_and_repeat;
#[path = "actions/zero_crossings.rs"]
mod zero_crossings;
#[path = "actions/zoom_and_tooltips.rs"]
mod zoom_and_tooltips;

pub(crate) const RATE: u32 = 48_000;

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Create a clean scratch folder for `name`.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-actions-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the scratch folder when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Create a block store in `dir` with default pack sizing.
pub(crate) fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Two channels of distinct, exact values: left k, right -k-1.
pub(crate) fn stereo(frames: usize) -> Vec<Vec<f32>> {
    vec![(0..frames).map(|k| k as f32).collect(), (0..frames).map(|k| -(k as f32) - 1.0).collect()]
}

/// Build a synthetic `DocState` backed by `s` holding `data`.
pub(crate) fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read every channel of `doc` into sample vectors.
pub(crate) fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// An editor on `data` with crossfades off, so contents can be checked exactly.
pub(crate) fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = store(dir);
    let mut e = Editor::new(History::new(doc_from(&s, data), u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Current sample contents of `e`'s active history state.
pub(crate) fn now(e: &Editor) -> Vec<Vec<f32>> {
    content(e.history.current())
}

/// Marker `(start, end)` frame pairs on `e`'s current document.
pub(crate) fn markers(e: &Editor) -> Vec<(u64, u64)> {
    e.history.current().markers().iter().map(|m| (m.start, m.end)).collect()
}

/// Markers at 100, 300..400, 450, 700..900 and 950 in a 1000-frame file.
pub(crate) fn marked(dir: &Path) -> Editor {
    let mut e = editor(dir, &stereo(1000));
    for r in [100..100, 300..400, 450..450, 700..900, 950..950] {
        e.run(ActionId::MarkerAdd, r).unwrap();
    }
    e
}
