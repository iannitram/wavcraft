//! Switching or adding a document never cancels a running Match Loudness.

use std::time::{Duration, Instant};

use super::super::*;

#[test]
fn switching_and_new_documents_wait_for_match_loudness() {
    let dir = std::env::temp_dir().join(format!("wavcraft-switch-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.new_audio_file(8000, 1, 16, &ctx).expect("a first file");
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let id = app.doc_id;

    app.matcher.start_run(state);
    let why = "Wait for Match Loudness to finish, or cancel it";
    assert_eq!(app.switch_doc(0), Err(why.to_string()));
    assert_eq!(app.new_audio_file(8000, 1, 16, &ctx), Err(why.to_string()));
    let other = newdoc::empty(&app.new_doc_options(), 8000, 1, SampleFormat::Int16).expect("a state");
    let (tx, rx) = channel();
    let _ = tx.send(Ok(other));
    app.making = Some(Making { what: "Copy to New", result: rx, progress: Arc::default() });
    app.finish_making(&ctx);
    assert!(app.making.is_some() && app.doc_id == id && app.matcher.animating(), "the new document waits");

    let started = Instant::now();
    while app.matcher.animating() {
        app.finish_match(&ctx);
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
    app.finish_making(&ctx);
    assert!(app.making.is_none() && app.doc_id != id, "then it arrives");
    app.switch_doc(0).expect("and documents switch again");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
