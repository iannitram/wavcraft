//! A document unsaved late is still asked about, and the session only once per close.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use wavcraft_core::SampleFormat;
use wavcraft_core::doc::newdoc;
use wavcraft_core::i18n::tr;

use super::Answer;
use crate::app::WaveApp;

/// Whether a frame with a viewport `Close` event in its input held the close back.
fn close_is_held(app: &mut WaveApp) -> bool {
    let ctx = app.ctx.clone();
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    let mut output = ctx.run_ui(input, |ui| {
        app.close_prompt(ui.ctx());
        app.session_prompt(ui.ctx());
    });
    output.textures_delta.clear();
    output.viewport_output.values().flat_map(|v| v.commands.iter()).any(|c| matches!(c, egui::ViewportCommand::CancelClose))
}

/// A window on a changed session, with its prompt up, in a folder removed by [`done`].
fn asked(name: &str) -> (WaveApp, PathBuf) {
    let dir = std::env::temp_dir().join(format!("wavcraft-session-prompt-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.mtv.ensure_session();
    add_a_track(&mut app, "Extra");
    assert!(close_is_held(&mut app), "the session is asked about");
    (app, dir)
}

/// Run `step` while `busy` says the background job is under way.
fn wait(app: &mut WaveApp, busy: fn(&WaveApp) -> bool, step: fn(&mut WaveApp, &egui::Context)) {
    let ctx = app.ctx.clone();
    let started = Instant::now();
    while busy(app) {
        step(app, &ctx);
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn done(app: WaveApp, dir: PathBuf) {
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}

fn add_a_track(app: &mut WaveApp, name: &str) {
    app.mtv.mt.as_mut().expect("a session").add_track(Some(name), 2).expect("a track");
}

fn add_an_empty_document(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let state = newdoc::empty(&app.new_doc_options(), 44_100, 1, SampleFormat::Int16).expect("an empty document");
    app.add_document(state, &ctx);
}

/// A document edited behind the session prompt, the session answered Don't Save, and the close
/// that follows held by the document's prompt.
fn held_by_the_document(name: &str) -> (WaveApp, PathBuf) {
    let (mut app, dir) = asked(name);
    add_an_empty_document(&mut app);
    app.editor.as_mut().expect("a document").insert_silence(0, 100).expect("an edit behind the prompt");
    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Discard, &ctx);
    assert!(!app.allow_close && close_is_held(&mut app), "the document holds the close");
    assert!(app.confirm_close, "and is asked about");
    (app, dir)
}

/// One frame of the whole window with `events`; the texts it drew and where.
fn frame(app: &mut WaveApp, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0)));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| eframe::App::ui(app, ui, &mut frame));
    output.textures_delta.clear();
    let texts = output.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
        _ => None,
    });
    texts.collect()
}

/// Click the prompt's button labelled `key`.
fn click(app: &mut WaveApp, key: &str) {
    let _ = frame(app, Vec::new());
    let label = tr(key);
    let drawn = frame(app, Vec::new());
    let pos = drawn.iter().find(|(text, _)| *text == label).expect("the button").1;
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
        let _ = frame(app, vec![event]);
    }
}

#[test]
fn dont_save_for_the_document_does_not_ask_about_the_session_again() {
    let (mut app, dir) = held_by_the_document("once");
    click(&mut app, "button.dont_save");
    assert!(!close_is_held(&mut app) && app.mtv.replacing.is_none(), "both questions are answered");
    done(app, dir);
}

#[test]
fn saving_the_document_does_not_ask_about_the_session_again() {
    let (mut app, dir) = held_by_the_document("saved");
    app.confirm_close = false;
    let ctx = app.ctx.clone();
    app.save(&ctx, false, Some(dir.join("doc.wav")), true).expect("a save");
    wait(&mut app, |a| a.saving.is_some(), |a, ctx| a.finish_saving(ctx));
    assert!(!close_is_held(&mut app) && app.mtv.replacing.is_none(), "{:?}", app.error);
    done(app, dir);
}

#[test]
fn a_session_changed_behind_the_document_prompt_is_asked_about_again() {
    let (mut app, dir) = held_by_the_document("changed");
    add_a_track(&mut app, "Later");
    click(&mut app, "button.dont_save");
    assert!(close_is_held(&mut app) && app.mtv.replacing.is_some(), "the answer was not about this change");
    done(app, dir);
}

#[test]
fn a_close_called_off_at_the_document_prompt_asks_about_the_session_next_time() {
    let (mut app, dir) = held_by_the_document("called-off");
    click(&mut app, "button.cancel");
    assert!(close_is_held(&mut app) && app.confirm_close, "a new close asks about the document");
    click(&mut app, "button.dont_save");
    assert!(close_is_held(&mut app) && app.mtv.replacing.is_some(), "and then about the session");
    done(app, dir);
}

#[test]
fn an_append_that_finishes_after_the_answer_is_still_asked_about() {
    let (mut app, dir) = asked("append");
    add_an_empty_document(&mut app);
    app.editor.as_mut().expect("a document").insert_silence(0, 100).expect("something to append");
    let ctx = app.ctx.clone();
    let wav = dir.join("more.wav");
    app.save(&ctx, false, Some(wav.clone()), false).expect("a file to append");
    wait(&mut app, |a| a.saving.is_some(), |a, ctx| a.finish_saving(ctx));
    assert!(!app.any_unsaved(), "nothing is unsaved yet");

    app.start_append(false, vec![wav], &ctx).expect("an append");
    app.answer_session_prompt(Answer::Discard, &ctx);
    wait(&mut app, |a| a.appending.is_some(), |a, ctx| a.finish_appending(ctx));
    assert!(app.any_unsaved(), "the append is in the document: {:?}", app.error);
    assert!(close_is_held(&mut app) && app.confirm_close, "and is asked about");
    done(app, dir);
}
