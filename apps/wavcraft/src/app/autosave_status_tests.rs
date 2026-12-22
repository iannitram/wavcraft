//! A journal that cannot be written is reported once and tried again.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use wavcraft_core::autosave::{JOURNAL_FILE, JOURNAL_TMP};

use super::super::*;

/// A folder removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One frame of Auto Save as `logic` runs it, repeated until the writer has nothing left.
fn frames(app: &mut WaveApp, ctx: &egui::Context) {
    let started = Instant::now();
    loop {
        app.recovery.track(app.editor.as_ref(), &app.doc_path, app.kept_type, true, ctx);
        app.report_autosave();
        if !app.recovery.stats().3 {
            // The frame that sees the outcome.
            app.recovery.track(app.editor.as_ref(), &app.doc_path, app.kept_type, true, ctx);
            app.report_autosave();
            if !app.recovery.stats().3 {
                return;
            }
        }
        assert!(started.elapsed() < Duration::from_secs(30), "the journal writer is stuck");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_failed_auto_save_is_shown_once_and_tried_again() {
    let dir = std::env::temp_dir().join(format!("wavcraft-autosave-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let scratch = Scratch(dir);
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    let store = wavcraft_core::store::Store::create_session(Some(&scratch.0.join("sessions")), app.store_options()).unwrap();
    let samples = store.append(&[0.25; 800]).unwrap();
    let channel = wavcraft_core::doc::Channel::from_pieces([wavcraft_core::doc::Piece::whole(samples).unwrap()]);
    let source = wavcraft_core::doc::SourceFormat::synthetic(8_000, 1);
    let state = DocState::new(store.clone(), vec![channel], 8_000, source).unwrap();
    app.editor = Some(Editor::new(History::new(state, u64::MAX)));
    // A folder where the temporary journal goes makes every write fail.
    let blocker = store.dir().join(JOURNAL_TMP);
    std::fs::create_dir(&blocker).unwrap();

    frames(&mut app, &ctx);
    assert_eq!(app.recovery.stats().2, 1, "one failed write");
    let shown = app.error.clone().expect("the failure is in the status line");
    assert!(shown.starts_with("Auto Save could not write"), "{shown}");
    app.error = None;
    frames(&mut app, &ctx);
    assert_eq!((app.error.clone(), app.recovery.stats().2), (None, 1), "not repeated, and not retried before its time");

    // The retry comes with no edit; it fails again, without a second message.
    app.recovery.retry_now();
    frames(&mut app, &ctx);
    assert_eq!((app.error.clone(), app.recovery.stats().2), (None, 2));

    std::fs::remove_dir(&blocker).unwrap();
    app.error = Some(shown);
    app.recovery.retry_now();
    frames(&mut app, &ctx);
    assert!(store.dir().join(JOURNAL_FILE).is_file(), "the retry wrote the journal");
    assert_eq!(app.error, None, "and the message is taken down");
}
