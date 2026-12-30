//! #990: the autosave journal carries each undo step's markers, so crash recovery gives every step
//! back with the markers it had (a marker-only step is not an identical copy of the one before).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use wavcraft_core::autosave::{JOURNAL_FILE, RecoverError, Snapshot, recover, seal, unseal, write_journal};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::{History, Markers};

const RATE: u32 = 48_000;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory scoped to this process and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-990-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Default store options for autosave recovery tests.
fn opts() -> StoreOptions {
    StoreOptions { pack_bytes: 1 << 20, cache_bytes: 64 << 20, keep: true, ..StoreOptions::default() }
}

/// A stereo document of 4,000 frames with no markers.
fn doc(s: &Store) -> DocState {
    let chans: Vec<Channel> = (0..2)
        .map(|c| {
            let v: Vec<f32> = (0..4_000).map(|i| ((i * 31 + c * 7) % 1_000) as f32 / 1_000.0 - 0.5).collect();
            Channel::from_pieces([Piece::whole(s.append(&v).unwrap()).unwrap()])
        })
        .collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, 2)).unwrap()
}

/// Step 0 has no markers; step 1 "Add Marker" has three (one named with quotes, spaces, a percent
/// sign and a non-ASCII letter); step 2 "Delete Marker" removes the one with the highest id, so its
/// next id (3) is higher than its highest id plus one (2).
fn history(s: &Store) -> History {
    let mut h = History::new(doc(s), u64::MAX);
    let m = Markers::new()
        .with_added(100..100, Some("intro \"A\" %1 caf\u{e9}"))
        .and_then(|m| m.with_added(500..900, Some("verse")))
        .and_then(|m| m.with_added(3_000..3_000, Some("end")))
        .unwrap();
    h.push_markers("Add Marker", Arc::new(m.clone()));
    let ids: Vec<u64> = m.iter().map(|k| k.id).collect();
    assert_eq!(ids, [0, 1, 2]);
    h.push_markers("Delete Marker", Arc::new(m.without(&[2]).unwrap()));
    h
}

type Shown = Vec<(u64, String, u64, u64)>;

/// Flatten markers into comparable `(id, name, start, end)` tuples.
fn shown(m: &Markers) -> Shown {
    m.iter().map(|k| (k.id, k.name.clone(), k.start, k.end)).collect()
}

/// The id the next added marker would get: a marker added at a free spot, then read back.
fn next_id(m: &Markers) -> u64 {
    m.with_added(3_500..3_600, Some("probe")).unwrap().iter().find(|k| k.name == "probe").unwrap().id
}

/// Write the journal of a crashed run and return its folder.
fn crash(root: &std::path::Path, build: impl Fn(&Store) -> History) -> (PathBuf, Vec<(String, Shown, u64)>) {
    let s = Store::create_session(Some(root), opts()).unwrap();
    let h = build(&s);
    let want = h.steps().iter().map(|st| (st.label().to_string(), shown(st.state().markers()), next_id(st.state().markers()))).collect();
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let dir = s.dir().to_path_buf();
    drop(h);
    drop(s);
    (dir, want)
}

/// The journal's text with `edit` applied to its body lines, sealed again so its checksum holds.
fn rewrite_journal(dir: &std::path::Path, edit: impl Fn(Vec<String>) -> Vec<String>) -> (String, String) {
    let path = dir.join(JOURNAL_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    let body = unseal(&text).unwrap();
    let lines = edit(body.lines().map(str::to_string).collect());
    let new = seal(&format!("{}\n", lines.join("\n")));
    std::fs::write(&path, &new).unwrap();
    (body.to_string(), new)
}

#[test]
fn each_step_recovers_with_the_same_markers_id_name_start_and_end() {
    let t = TempDir::new("markers");
    let (dir, want) = crash(&t.0, history);
    let rec = recover(&dir, opts()).unwrap();
    assert_eq!(rec.steps.len(), 3);
    let got: Vec<_> = rec.steps.iter().map(|(label, st)| (label.clone(), shown(st.markers()))).collect();
    let want_shown: Vec<_> = want.iter().map(|(label, m, _)| (label.clone(), m.clone())).collect();
    assert_eq!(got, want_shown, "every step comes back with its own markers");
    assert_eq!(got[0].1.len(), 0, "the step before any marker has none");
    assert_eq!(got[1].1.len(), 3);
    assert_eq!(got[2].1.len(), 2, "the step after Delete Marker has two");
}

#[path = "990_autosave_markers/cases.rs"]
mod cases;
