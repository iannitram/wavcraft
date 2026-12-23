//! Tests for transcript preservation across single-channel edits, metadata, and engine panics.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::transcript::{self, FakeEngine, SpeechEngine, Word, transcribe};

use super::{TempDir, silent_doc, stereo_silent_doc, three_words, w3, words_of};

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

/// An engine that panics the way a broken model backend can.
struct Panicking;

impl SpeechEngine for Panicking {
    /// Panics unconditionally to simulate a failing speech backend.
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
