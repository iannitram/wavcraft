//! E5 (#31): Repeat Last Command (`Shift+R` / `F3`) and Repeat Last Command… (`Ctrl+R` / `F2`).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use wavcraft_core::actions::{self, ActionId, Editor, RepeatDialog};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects;
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};
use wavcraft_core::store::Store;

#[path = "e5_repeat_last/effects_and_dialog.rs"]
mod effects_and_dialog;
#[path = "e5_repeat_last/shortcuts_and_basic.rs"]
mod shortcuts_and_basic;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("wavcraft-e5-test-{}-{name}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds a mono editor holding `samples` with crossfades disabled.
fn editor(samples: &[f32]) -> (TempDir, Editor) {
    let dir = TempDir::new("e5");
    let store = Store::create(&dir.0).unwrap();
    let block = store.append(samples).unwrap();
    let channel = Channel::from_pieces([Piece::whole(block).unwrap()]);
    let state = DocState::new(store.clone(), vec![channel], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
    let mut editor = Editor::new(History::new(state, u64::MAX));
    editor.crossfades = wavcraft_core::doc::edit::Crossfades::NONE;
    (dir, editor)
}

/// Reads all frames of channel 0 from `e`'s current document.
fn read(e: &Editor) -> Vec<f32> {
    let doc = e.history.current();
    let mut out = vec![0.0; doc.len_frames() as usize];
    doc.read(0, 0, &mut out).unwrap();
    out
}
