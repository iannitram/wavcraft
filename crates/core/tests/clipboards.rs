//! Roadmap A152 and A153: five internal clipboards, and the system clipboard's WAV files.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor, TABLE, by_name};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "clipboards/wav_and_offset.rs"]
mod wav_and_offset;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a clipboard test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-clipboards-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory when the test scope ends.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Opens a test store backed by `dir`.
fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Left k, right -k-1, scaled so every value is exact in 24 bits.
fn stereo(frames: usize) -> Vec<Vec<f32>> {
    let v = |k: usize| (k % 1000) as f32 / 1024.0;
    vec![(0..frames).map(v).collect(), (0..frames).map(|k| -v(k) - 1.0 / 1024.0).collect()]
}

/// Builds a synthetic document from channel sample vectors in `s`.
fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Creates an `Editor` with crossfades disabled over `data`.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let mut e = Editor::new(History::new(doc_from(&store(dir), data), u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

#[test]
fn a152_five_clipboards_hold_their_own_clips_and_survive_switching() {
    let t = TempDir::new("five");
    let data = stereo(5000);
    let mut e = editor(&t.0, &data);
    assert_eq!(e.current_clipboard, 0);
    // Copy a different length into each clipboard.
    for n in 0..5 {
        e.run([ActionId::Clipboard1, ActionId::Clipboard2, ActionId::Clipboard3, ActionId::Clipboard4, ActionId::Clipboard5][n], 0..0).unwrap();
        assert_eq!(e.current_clipboard, n);
        assert!(e.clipboard().is_none(), "clipboard {} starts empty", n + 1);
        let len = 100 * (n as u64 + 1);
        e.run(ActionId::Copy, 0..len).unwrap();
    }
    // Back to each: still there. Paste uses the current one.
    for n in 0..5 {
        let id = by_name(&format!("edit.clipboard.{}", n + 1)).unwrap().id;
        let out = e.run(id, 0..0).unwrap();
        assert!(!out.doc_changed);
        assert_eq!(e.clipboard().map(|c| c.len_frames()), Some(100 * (n as u64 + 1)));
    }
    e.run(ActionId::Clipboard3, 0..0).unwrap();
    let before = e.history.current().len_frames();
    let out = e.run(ActionId::Paste, 10..10).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.current().len_frames(), before + 300);
    // Cut goes to the current clipboard only.
    e.run(ActionId::Clipboard5, 0..0).unwrap();
    e.run(ActionId::Cut, 0..50).unwrap();
    assert_eq!(e.clipboard().map(|c| c.len_frames()), Some(50));
    e.run(ActionId::Clipboard3, 0..0).unwrap();
    assert_eq!(e.clipboard().map(|c| c.len_frames()), Some(300));
}

#[test]
fn a152_the_actions_are_in_the_table_with_ctrl_1_to_5() {
    for n in 1..=5 {
        let a = by_name(&format!("edit.clipboard.{n}")).unwrap();
        let keymap = wavcraft_core::shortcuts::Keymap::new();
        let chords = keymap.chords(wavcraft_core::shortcuts::Command::Action(a.id));
        assert_eq!(chords.map(|k| k.text(false)).collect::<Vec<_>>(), [format!("Ctrl+{n}")]);
    }
    assert_eq!(TABLE.iter().filter(|a| a.name.starts_with("edit.clipboard.")).count(), 5);
}
