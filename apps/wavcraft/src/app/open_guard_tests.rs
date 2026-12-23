//! Opening a file while an effect runs: the effect's result is never lost.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::*;

/// A folder removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One second of a mono 16-bit 8 kHz WAV.
fn write_wav(path: &Path) {
    let mut b = [&b"RIFF"[..], &16_036u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
    b.extend_from_slice(&[&8_000u32.to_le_bytes()[..], &16_000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &16_000u32.to_le_bytes()].concat());
    b.resize(b.len() + 16_000, 0);
    std::fs::write(path, b).expect("a WAV file");
}

/// A window with `one.wav` open, and the path of a second file.
fn a_window(name: &str) -> (Scratch, WaveApp, egui::Context, PathBuf) {
    let dir = std::env::temp_dir().join(format!("wavcraft-open-guard-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let (one, two) = (dir.join("one.wav"), dir.join("two.wav"));
    write_wav(&one);
    write_wav(&two);
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.open(one, &ctx);
    finish(&mut app, &ctx);
    (Scratch(dir), app, ctx, two)
}

/// Frames until nothing is opening, running or queued.
fn finish(app: &mut WaveApp, ctx: &egui::Context) {
    let started = Instant::now();
    while app.opening.is_some() || app.running.is_some() || !app.open_queue.is_empty() {
        app.finish_opening();
        app.pump_open_queue(ctx);
        app.finish_job(ctx);
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The effect landed on the first document, which is parked beside the second.
fn both_are_there(app: &mut WaveApp) {
    assert!(app.doc_path.ends_with("two.wav"), "{:?}: {:?}", app.doc_path, app.error);
    app.switch_doc(0).expect("the first document");
    assert!(app.unsaved(), "the effect's undo step is on it");
}

#[test]
fn an_open_during_an_effect_is_refused_and_the_effect_finishes() {
    let (_scratch, mut app, ctx, two) = a_window("refused");
    app.start_test_job(200, &ctx).expect("a job");
    app.open(two.clone(), &ctx);
    assert!(app.opening.is_none() && app.running.is_some(), "the effect goes on");
    let why = app.error.clone().expect("a message");
    assert_eq!(why, "The file was not opened: wait for Test Job to finish, or cancel it");
    app.request_open(vec![two.clone()]);
    assert!(app.open_queue.is_empty() && !app.open_prompt, "nothing is left waiting");
    let path = two.display();
    for request in ["OPEN", "OPEN_PICK", "OPEN_MANY", "APPEND new"] {
        let answer = app.control_request(&format!("{request} {path}"), &ctx);
        assert!(answer.starts_with("ERR"), "{request}: {answer}");
    }
    finish(&mut app, &ctx);
    assert!(app.doc_path.ends_with("one.wav") && app.unsaved(), "the effect's result is in");
}

#[test]
fn an_open_already_under_way_waits_for_the_effect() {
    let (_scratch, mut app, ctx, two) = a_window("under-way");
    app.open(two, &ctx);
    app.start_test_job(300, &ctx).expect("a job");
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(100) {
        app.finish_opening();
        app.finish_job(&ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.doc_path.ends_with("one.wav") && app.running.is_some(), "the file waits");
    finish(&mut app, &ctx);
    both_are_there(&mut app);
}

#[test]
fn a_file_queued_behind_others_waits_for_the_effect() {
    let (_scratch, mut app, ctx, two) = a_window("queued");
    app.open_many(vec![two]);
    app.start_test_job(200, &ctx).expect("a job");
    app.pump_open_queue(&ctx);
    assert!(app.opening.is_none() && app.open_queue.len() == 1, "still queued, not dropped");
    finish(&mut app, &ctx);
    both_are_there(&mut app);
}

#[test]
fn an_open_during_an_insert_is_refused_and_the_insert_lands() {
    let (_scratch, mut app, ctx, two) = a_window("insert");
    app.insert_file(two.clone(), &ctx).expect("an insert");
    app.open(two, &ctx);
    assert!(app.opening.is_none() && app.inserting.is_some(), "the insert goes on");
    assert_eq!(app.error.as_deref(), Some("The file was not opened: wait for Insert Audio from File to finish"));
    let started = Instant::now();
    while app.inserting.is_some() {
        app.finish_inserting(&ctx);
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.doc_path.ends_with("one.wav") && app.unsaved(), "the inserted audio is in");
}

#[test]
fn dont_save_does_not_cancel_an_effect_started_under_the_prompt() {
    let (_scratch, mut app, ctx, two) = a_window("prompt");
    app.start_test_job(1, &ctx).expect("a first job");
    finish(&mut app, &ctx);
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(Duration::from_millis(2));
    }
    app.request_open(vec![two]);
    assert!(app.open_prompt, "unsaved edits are asked about");
    app.start_test_job(200, &ctx).expect("a second job");
    let why = app.answer_open_prompt("discard", &ctx).expect_err("refused");
    assert!(why.contains("wait for Test Job"), "{why}");
    assert!(app.running.is_some() && app.open_prompt && app.editor.is_some(), "nothing changed");
}
