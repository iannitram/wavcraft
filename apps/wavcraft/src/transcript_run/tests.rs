use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use wavcraft_core::DocState;
use wavcraft_core::doc::history::{History, StepId};
use wavcraft_core::doc::{Channel, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

use super::engine::run_real_from;
use super::{TranscriptRun, needs_model_download_in, unavailable_status};

const RATE: u32 = 48_000;

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("wavcraft-transcript-run-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn test_doc(dir: &TempDir, seconds: usize) -> (Arc<DocState>, StepId) {
    let n = seconds * RATE as usize;
    let tone: Vec<f32> = (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * 220.0 * i as f64 / f64::from(RATE)).sin()) as f32).collect();
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let channels = [tone.clone(), tone]
        .iter()
        .map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap())))
        .collect();
    let history = History::new(DocState::new(store, channels, RATE, SourceFormat::synthetic(RATE, 2)).unwrap(), 0);
    (history.current().clone(), history.current_id())
}

#[test]
fn a_run_with_fake_engine_ends_with_transcript() {
    let dir = TempDir::new("fake");
    let (state, start_step) = test_doc(&dir, 65);
    let mut run = TranscriptRun::default();
    run.start_with(state, 7, start_step, &egui::Context::default(), true);
    assert!(run.running());
    let until = Instant::now() + Duration::from_secs(60);
    let mut result = None;
    while result.is_none() {
        assert!(Instant::now() < until, "the transcription did not finish");
        result = run.poll();
        if result.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(!run.running());
    assert_eq!(run.error(), None);
    let (done_doc, done_step, transcript) = result.unwrap();
    assert_eq!(done_doc, 7);
    assert_eq!(done_step, start_step);
    assert_eq!(transcript.words.len(), 3);
    assert_eq!(transcript.words[0].start, 48_000);
    assert_eq!(transcript.words[0].end, 72_000);
}

#[test]
fn a_cancelled_run_returns_none() {
    let dir = TempDir::new("cancel");
    let (state, start_step) = test_doc(&dir, 65);
    let mut run = TranscriptRun::default();
    run.start_with(state, 7, start_step, &egui::Context::default(), true);
    run.cancel();
    assert!(!run.running());
    assert_eq!(run.progress(), 0.0);
    std::thread::sleep(Duration::from_millis(100));
    assert!(run.poll().is_none());
    assert_eq!(run.error(), None);
}

#[test]
fn a_run_without_model_files_returns_a_plain_error() {
    let dir = TempDir::new("missing-model");
    let empty = dir.0.join("empty-models");
    std::fs::create_dir_all(&empty).unwrap();
    let (state, _) = test_doc(&dir, 2);
    let err = run_real_from(&empty, &state, &AtomicBool::new(false), &mut |_| {}).unwrap_err();
    assert_eq!(err, unavailable_status(cfg!(feature = "whisper")));
}

#[test]
fn needs_model_download_reflects_feature_fake_flag_and_folder_contents() {
    let dir = TempDir::new("needs-download");
    let empty = dir.0.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(!needs_model_download_in(&empty, true));
    assert_eq!(needs_model_download_in(&empty, false), cfg!(feature = "whisper"));
}
