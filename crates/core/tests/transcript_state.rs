//! L1.3 (#1057): the transcript is part of a document state, so undo and redo carry it.
//! L3.3a (#1059): an edit that moves audio moves the words with it, as it moves the markers.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, SourceFormat};
use wavcraft_core::markers::Shift;
use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::transcript::{self, FakeEngine, SpeechEngine, Transcript, Word, transcribe};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-state-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn silent_doc(dir: &TempDir, frames: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let mut ch = Channel::new();
    ch.push_zeros(frames);
    DocState::new(s, vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
}

fn stereo_silent_doc(dir: &TempDir, frames: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2)
        .map(|_| {
            let mut ch = Channel::new();
            ch.push_zeros(frames);
            ch
        })
        .collect();
    DocState::new(s, chans, 48_000, SourceFormat::synthetic(48_000, 2)).unwrap()
}

/// The words of a state's transcript as (text, start, end); panics when it has none.
fn words_of(d: &DocState) -> Vec<(String, u64, u64)> {
    d.transcript().expect("the state has a transcript").words.iter().map(|w| (w.text.clone(), w.start, w.end)).collect()
}

fn w3(a: (&str, u64, u64), b: (&str, u64, u64), c: (&str, u64, u64)) -> Vec<(String, u64, u64)> {
    vec![(a.0.to_string(), a.1, a.2), (b.0.to_string(), b.1, b.2), (c.0.to_string(), c.1, c.2)]
}

fn three_words() -> Arc<Transcript> {
    let w = |t: &str, s, e| Word { text: t.to_string(), start: s, end: e };
    Arc::new(Transcript::new(48_000, vec![w("one", 0, 100), w("two", 200, 300), w("three", 400, 500)]))
}

#[test]
fn undo_of_transcribe_removes_the_transcript() {
    let dir = TempDir::new("undo");
    let mut h = History::new(silent_doc(&dir, 48_000), u64::MAX);
    assert!(h.current().transcript().is_none(), "a new document has no transcript");

    assert_eq!(h.push_transcript("Transcribe", three_words()), 0);
    assert_eq!(h.steps().len(), 2);
    assert_eq!(h.steps()[1].label(), "Transcribe");
    assert_eq!(h.steps()[1].made_bytes(), 0, "a transcript makes no audio");
    assert_eq!(h.current().transcript().map(|t| t.words.len()), Some(3));

    let undone = h.undo().unwrap();
    assert!(undone.transcript().is_none());
    assert!(h.current().transcript().is_none());

    let redone = h.redo().unwrap();
    assert_eq!(redone.transcript().map(|t| t.words.len()), Some(3));
    assert_eq!(redone.transcript().unwrap().words[2].text, "three");
}

#[test]
fn the_same_transcript_again_is_no_step() {
    let dir = TempDir::new("same");
    let mut h = History::new(silent_doc(&dir, 1_000), u64::MAX);
    let t = three_words();
    h.push_transcript("Transcribe", t.clone());
    h.push_transcript("Transcribe", Arc::new((*t).clone()));
    assert_eq!(h.steps().len(), 2, "an equal transcript records nothing");
}

#[test]
fn a_rate_change_moves_the_word_frames() {
    let dir = TempDir::new("rate");
    let mut d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    d.rescale_positions(48_000, 24_000);
    let t = d.transcript().unwrap();
    assert_eq!(t.sample_rate, 24_000);
    let frames: Vec<(u64, u64)> = t.words.iter().map(|w| (w.start, w.end)).collect();
    assert_eq!(frames, vec![(0, 50), (100, 150), (200, 250)]);
}

// Catches: a same-length edit (Silence) dropping or moving the words.
#[test]
fn a_same_length_edit_keeps_the_transcript() {
    let dir = TempDir::new("silence");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::silence(&d, 100..200, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(e.state.transcript().map(|t| (**t).clone()), Some((*three_words()).clone()));
}

// Catches: a delete still dropping the transcript, keeping a word the delete covers, or not
// moving later words earlier by the deleted length.
#[test]
fn a_delete_moves_later_words_and_drops_a_covered_one() {
    let dir = TempDir::new("delete");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::delete(&d, 0..150, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(words_of(&e.state), vec![("two".to_string(), 50, 150), ("three".to_string(), 250, 350)]);
}

// Catches: words that straddle a delete's edges being dropped instead of cut to what is left.
#[test]
fn a_delete_across_two_words_trims_both() {
    let dir = TempDir::new("straddle");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::delete(&d, 250..450, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(words_of(&e.state), w3(("one", 0, 100), ("two", 200, 250), ("three", 250, 300)));
}

// Catches: Insert Silence dropping the transcript, or not moving the word that starts at the
// insert point and the words after it.
#[test]
fn insert_silence_moves_the_words_at_and_after_the_insert() {
    let dir = TempDir::new("insert");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::insert_silence(&d, 200, 1_000, Crossfades::NONE).unwrap();
    assert_eq!(words_of(&e.state), w3(("one", 0, 100), ("two", 1_200, 1_300), ("three", 1_400, 1_500)));
}

// Catches: a crop (every channel) dropping the transcript, or keeping words outside the kept range.
#[test]
fn a_crop_keeps_only_the_words_inside_it() {
    let dir = TempDir::new("crop");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::crop(&d, 150..450, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(words_of(&e.state), vec![("two".to_string(), 50, 150), ("three".to_string(), 250, 300)]);
}

// Catches: a paste that lengthens the file (every channel) dropping the transcript or not moving
// later words by the clip's length.
#[test]
fn a_paste_moves_the_later_words() {
    let dir = TempDir::new("paste");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let clip = edit::copy(&d, 0..100, ChannelMask::ALL).unwrap();
    let e = edit::paste(&d, PasteAt::Insert(200), &clip, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(words_of(&e.state), w3(("one", 0, 100), ("two", 300, 400), ("three", 500, 600)));
}

// Catches: a delete on one channel of two (which keeps the length) moving or dropping the words.
#[test]
fn a_delete_on_one_channel_keeps_the_transcript() {
    let dir = TempDir::new("one-channel");
    let d = stereo_silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::delete(&d, 0..150, ChannelMask::only(0), Crossfades::NONE).unwrap();
    assert_eq!(e.state.len_frames(), 48_000);
    assert_eq!(words_of(&e.state), w3(("one", 0, 100), ("two", 200, 300), ("three", 400, 500)));
}

// Catches: an edit inventing an empty transcript for a document that had none.
#[test]
fn a_document_without_a_transcript_stays_without_one() {
    let dir = TempDir::new("none");
    let d = silent_doc(&dir, 48_000);
    let e = edit::delete(&d, 0..150, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert!(e.state.transcript().is_none());
}

// Catches: the moved transcript losing its sample rate or version.
#[test]
fn the_moved_transcript_keeps_its_rate_and_version() {
    let dir = TempDir::new("rate-version");
    let d = silent_doc(&dir, 48_000).with_transcript(Some(three_words()));
    let e = edit::delete(&d, 0..150, ChannelMask::ALL, Crossfades::NONE).unwrap();
    let t = e.state.transcript().unwrap();
    assert_eq!(t.sample_rate, 48_000);
    assert_eq!(t.version, transcript::VERSION);
}

// Catches: undo not restoring the original word frames after a delete moved them.
#[test]
fn undo_after_a_delete_restores_the_original_words() {
    let dir = TempDir::new("undo-delete");
    let mut h = History::new(silent_doc(&dir, 48_000), u64::MAX);
    h.push_transcript("Transcribe", three_words());
    let e = edit::delete(h.current(), 0..150, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    assert_eq!(words_of(h.current()), vec![("two".to_string(), 50, 150), ("three".to_string(), 250, 350)]);
    let undone = h.undo().unwrap();
    assert_eq!(words_of(&undone), w3(("one", 0, 100), ("two", 200, 300), ("three", 400, 500)));
}

// L1.19 (#1656): a transcription run survives edits made while it runs. Each step stores the
// Shift its edit applied (`Step::shift`), and `History::shifts_since` walks the stored shifts of
// the steps after a remembered one, so a scan started earlier can be folded up to now.

/// A transcript with three words at 10_000, 30_000 and 50_000 frames.
fn scanned_words() -> Transcript {
    let w = |t: &str, s, e| Word { text: t.to_string(), start: s, end: e };
    Transcript::new(48_000, vec![w("one", 10_000, 12_000), w("two", 30_000, 32_000), w("three", 50_000, 52_000)])
}

// Catches: a delete made after the scan began not being recorded as a shift, or the scan not
// folding it (later words move earlier by the deleted length; the first word stays put).
#[test]
fn a_delete_after_the_scan_started_shifts_the_scanned_words() {
    let dir = TempDir::new("shifts-delete");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let t = scanned_words();

    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);

    let shifts = h.shifts_since(start).expect("the scan start is still in the history");
    assert_eq!(shifts, vec![Shift::Delete(20_000..25_000)]);
    assert_eq!(h.steps().last().and_then(|s| s.shift()), Some(&Shift::Delete(20_000..25_000)), "the step stores the shift it applied");

    let expected = Transcript::new(
        48_000,
        vec![
            Word { text: "one".to_string(), start: 10_000, end: 12_000 },
            Word { text: "two".to_string(), start: 25_000, end: 27_000 },
            Word { text: "three".to_string(), start: 45_000, end: 47_000 },
        ],
    );
    assert_eq!(transcript::fold_shifts(&t, &shifts), expected, "the later words moved down by the 5_000 deleted frames");
}

// Catches: an edit that keeps the length (an effect on a range) storing a shift it should not.
#[test]
fn an_edit_that_does_not_move_time_stores_no_shift() {
    let dir = TempDir::new("shifts-none");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let e = edit::silence(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    assert_eq!(h.shifts_since(start), Some(vec![]), "a same-length edit stores no shift");
    assert_eq!(h.steps().last().and_then(|s| s.shift()), None, "the step has no shift");
}

// Catches: `shifts_since` guessing a shift for a step that is no longer in the history (a redo
// branch the next edit truncated) instead of saying so.
#[test]
fn shifts_since_an_unknown_step_is_none() {
    let dir = TempDir::new("shifts-unknown");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let dropped = h.current_id();
    assert_eq!(h.shifts_since(start), Some(vec![Shift::Delete(20_000..25_000)]), "a known step answers, so None below is a real answer");
    h.undo();
    let e = edit::silence(h.current(), 0..1_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    assert_eq!(h.shifts_since(dropped), None, "the redo branch holding that step is gone");
}

// Catches: `shifts_since` listing shifts out of order, or a fold not matching a one-at-a-time
// walk with `moved_by`.
#[test]
fn two_edits_fold_in_order() {
    let dir = TempDir::new("shifts-order");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let t = scanned_words();

    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let e = edit::insert_silence(h.current(), 40_000, 1_000, Crossfades::NONE).unwrap();
    h.push_edit(e);

    let shifts = h.shifts_since(start).expect("the scan start is still in the history");
    assert_eq!(shifts, vec![Shift::Delete(20_000..25_000), Shift::Insert { at: 40_000, len: 1_000 }]);
    let one_by_one = t.moved_by(&shifts[0]).moved_by(&shifts[1]);
    assert_eq!(transcript::fold_shifts(&t, &shifts), one_by_one);
}

/// An engine that panics the way a broken model backend can.
struct Panicking;

impl SpeechEngine for Panicking {
    fn window(&mut self, _index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        panic!("the model blew up");
    }
}

// Catches: a `SpeechEngine::window` panic unwinding through `transcribe` instead of coming back
// as an error, and the caller's document being left unusable.
#[test]
fn a_panicking_engine_is_an_error_not_an_unwind() {
    let dir = TempDir::new("panic-engine");
    let doc = silent_doc(&dir, 96_000);
    let err = transcribe(&doc, &mut Panicking, &AtomicBool::new(false), &mut |_| {}).expect_err("the panic is an error");
    assert!(err.to_string().contains("the speech engine failed"), "got: {err}");

    let t = transcribe(&doc, &mut FakeEngine, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    assert!(t.check().is_ok());
    assert_eq!(t.words.len(), 1, "the document is still usable after the failed run");
}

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
