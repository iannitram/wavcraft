//! Background Episode Check run completion, loudness refresh, and cancellation tests.

use super::*;

/// Temporary directory removed on drop for check-panel test stores.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh uniquely named temporary directory.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-check-panel-test-{}-{name}", std::process::id()));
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

/// `seconds` of a quiet stereo 220 Hz tone, with 20 ms of full scale on the left from 3.0 s.
fn clipped_doc(dir: &TempDir, seconds: usize) -> Arc<DocState> {
    let n = seconds * RATE as usize;
    let tone: Vec<f32> = (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * 220.0 * i as f64 / f64::from(RATE)).sin()) as f32).collect();
    let mut left = tone.clone();
    left[144_000..144_960].fill(1.0);
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let channels =
        [left, tone].iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap()))).collect();
    Arc::new(DocState::new(store, channels, RATE, SourceFormat::synthetic(RATE, 2)).unwrap())
}

/// Poll `run` until completion or timeout.
fn wait(run: &mut CheckRun) {
    let until = Instant::now() + Duration::from_secs(120);
    while !run.poll() {
        assert!(Instant::now() < until, "the check did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_run_ends_with_the_report() {
    let dir = TempDir::new("report");
    let state = clipped_doc(&dir, 20);
    let mut run = CheckRun::default();
    run.start(state.clone(), &egui::Context::default());
    assert!(run.running());
    wait(&mut run);
    assert!(!run.running());
    assert_eq!(run.error(), None);
    let report = run.report().unwrap();
    let clips: Vec<_> = report.findings.iter().filter(|f| f.kind == Kind::Clipping).collect();
    assert_eq!(clips.len(), 1, "{clips:?}");
    assert_eq!((clips[0].start, clips[0].channel), (144_000, Some(0)));
    assert!(run.checked().is_some_and(|c| Arc::ptr_eq(&c.state, &state)));
    let checked = run.checked().unwrap();
    assert!(checked.loudness.integrated_lufs.is_finite());
    assert!(checked.loudness.true_peak_dbtp.is_finite());
}

#[test]
fn the_summary_loudness_refreshes_after_an_edit() {
    let (dir, other) = (TempDir::new("refresh"), TempDir::new("refresh-edited"));
    let (state, quieter) = (clipped_doc(&dir, 10), clipped_doc(&other, 5));
    let (mut run, ctx) = (CheckRun::default(), egui::Context::default());
    run.start(state.clone(), &ctx);
    wait(&mut run);
    let checked = run.checked().unwrap().loudness;
    assert_eq!(run.summary_loudness(&state, &ctx), Some(checked));
    // Catches: a summary that keeps the checked step's loudness after the document moved on.
    let until = Instant::now() + Duration::from_secs(60);
    while run.summary_loudness(&quieter, &ctx) == Some(checked) {
        assert!(Instant::now() < until, "the summary never re-measured the new step");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_cancelled_run_keeps_no_report() {
    let dir = TempDir::new("cancel");
    let state = clipped_doc(&dir, 20);
    let mut run = CheckRun::default();
    run.start(state, &egui::Context::default());
    run.cancel();
    assert!(!run.running());
    assert_eq!(run.progress(), 0.0);
    // Whatever the worker had done by then, its result never becomes the report.
    std::thread::sleep(Duration::from_millis(200));
    assert!(!run.poll());
    assert!(run.report().is_none());
    assert_eq!(run.error(), None);
}
