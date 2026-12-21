//! Edge-case tests for `History::shifts_since` across undo, squash, and restore.

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::markers::Shift;

use super::{TempDir, silent_doc};

// Catches: `shifts_since` walking past the cursor after an undo (the undone steps are not yet
// part of the current state), or answering for a step the cursor has moved back past with an
// empty list (or a slice panic) instead of `None`: a scan that started on an undone step cannot be
// folded forward.
#[test]
fn shifts_since_stops_at_the_cursor_after_an_undo() {
    let dir = TempDir::new("shifts-undo");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let open = h.current_id();
    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let after_delete = h.current_id();
    let e = edit::insert_silence(h.current(), 40_000, 1_000, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let after_insert = h.current_id();

    h.undo();
    assert_eq!(h.current_id(), after_delete);
    assert_eq!(h.shifts_since(open), Some(vec![Shift::Delete(20_000..25_000)]), "the undone insert is not folded");
    assert_eq!(h.shifts_since(after_delete), Some(vec![]), "the current step has nothing after it");
    assert_eq!(h.shifts_since(after_insert), None, "that step lies after the cursor");

    h.redo();
    assert_eq!(h.shifts_since(open), Some(vec![Shift::Delete(20_000..25_000), Shift::Insert { at: 40_000, len: 1_000 }]));
    assert_eq!(h.shifts_since(after_insert), Some(vec![]));
}

// Catches (#1794 review): a step that moved audio without recording a shift (a plain `push`, a
// restored journal) read as "moved nothing", so a scan would be folded into the wrong frames.
#[test]
fn shifts_since_is_none_across_a_step_whose_shift_is_unknown() {
    let dir = TempDir::new("shifts-opaque");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let cut = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    let pushed = edit::delete(&cut.state, 0..1_000, ChannelMask::ALL, Crossfades::NONE).unwrap().state;
    h.push_edit(cut);
    assert_eq!(h.shifts_since(start), Some(vec![Shift::Delete(20_000..25_000)]), "known so far");
    h.push("a plain push", pushed);
    assert_eq!(h.shifts_since(start), None, "the push may have moved audio and says nothing about it");
    // Squashing the run into one step keeps it unknown, although it holds a recorded shift too.
    let other = TempDir::new("shifts-opaque-squash");
    let mut squashed = History::new(silent_doc(&other, 100_000), u64::MAX);
    let open = squashed.current_id();
    let cut = edit::delete(squashed.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    let pushed = edit::delete(&cut.state, 0..1_000, ChannelMask::ALL, Crossfades::NONE).unwrap().state;
    squashed.push_edit(cut);
    squashed.push("a plain push", pushed);
    assert!(squashed.squash_since(0, "script").is_some());
    assert_eq!(squashed.shifts_since(open), None, "a squash that holds an unknown step is unknown");

    // A restored history knows no shift for any step after its first.
    let (one, two) = (TempDir::new("shifts-opaque-open"), TempDir::new("shifts-opaque-delete"));
    let steps = vec![("Open".to_string(), silent_doc(&one, 100_000)), ("Delete".to_string(), silent_doc(&two, 95_000))];
    let restored = History::restore(steps, 1, u64::MAX).unwrap();
    assert_eq!(restored.shifts_since(restored.steps()[0].id()), None);
    assert_eq!(restored.shifts_since(restored.current_id()), Some(vec![]), "nothing lies after the current step");
}
