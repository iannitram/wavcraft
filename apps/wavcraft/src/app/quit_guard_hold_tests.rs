//! What waits while a close saves and while the close it sends is on its way, seen through whole
//! frames (`logic`, then `ui`), and each kind of result on its own.

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Sender, channel};

use egui::{Rect, ViewportCommand, vec2};

use super::super::transcript_land::tests::in_child;
use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::Token;
use super::tests::{click, frame};

/// One frame as the window runs it. Whether the close was held, and whether another was sent.
fn whole_frame(app: &mut WaveApp, close: bool) -> (bool, bool) {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
    let mut input = egui::RawInput { screen_rect, ..Default::default() };
    if close {
        input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    }
    let mut output = ctx.run_ui(input, |ui| {
        <WaveApp as eframe::App>::logic(app, &ui.ctx().clone(), &mut frame);
        <WaveApp as eframe::App>::ui(app, ui, &mut frame);
    });
    output.textures_delta.clear();
    let sent = |want: &ViewportCommand| output.viewport_output.values().any(|v| v.commands.contains(want));
    (sent(&ViewportCommand::CancelClose), sent(&ViewportCommand::Close))
}

/// Run frames until the save's end sends the close, then deliver it. Whether it was held.
fn arrives(app: &mut WaveApp) -> bool {
    let started = Instant::now();
    while !whole_frame(app, false).1 {
        assert!(started.elapsed().as_secs() < 30, "no close was sent: {:?}", app.error);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    whole_frame(app, true).0
}

#[test]
fn a_result_that_comes_while_the_close_saves_does_not_ask_about_the_document_again() {
    for work in ["job", "copy"] {
        let scratch = Scratch::new("hold-result");
        let mut app = with_tone(&scratch);
        let ctx = app.ctx.clone();
        app.doc_path = scratch.0.join("out.wav");
        let mut answer: Option<Sender<Result<DocState, String>>> = None;
        let state = app.editor.as_ref().map(|e| e.history.current().as_ref().clone()).expect("a document");
        if work == "job" {
            app.start_test_job(1, &ctx).expect("a short job");
        } else {
            let (tx, result) = channel();
            app.making = Some(Making { what: "Copy to New", result, progress: Arc::new(AtomicU32::new(0)) });
            answer = Some(tx);
        }
        assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
        click(&mut app, "button.quit_drop");
        assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
        click(&mut app, "button.save");
        if let Some(tx) = answer {
            tx.send(Ok(state)).expect("sent");
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!arrives(&mut app), "{work}: the window goes");
        assert!(!app.confirm_close && app.docs.parked().is_empty() && scratch.0.join("out.wav").is_file(), "{work}");
    }
}

#[test]
fn a_take_does_not_open_between_two_prompts() {
    if in_child("app::quit_guard::hold_tests::a_take_does_not_open_between_two_prompts") {
        return;
    }
    let scratch = Scratch::new("hold-take");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
    until(&mut app, |a| a.rebuilding.is_none());
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let take = app.start_recording(app.rec.start_format(Some(2))).expect("a take");
    std::thread::sleep(std::time::Duration::from_millis(300));
    // As the time limit of a recording stops it.
    app.finish_recording(true, &ctx);
    click(&mut app, "button.dont_save");
    for close in [true, false] {
        whole_frame(&mut app, close);
        assert!(app.confirm_close && app.opening.is_none() && app.open_queue.contains(&take), "close={close}");
    }
    click(&mut app, "button.cancel");
    until(&mut app, |a| a.doc_path == take);
}

#[test]
fn each_result_that_changes_a_document_waits_for_the_close() {
    let scratch = Scratch::new("hold-each");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    let base = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let hold = |app: &mut WaveApp, on: bool| {
        app.quit.consent = if on { vec![Token::Serial(0)] } else { Vec::new() };
        app.quit.resent = on;
    };
    hold(&mut app, true);
    // Each worker below is gone, so its result is there to be taken.
    let (cancel, progress) = Default::default();
    app.inserting = Some(Inserting { path: PathBuf::new(), result: channel().1, cancel, progress, doc_id: app.doc_id });
    app.finish_inserting(&ctx);
    assert!(app.inserting.is_some(), "insert");
    hold(&mut app, false);
    app.finish_inserting(&ctx);
    assert!(app.inserting.is_none());
    hold(&mut app, true);
    let plan = RecPlan { mode: RecMode::Insert, target: Default::default(), cursor: 0, selection: 0..0 };
    app.integrating = Some(Integrating { result: channel().1, base: base.clone(), doc_id: app.doc_id, path: PathBuf::new(), plan });
    app.finish_integration(&ctx);
    assert!(app.integrating.is_some(), "take");
    hold(&mut app, false);
    app.finish_integration(&ctx);
    assert!(app.integrating.is_none());
    hold(&mut app, true);
    let (cancel, progress) = Default::default();
    app.opening = Some(Opening { path: PathBuf::new(), result: channel().1, cancel, progress, fresh: true, started: Instant::now() });
    app.finish_opening();
    assert!(app.opening.is_some(), "mixdown");
    hold(&mut app, false);
    app.finish_opening();
    assert!(app.opening.is_none());
    hold(&mut app, true);
    let (cancel, progress) = Default::default();
    app.appending = Some(Appending { to: AppendTo::New, paths: 1, result: channel().1, progress, cancel });
    app.finish_appending(&ctx);
    assert!(app.appending.is_some(), "append");
    hold(&mut app, false);
    app.finish_appending(&ctx);
    assert!(app.appending.is_none());

    // No way to ask these two whether their worker is done: give it time. One at a time, as a
    // match under way holds a transcript back by itself.
    hold(&mut app, true);
    transcribe(&mut app);
    for _ in 0..150 {
        app.poll_transcript();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.transcript_run.running(), "transcript");
    hold(&mut app, false);
    until(&mut app, |a| !a.transcript_run.running());
    hold(&mut app, true);
    app.matcher.start_run(base);
    for _ in 0..150 {
        app.finish_match(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.matcher.holds_work(), "match");
    hold(&mut app, false);
    until(&mut app, |a| !a.matcher.holds_work());
}
