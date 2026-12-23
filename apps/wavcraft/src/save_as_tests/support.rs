//! A window without a screen for the Save As tests, and a crash to recover from.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::*;

/// A folder removed when the test ends.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    pub(super) fn new(name: &str) -> Scratch {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join(format!("wavcraft-save-as-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window whose session folders go in `sessions`.
pub(super) fn a_window(sessions: PathBuf) -> (WaveApp, egui::Context) {
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(sessions), false);
    app.settings_path = None;
    app.recent_path = None;
    (app, ctx)
}

/// Half a second of 16-bit mono.
pub(super) fn write_wav(path: &Path) {
    let samples: Vec<u8> = (0..4_000i32).flat_map(|i| ((i * 7919 % 20_001 - 10_000) as i16).to_le_bytes()).collect();
    let mut out = [&b"RIFF"[..], &(36 + samples.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes()].concat();
    out.extend_from_slice(&[1, 0, 1, 0]);
    out.extend_from_slice(&8_000u32.to_le_bytes());
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&[2, 0, 16, 0]);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    out.extend_from_slice(&samples);
    std::fs::write(path, out).unwrap();
}

/// Wait until `done`, for up to 30 seconds.
pub(super) fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Open `path` and wait for it.
pub(super) fn open_file(app: &mut WaveApp, ctx: &egui::Context, path: &Path) {
    app.open_as(path.to_path_buf(), None, ctx);
    wait("opening", || {
        app.finish_opening();
        app.opening.is_none()
    });
    assert!(app.editor.is_some());
}

/// File › Save, as Ctrl+S runs it (`to`: a Save As there, with `ty`).
pub(super) fn save(app: &mut WaveApp, ctx: &egui::Context, to: Option<&Path>, ty: Option<SampleType>) {
    app.save_with(ctx, to.is_some(), to.map(Path::to_path_buf), false, ty.or(app.save_type), ty.is_some()).unwrap();
    wait("saving", || {
        app.finish_saving(ctx);
        app.saving.is_none()
    });
    assert_eq!(app.error, None);
}

/// Change the document: delete its first 100 frames.
pub(super) fn edit(app: &mut WaveApp) {
    let editor = app.editor.as_mut().unwrap();
    let edit = wavcraft_core::doc::edit::delete(
        &editor.history.current().clone(),
        0..100,
        wavcraft_core::doc::edit::ChannelMask::ALL,
        wavcraft_core::doc::edit::Crossfades::NONE,
    );
    editor.history.push_edit(edit.unwrap());
}

/// One frame of Auto Save, and wait for the journal it wrote.
pub(super) fn autosave(app: &mut WaveApp, ctx: &egui::Context) {
    let unsaved = app.unsaved();
    app.recovery.configure(true, 1);
    app.recovery.track(app.editor.as_ref(), &app.doc_path, app.kept_type, unsaved, ctx);
    wait("the journal", || !app.recovery.stats().3);
}

/// Crash `app` and recover its open document in a new window: the session folder is copied as a
/// killed program leaves it.
pub(super) fn crash_and_recover(app: WaveApp, scratch: &Scratch) -> (WaveApp, egui::Context) {
    let from = app.editor.as_ref().unwrap().history.current().store().dir().to_path_buf();
    let sessions = scratch.0.join("after");
    let to = sessions.join(from.file_name().unwrap());
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(&from).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
    }
    drop(app);
    // Listed before the window opens: its own scan holds each session's lock for a moment.
    let offers = wavcraft_core::autosave::recoverable_sessions(&sessions);
    let (mut app, ctx) = a_window(sessions);
    app.recovery.offers = offers;
    assert_eq!(app.recovery.offers.len(), 1);
    app.recover_session(0, &ctx).unwrap();
    (app, ctx)
}

/// How the file at `path` stores its samples.
pub(super) fn sample_format(path: &Path) -> soundcraft_audio_io::SampleFormat {
    wavcraft_core::probe::probe(path).unwrap().sample_format
}
