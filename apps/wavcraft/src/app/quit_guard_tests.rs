//! Closing the window while work runs is held and asked about once; the unsaved prompts still come.

use egui::{Event, Key, Rect, vec2};

use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, at, texts, with_tone};
use super::super::*;

/// One frame of the window's `ui` only (no worker is polled): whether the close was held, and the
/// texts drawn.
pub(super) fn frame(app: &mut WaveApp, close: bool, events: Vec<Event>) -> (bool, Vec<(String, Rect, Color32)>) {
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

pub(super) fn click(app: &mut WaveApp, key: &str) {
    frame(app, false, Vec::new());
    let drawn = frame(app, false, Vec::new()).1;
    // The menus and the status bar have a Save and a Cancel of their own: an unsaved prompt's
    // button is the one beside its Don't Save.
    let row = drawn.iter().find(|(t, ..)| *t == tr("button.dont_save")).map(|(_, r, _)| r.center().y);
    let beside = drawn.iter().find(|(t, r, _)| *t == tr(key) && row.is_some_and(|y| (r.center().y - y).abs() < 1.0));
    let pos = beside.map_or_else(|| at(&drawn, &tr(key)), |b| b.1).center();
    let press = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [Event::PointerMoved(pos), press(true), press(false)] {
        frame(app, false, vec![event]);
    }
}

/// Tab until the button `name` has the keyboard.
fn focus(app: &mut WaveApp, name: &str) {
    for _ in 0..400 {
        let pos = at(&frame(app, false, vec![key(Key::Tab)]).1, &tr(name)).center();
        frame(app, false, Vec::new());
        if app.ctx.memory(|m| m.focused()).and_then(|id| app.ctx.read_response(id)).is_some_and(|r| r.rect.contains(pos)) {
            return;
        }
    }
    panic!("Tab never reaches {name}");
}

pub(super) fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
}

/// A window on a saved tone: nothing unsaved.
pub(super) fn saved(scratch: &Scratch) -> WaveApp {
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
    assert!(app.quit.asking && app.transcript_run.running());
    focus(&mut app, "button.quit_drop");
    frame(&mut app, false, vec![key(Key::Enter)]);
    assert!(app.quit.asking && app.transcript_run.running(), "Enter on the focused button does nothing");
    frame(&mut app, false, vec![key(Key::Escape)]);
    assert!(!app.quit.asking && !app.allow_close && app.transcript_run.running(), "Escape keeps working");

    assert!(frame(&mut app, true, Vec::new()).0);
    click(&mut app, "button.quit_drop");
    assert!(!app.quit.asking && app.transcript_run.running(), "it runs on until the window goes");
    assert!(!frame(&mut app, true, Vec::new()).0, "and the window closes");
    assert!(!app.transcript_run.running());
}

#[test]
fn the_question_goes_when_the_work_ends_and_unsaved_is_then_asked() {
    let scratch = Scratch::new("quit-ends");
    let mut app = saved(&scratch);
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0);
    until(&mut app, |a| !a.transcript_run.running());
    assert!(!app.quit.asking && !app.allow_close);
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close, "the transcript is unsaved");
}

#[test]
fn work_is_asked_before_unsaved_changes_and_only_once() {
    let scratch = Scratch::new("quit-unsaved");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.start_test_job(5_000, &ctx).expect("a job");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking && !app.confirm_close);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && !app.quit.asking);

    // Work started under the unsaved prompt is asked about before the document goes.
    transcribe(&mut app);
    click(&mut app, "button.dont_save");
    assert!(app.editor.is_some() && app.transcript_run.running(), "nothing removed yet");
    assert_eq!(app.error, None, "the close goes on to the work question instead of being refused");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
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
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    let drawn = frame(&mut app, false, Vec::new()).1;
    assert!(drawn.iter().any(|(t, ..)| *t == tr("quit.writing")), "{drawn:?}");
    assert!(!drawn.iter().any(|(t, ..)| *t == tr("button.quit_drop")));
    until(&mut app, |a| a.saving.is_none());
    assert!(!app.quit.asking && path.is_file());
    assert!(!frame(&mut app, true, Vec::new()).0);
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
