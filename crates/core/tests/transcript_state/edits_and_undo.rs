//! Tests for transcript undo/redo, sample rate rescaling, and timeline edits.

use std::sync::Arc;

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::doc::history::History;

use super::{TempDir, silent_doc, three_words, w3, words_of};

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
