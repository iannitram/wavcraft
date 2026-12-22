//! L1.6 (#1057): the transcription runner over a speech engine, with the fake engine.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};
use wavcraft_core::transcript::windows::plan;
use wavcraft_core::transcript::{FakeEngine, SpeechEngine, Word, transcribe};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-run-test-{}-{name}", std::process::id()));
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

/// `secs` of stereo silence at 48 kHz (zero-block pieces: nothing is written to disk).
fn silent_doc(dir: &TempDir, secs: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2)
        .map(|_| {
            let mut c = Channel::new();
            c.push_zeros(secs * 48_000);
            c
        })
        .collect();
    DocState::new(s, chans, 48_000, SourceFormat::synthetic(48_000, 2)).unwrap()
}

/// `secs` of stereo 1 kHz tone at 48 kHz: not silence, so the runner never skips it.
fn loud_doc(dir: &TempDir, secs: u64) -> DocState {
    let rate = 48_000u32;
    let data: Vec<f32> =
        (0..secs * u64::from(rate)).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / f64::from(rate)).sin()) as f32).collect();
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2).map(|_| Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, rate, SourceFormat::synthetic(rate, 2)).unwrap()
}

#[test]
fn fake_words_land_at_window_offsets() {
    let dir = TempDir::new("offsets");
    // Not silence (silence is skipped). No pause, so the windows are 0..30 s, 29..59 s, 58..65 s:
    // each starts 1 s before the last ended, and the fake word is 1.0 s into its window.
    let doc = loud_doc(&dir, 65);
    let t = transcribe(&doc, &mut FakeEngine, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    assert_eq!(t.sample_rate, 48_000);
    let got: Vec<(&str, u64, u64)> = t.words.iter().map(|w| (w.text.as_str(), w.start, w.end)).collect();
    assert_eq!(got, vec![("w0", 48_000, 72_000), ("w1", 1_440_000, 1_464_000), ("w2", 2_832_000, 2_856_000)]);
    assert!(t.check().is_ok());
}

/// Sets `cancel` while it handles the first window, as the Cancel button would mid-run.
struct CancelsAfterOne<'a> {
    cancel: &'a AtomicBool,
    calls: &'a AtomicUsize,
}

impl SpeechEngine for CancelsAfterOne<'_> {
    fn window(&mut self, index: usize, samples: &[f32]) -> io::Result<Vec<Word>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
        FakeEngine.window(index, samples)
    }
}

// guard: already true - existing test kept
#[test]
fn cancel_stops_before_the_next_window() {
    let dir = TempDir::new("cancel");
    let doc = loud_doc(&dir, 65);
    let (cancel, calls) = (AtomicBool::new(false), AtomicUsize::new(0));
    let mut engine = CancelsAfterOne { cancel: &cancel, calls: &calls };
    let got = transcribe(&doc, &mut engine, &cancel, &mut |_| {}).unwrap();
    assert_eq!(got, None);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "no window after the cancel");

    // Cancelled before it starts: no window at all.
    let calls = AtomicUsize::new(0);
    let cancel = AtomicBool::new(true);
    let mut engine = CancelsAfterOne { cancel: &cancel, calls: &calls };
    assert_eq!(transcribe(&doc, &mut engine, &cancel, &mut |_| {}).unwrap(), None);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

// guard: already true - existing test kept
#[test]
fn progress_reaches_one() {
    let dir = TempDir::new("progress");
    let doc = silent_doc(&dir, 65);
    let mut seen = Vec::new();
    transcribe(&doc, &mut FakeEngine, &AtomicBool::new(false), &mut |p| seen.push(p)).unwrap().unwrap();
    assert_eq!(seen.last().copied(), Some(1.0));
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "never goes back: {seen:?}");
    assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)));
}

/// Returns words out of order, overlapping, empty and past the window, as a real model can.
struct Messy;

impl SpeechEngine for Messy {
    fn window(&mut self, _index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        let w = |t: &str, s, e| Word { text: t.to_string(), start: s, end: e };
        Ok(vec![w(" b ", 20_000, 30_000), w("a", 10_000, 21_000), w("", 40_000, 41_000), w("c", 25_000, 26_000), w("late", 470_000, 9_000_000)])
    }
}

// guard: already true - existing test kept
#[test]
fn engine_words_are_cleaned_into_a_valid_transcript() {
    let dir = TempDir::new("messy");
    let doc = loud_doc(&dir, 10);
    let t = transcribe(&doc, &mut Messy, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    assert!(t.check().is_ok());
    let got: Vec<(&str, u64, u64)> = t.words.iter().map(|w| (w.text.as_str(), w.start, w.end)).collect();
    // Sorted by start, trimmed, empty text dropped, an overlap starts at the previous end, and a
    // word past the end of the 10 s document is dropped.
    assert_eq!(got, vec![("a", 30_000, 63_000), ("b", 63_000, 90_000)]);
}

struct Fails;

impl SpeechEngine for Fails {
    fn window(&mut self, _index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        Err(io::Error::other("model broke"))
    }
}

// guard: already true - existing test kept
#[test]
fn an_engine_error_is_returned() {
    let dir = TempDir::new("fails");
    let doc = loud_doc(&dir, 5);
    let err = transcribe(&doc, &mut Fails, &AtomicBool::new(false), &mut |_| {}).unwrap_err();
    assert!(err.to_string().contains("model broke"));
}

/// `secs` of a 1 kHz tone at 16 kHz mono, with the frame ranges in `silent` set to true digital
/// silence. At 16 kHz the planner's own frames are the document's, so nothing is rounded.
fn tone_doc(dir: &TempDir, secs: u64, silent: &[std::ops::Range<u64>]) -> DocState {
    let rate = 16_000u32;
    let frames = secs * u64::from(rate);
    let mut data: Vec<f32> = (0..frames).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / f64::from(rate)).sin()) as f32).collect();
    for r in silent {
        data[r.start as usize..r.end as usize].fill(0.0);
    }
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let ch = Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    DocState::new(s, vec![ch], rate, SourceFormat::synthetic(rate, 1)).unwrap()
}

/// Returns the seam word in both windows of a pause-aligned run: the whole word in the first, and
/// the same word seen from the start of the overlapping second.
struct SeamEngine;

impl SpeechEngine for SeamEngine {
    fn window(&mut self, index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        Ok(match index {
            0 => vec![Word { text: "seam".to_string(), start: 420_000, end: 428_000 }],
            1 => vec![Word { text: "seam".to_string(), start: 4_000, end: 12_000 }],
            _ => Vec::new(),
        })
    }
}

#[test]
#[allow(clippy::single_range_in_vec_init)]
fn a_word_straddling_thirty_seconds_is_emitted_once_whole() {
    let dir = TempDir::new("seam-word");
    let s = 16_000u64;
    // A 45 s document with one pause at 26-27 s: the plan makes windows 0..27 s and 26..45 s, which
    // overlap over the 1 s at 26-27 s. The word sits inside that overlap, so both windows report it,
    // and after dedupe it appears once with its full times (26.25 s to 26.75 s).
    let doc = tone_doc(&dir, 45, &[26 * s..27 * s]);
    let t = transcribe(&doc, &mut SeamEngine, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    let got: Vec<(&str, u64, u64)> = t.words.iter().map(|w| (w.text.as_str(), w.start, w.end)).collect();
    assert_eq!(got, vec![("seam", 420_000, 428_000)]);
    assert!(t.check().is_ok());
}

/// Counts its calls and returns a hallucinated word each time, as a real model can over silence.
struct Hallucinates<'a> {
    calls: &'a AtomicUsize,
}

impl SpeechEngine for Hallucinates<'_> {
    fn window(&mut self, index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(vec![Word { text: format!("h{index}"), start: 0, end: 16_000 }])
    }
}

#[test]
fn a_sixty_second_silent_span_never_reaches_the_engine() {
    let dir = TempDir::new("silence-gate");
    let doc = silent_doc(&dir, 60);
    let calls = AtomicUsize::new(0);
    let mut engine = Hallucinates { calls: &calls };
    let t = transcribe(&doc, &mut engine, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0, "a fully silent document never reaches the engine");
    assert!(t.words.is_empty(), "no hallucinated words: {:?}", t.words);
    assert!(t.check().is_ok());
}

/// Records, for each window it is handed, the end of its tone (the index after its last audible
/// sample; padding to 30 s or not makes no difference) and returns one marker word 1.25 s into it;
/// the marker's mapped start reveals the window's start.
#[derive(Default)]
struct WindowRecorder {
    tone_ends: Vec<u64>,
}

impl SpeechEngine for WindowRecorder {
    fn window(&mut self, index: usize, samples: &[f32]) -> io::Result<Vec<Word>> {
        self.tone_ends.push(samples.iter().rposition(|x| x.abs() > 1e-3).map_or(0, |i| i as u64 + 1));
        Ok(vec![Word { text: format!("m{index}"), start: 20_000, end: 21_000 }])
    }
}

#[test]
fn windows_end_on_a_pause_when_one_lies_in_range() {
    let dir = TempDir::new("pause-ends");
    let s = 16_000u64;
    let pauses = [26 * s..27 * s, 51 * s..52 * s];
    let doc = tone_doc(&dir, 70, &pauses);
    let expected = plan(&pauses, 70 * s);
    assert_eq!(&expected[..2], &[0..27 * s, 26 * s..52 * s], "the plan this test follows");
    let mut engine = WindowRecorder::default();
    let t = transcribe(&doc, &mut engine, &AtomicBool::new(false), &mut |_| {}).unwrap().unwrap();
    assert!(engine.tone_ends.len() >= 2, "the first two windows reach the engine: {:?}", engine.tone_ends);
    assert!(t.words.len() >= 2 && t.words[0].text == "m0" && t.words[1].text == "m1", "{:?}", t.words);
    // A pause detector finds the pause's edges only to within its frame size, so allow 50 ms.
    let near = |got: u64, want: u64| got.abs_diff(want) <= 800;
    // Each window starts where the plan says (the marker is 20_000 samples in) ...
    assert!(near(t.words[0].start - 20_000, expected[0].start), "{:?}", t.words);
    assert!(near(t.words[1].start - 20_000, expected[1].start), "{:?}", t.words);
    // ... and ends in its pause: the tone stops at the pause's start, not at a hard 30 s cut.
    assert!(near(engine.tone_ends[0], 26 * s - expected[0].start), "{:?}", engine.tone_ends);
    assert!(near(engine.tone_ends[1], 51 * s - expected[1].start), "{:?}", engine.tone_ends);
}

/// Sets `cancel` while it handles the first window of a non-silent document, as the Cancel button
/// would mid-run.
struct ToneCancelsAfterOne<'a> {
    cancel: &'a AtomicBool,
    calls: &'a AtomicUsize,
}

impl SpeechEngine for ToneCancelsAfterOne<'_> {
    fn window(&mut self, _index: usize, _samples: &[f32]) -> io::Result<Vec<Word>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
        Ok(Vec::new())
    }
}

// guard: already true - the runner checks cancel before every window, and this document is never
// skipped as silence
#[test]
fn a_cancel_still_stops_before_the_next_window() {
    let dir = TempDir::new("cancel-pause");
    let doc = tone_doc(&dir, 65, &[]);
    let (cancel, calls) = (AtomicBool::new(false), AtomicUsize::new(0));
    let mut engine = ToneCancelsAfterOne { cancel: &cancel, calls: &calls };
    assert_eq!(transcribe(&doc, &mut engine, &cancel, &mut |_| {}).unwrap(), None);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "no window after the cancel");

    let calls = AtomicUsize::new(0);
    let cancel = AtomicBool::new(true);
    let mut engine = ToneCancelsAfterOne { cancel: &cancel, calls: &calls };
    assert_eq!(transcribe(&doc, &mut engine, &cancel, &mut |_| {}).unwrap(), None);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

// guard: already true - the runner already calls progress(1.0) once at the end
#[test]
#[allow(clippy::single_range_in_vec_init)]
fn progress_still_reaches_one_with_skipped_silence() {
    let dir = TempDir::new("progress-pause");
    let s = 16_000u64;
    let doc = tone_doc(&dir, 90, &[36 * s..54 * s]);
    let mut seen = Vec::new();
    transcribe(&doc, &mut FakeEngine, &AtomicBool::new(false), &mut |p| seen.push(p)).unwrap().unwrap();
    assert_eq!(seen.last().copied(), Some(1.0));
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "never goes back: {seen:?}");
    assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)));
}
