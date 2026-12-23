//! L3.3 (#1614): deleting transcript words is one ordinary, undoable edit.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use wavcraft_core::cut_edges::Reach;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::transcript::{self, Transcript, Word, filler};

const RATE: u32 = 48_000;
const FRAMES: usize = 1_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-edit-test-{}-{name}", std::process::id()));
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

fn fixture(dir: &TempDir) -> (DocState, Vec<f32>) {
    let samples: Vec<f32> = (0..FRAMES).map(|i| i as f32 / FRAMES as f32).collect();
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let block = store.append(&samples).unwrap();
    let channel = Channel::from_pieces([Piece::whole(block).unwrap()]);
    let doc = DocState::new(store, vec![channel], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();
    let words = (0..10).map(|i| Word { text: format!("word{i}"), start: i * 100, end: i * 100 + 80 }).collect();
    (doc.with_transcript(Some(Arc::new(Transcript::new(RATE, words)))), samples)
}

fn samples(doc: &DocState) -> Vec<f32> {
    let mut out = vec![0.0; doc.len_frames() as usize];
    assert_eq!(doc.read(0, 0, &mut out).unwrap(), out.len());
    out
}

fn words(doc: &DocState) -> Vec<Word> {
    doc.transcript().unwrap().words.clone()
}

// Catches: word deletion choosing the wrong frame range or crossfades, or removing the wrong
// number of words compared with a hand-cut selection.
#[test]
fn deleting_a_sentence_equals_the_hand_cut() {
    let dir = TempDir::new("sentence");
    let (doc, _) = fixture(&dir);
    let crossfades = Crossfades::default();
    let range = doc.transcript().unwrap().range_of(3, 7);
    let expected = edit::delete(&doc, range, ChannelMask::ALL, crossfades).unwrap();
    let actual = transcript::delete_words(&doc, 3, 7, crossfades).unwrap();

    let expected_samples = samples(&expected.state);
    let actual_samples = samples(&actual.state);
    assert_eq!(
        actual_samples.iter().map(|sample| sample.to_bits()).collect::<Vec<_>>(),
        expected_samples.iter().map(|sample| sample.to_bits()).collect::<Vec<_>>()
    );
    assert_eq!(actual.state.transcript().unwrap().words.len(), doc.transcript().unwrap().words.len() - 5);
}

// Catches: deleting words taking more than one History step or undo failing to restore audio and
// transcript state.
#[test]
fn undo_restores_audio_and_transcript() {
    let dir = TempDir::new("undo");
    let (doc, original_samples) = fixture(&dir);
    let original_words = words(&doc);
    let mut history = History::new(doc, u64::MAX);
    let before = history.steps().len();
    let edit = transcript::delete_words(history.current(), 3, 7, Crossfades::NONE).unwrap();
    history.push_edit(edit);
    assert_eq!(history.steps().len(), before + 1);

    let undone = history.undo().unwrap();
    assert_eq!(samples(&undone), original_samples);
    assert_eq!(words(&undone), original_words);
}

// Catches: a length-preserving edit dropping or moving the transcript.
#[test]
fn a_same_length_edit_keeps_the_transcript() {
    let dir = TempDir::new("same-length");
    let (doc, _) = fixture(&dir);
    let original_words = words(&doc);
    let edited = edit::silence(&doc, 250..300, ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(words(&edited.state), original_words);
}

#[test]
fn quiet_snapped_filler_cut_moves_into_gap_while_raw_delete_words_is_exact() {
    let dir = TempDir::new("quiet-snap");
    // 1 second at 48 kHz:
    // - 0..4_800: quiet gap
    // - 4_800..10_320: filler "um" (nominal word ends at 9_600, with a 15 ms = 720 frame voiced tail bleeding to 10_320)
    // - 10_320..12_000: quiet gap between filler and next word
    // - 12_000..48_000: next word speech
    let frames = 48_000usize;
    let total_samples: Vec<f32> = (0..frames)
        .map(|i| {
            let voiced = (4_800..10_320).contains(&i) || i >= 12_000;
            if voiced { 0.4 * (std::f32::consts::TAU * 237.0 * i as f32 / RATE as f32).sin() } else { 0.0 }
        })
        .collect();
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let block = store.append(&total_samples).unwrap();
    let channel = Channel::from_pieces([Piece::whole(block).unwrap()]);
    let doc = DocState::new(store, vec![channel], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();
    let words_list = vec![Word { text: "um".into(), start: 4_800, end: 9_600 }, Word { text: "hello".into(), start: 12_000, end: 40_000 }];
    let doc = doc.with_transcript(Some(Arc::new(Transcript::new(RATE, words_list))));

    // Raw delete_words keeps bit-for-bit parity with edit::delete on range_of(0, 0).
    let range = doc.transcript().unwrap().range_of(0, 0);
    let expected_raw = edit::delete(&doc, range.clone(), ChannelMask::ALL, Crossfades::NONE).unwrap();
    let actual_raw = transcript::delete_words(&doc, 0, 0, Crossfades::NONE).unwrap();
    assert_eq!(
        samples(&actual_raw.state).iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        samples(&expected_raw.state).iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );

    // Reach::zero() on delete_ranges_quiet also matches raw range_of bit-for-bit.
    let zero_quiet = transcript::delete_ranges_quiet(&doc, &[range], &Reach::zero(), Crossfades::NONE, "Delete").unwrap();
    assert_eq!(
        samples(&zero_quiet.state).iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        samples(&expected_raw.state).iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );

    // Raw cut leaves the 15 ms voiced tail (non-zero discontinuity at splice frame 4_800).
    let raw_out = samples(&actual_raw.state);
    assert!(raw_out[4_800].abs() > 0.1, "raw cut should leave voiced tail at splice: {}", raw_out[4_800]);

    // Quiet-snapped cut (delete_words_quiet and delete_fillers) moves the right splice into the
    // quiet gap 10_320..12_000 (within 20 ms reach = 960 frames of 9_600 -> reaches 10_560),
    // joining silence-to-silence with zero click.
    let quiet_out = samples(&transcript::delete_words_quiet(&doc, 0, 0, Crossfades::NONE).unwrap().state);
    assert!(quiet_out[4_800].abs() < 1e-4, "quiet-snapped splice should land in silence, got {}", quiet_out[4_800]);
    assert!(quiet_out[4_800..5_520].iter().all(|s| s.abs() < 1e-4), "expected silent gap across splice region");
    assert!((quiet_out[4_800] - quiet_out[4_799]).abs() < 1e-4);

    let filler_idx = filler::fillers(doc.transcript().unwrap(), &filler::DEFAULT_FILLERS);
    assert_eq!(filler_idx, vec![0]);
    let filler_edit = transcript::delete_fillers(&doc, &filler_idx, Crossfades::NONE, "Remove Fillers").unwrap();
    assert_eq!(samples(&filler_edit.state), quiet_out);
    assert_eq!(filler_edit.state.transcript().unwrap().words.len(), 1);
    assert_eq!(filler_edit.state.transcript().unwrap().words[0].text, "hello");
}

#[test]
fn finder_removal_merges_overlapping_fillers_and_a_touching_pause_and_snaps_like_fillers_remove() {
    let dir = TempDir::new("finder-merge");
    // 1 s at 48 kHz: voiced 4_800..10_320 (two fillers) and from 12_000 (speech), quiet between.
    let total_samples: Vec<f32> = (0..48_000usize)
        .map(|i| if (4_800..10_320).contains(&i) || i >= 12_000 { 0.4 * (std::f32::consts::TAU * 237.0 * i as f32 / RATE as f32).sin() } else { 0.0 })
        .collect();
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let block = store.append(&total_samples).unwrap();
    let doc = DocState::new(store, vec![Channel::from_pieces([Piece::whole(block).unwrap()])], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();
    let words = vec![
        Word { text: "um".into(), start: 4_800, end: 9_600 },
        Word { text: "uh".into(), start: 9_000, end: 10_000 },
        Word { text: "hello".into(), start: 12_000, end: 40_000 },
    ];
    let doc = doc.with_transcript(Some(Arc::new(Transcript::new(RATE, words))));
    let pause = 10_000..12_000;

    // Catches: raw word ranges sent to delete_ranges, which refuses the overlapping fillers.
    assert!(transcript::delete_ranges(&doc, &[4_800..9_600, 9_000..10_000, pause.clone()], Crossfades::NONE, "Remove Fillers").is_err());
    let both = transcript::delete_fillers_and_ranges(&doc, &[0, 1], &[pause], Crossfades::NONE, "Remove Fillers").unwrap();
    let union =
        transcript::delete_ranges_quiet(&doc, std::slice::from_ref(&(4_800..12_000)), &Reach::at_rate(RATE), Crossfades::NONE, "Remove Fillers")
            .unwrap();
    assert_eq!(samples(&both.state), samples(&union.state));
    assert_eq!(both.state.transcript().unwrap().words.len(), 1);

    // Filler rows alone cut exactly what FILLERS remove (delete_fillers) cuts, snapped edges included.
    let fillers_only = transcript::delete_fillers_and_ranges(&doc, &[1, 0], &[], Crossfades::NONE, "Remove Fillers").unwrap();
    let fillers_remove = transcript::delete_fillers(&doc, &[0, 1], Crossfades::NONE, "Remove Fillers").unwrap();
    assert_eq!(samples(&fillers_only.state), samples(&fillers_remove.state));
}
