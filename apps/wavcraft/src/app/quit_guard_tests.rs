//! Closing the window while work runs is held and asked about once; the unsaved prompts still come.

use egui::{Event, Key, Rect, vec2};

use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, at, texts, with_tone};
use super::super::*;

/// One frame of the window's `ui` only (no worker is polled): whether the close was held, and the
/// texts drawn.
fn frame(app: &mut WaveApp, close: bool, events: Vec<Event>) -> (bool, Vec<(String, Rect, Color32)>) {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
    let mut input = egui::RawInput { screen_rect, events, ..Default::default() };
    if close {
        input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    }
    let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(app, ui, &mut frame));
    output.textures_delta.clear();
    let held = output.viewport_output.values().flat_map(|v| v.commands.iter()).any(|c| matches!(c, egui::ViewportCommand::CancelClose));
    (held, texts(&output.shapes))
}

fn click(app: &mut WaveApp, key: &str) {
    frame(app, false, Vec::new());
    let pos = at(&frame(app, false, Vec::new()).1, &tr(key)).center();
    let press = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [Event::PointerMoved(pos), press(true), press(false)] {
        frame(app, false, vec![event]);
    }
}

fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
}

/// A window on a saved tone: nothing unsaved.
fn saved(scratch: &Scratch) -> WaveApp {
    let mut app = with_tone(scratch);
    let ctx = app.ctx.clone();
    app.save(&ctx, false, Some(scratch.0.join("tone.wav")), false).expect("a save");
    until(&mut app, |a| a.saving.is_none());
    assert!(!app.any_unsaved());
    app
}

#[test]
fn escape_and_enter_never_quit_and_the_button_drops_the_work() {
    let scratch = Scratch::new("quit-drop");
    let mut app = saved(&scratch);
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0, "held");
    let drawn = frame(&mut app, false, vec![key(Key::Enter)]).1;
    assert!(drawn.iter().any(|(t, ..)| *t == tr_args("quit.running", &["Transcribe"])), "{drawn:?}");
    assert!(app.quit_asking && app.transcript_run.running());
    frame(&mut app, false, vec![key(Key::Escape)]);
    assert!(!app.quit_asking && !app.allow_close && app.transcript_run.running(), "Escape keeps working");

    assert!(frame(&mut app, true, Vec::new()).0);
    click(&mut app, "button.quit_drop");
    assert!(!app.quit_asking && !app.transcript_run.running());
    assert!(!frame(&mut app, true, Vec::new()).0, "and the window closes");
}

#[test]
fn the_question_goes_when_the_work_ends_and_unsaved_is_then_asked() {
    let scratch = Scratch::new("quit-ends");
    let mut app = saved(&scratch);
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0);
    until(&mut app, |a| !a.transcript_run.running());
    assert!(!app.quit_asking && !app.allow_close);
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close, "the transcript is unsaved");
}

#[test]
fn work_is_asked_before_unsaved_changes_and_only_once() {
    let scratch = Scratch::new("quit-unsaved");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.start_test_job(5_000, &ctx).expect("a job");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking && !app.confirm_close);
    click(&mut app, "button.quit_drop");
    assert!(app.running.is_none());
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && !app.quit_asking);

    // Work started under the unsaved prompt is asked about before the document goes.
    app.start_test_job(5_000, &ctx).expect("another job");
    click(&mut app, "button.dont_save");
    assert!(app.editor.is_some() && app.running.is_some(), "nothing removed yet");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
    click(&mut app, "button.dont_save");
    assert!(app.editor.is_none());
    assert!(!frame(&mut app, true, Vec::new()).0);
}

#[test]
fn a_save_being_written_is_waited_for() {
    let scratch = Scratch::new("quit-save");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    let path = scratch.0.join("out.wav");
    app.save(&ctx, false, Some(path.clone()), false).expect("a save");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    let drawn = frame(&mut app, false, Vec::new()).1;
    assert!(drawn.iter().any(|(t, ..)| *t == tr("quit.writing")), "{drawn:?}");
    assert!(!drawn.iter().any(|(t, ..)| *t == tr("button.quit_drop")));
    until(&mut app, |a| a.saving.is_none());
    assert!(!app.quit_asking && path.is_file());
    assert!(!frame(&mut app, true, Vec::new()).0);
}

#[test]
fn each_kind_of_work_is_named() {
    let scratch = Scratch::new("quit-names");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    app.start_append(false, vec![scratch.0.join("tone.wav")], &ctx).expect("an append");
    app.insert_file(scratch.0.join("tone.wav"), &ctx).expect("an insert");
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    app.matcher.start_run(state);
    let names = app.quit_work().droppable;
    for key in ["work.episode_check", "work.open_append", "work.insert_audio", "work.match_loudness"] {
        assert!(names.contains(&tr(key)), "{key}: {names:?}");
    }
    app.drop_work();
    assert!(!app.quit_has_work());
}

#[test]
fn a_save_from_the_quit_prompt_goes_on_to_ask_about_newer_work() {
    let scratch = Scratch::new("quit-save-then");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.save(&ctx, false, Some(scratch.0.join("out.wav")), true).expect("the prompt's Save");
    transcribe(&mut app);
    while app.saving.is_some() {
        app.finish_saving(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(app.error, None, "the close goes on instead of being refused");
}
