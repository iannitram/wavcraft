//! M1.5 tests: the Podcast step bar (`STEP`, `STEPTOOL`, and drawn step buttons).

use super::super::*;
use super::draw::drawn_text;
use super::{Scratch, a_podcast_window_with_a_selection, a_window, ask, field, finish};

#[test]
fn the_step_bar_moves_between_the_four_steps() {
    let scratch = Scratch::new("step-bar");
    let mut app = a_window(&scratch);
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");

    let moved = ask(&mut app, "STEP clean");
    assert!(!moved.starts_with("ERR"), "STEP clean: {moved}");
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "step"), "clean", "STATE contains step=clean after STEP clean: {state}");

    let banana = ask(&mut app, "STEP banana");
    assert!(banana.starts_with("ERR"), "STEP banana answers ERR: {banana}");
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "step"), "clean", "STEP banana leaves the step at clean: {state}");

    assert!(ask(&mut app, "FACE studio").starts_with("OK"), "FACE studio: the window must be in studio");
    let studio = ask(&mut app, "STEP clean");
    assert!(studio.starts_with("ERR"), "STEP in studio answers ERR: {studio}");

    let fresh = Scratch::new("step-bar-new-session");
    let mut fresh_app = a_window(&fresh);
    assert!(ask(&mut fresh_app, "FACE podcast").starts_with("OK"), "FACE podcast on the new window");
    let fresh_state = ask(&mut fresh_app, "STATE");
    assert_eq!(field(&fresh_state, "step"), "record", "a new podcast session starts at step=record: {fresh_state}");
}

#[test]
fn step_reaches_each_of_the_four_steps() {
    let scratch = Scratch::new("step-all-four");
    let mut app = a_window(&scratch);
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");
    for name in ["clean", "check", "publish", "record", "publish", "clean"] {
        let moved = ask(&mut app, &format!("STEP {name}"));
        assert!(!moved.starts_with("ERR"), "STEP {name}: {moved}");
        let state = ask(&mut app, "STATE");
        assert_eq!(field(&state, "step"), name, "STATE after STEP {name}: {state}");
    }
}

#[test]
fn steptool_runs_only_the_current_steps_tools() {
    let scratch = Scratch::new("steptool");
    let mut app = a_podcast_window_with_a_selection(&scratch);
    assert_eq!(field(&ask(&mut app, "STATE"), "step"), "record", "the window starts at step=record");

    let refused = ask(&mut app, "STEPTOOL edit.delete");
    assert!(refused.starts_with("ERR"), "STEPTOOL edit.delete at step=record answers ERR: {refused}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "1000", "a refused STEPTOOL leaves the document alone: {state}");

    assert!(!ask(&mut app, "STEP clean").starts_with("ERR"), "STEP clean");
    let ran = ask(&mut app, "STEPTOOL edit.delete");
    assert!(!ran.starts_with("ERR"), "STEPTOOL edit.delete at step=clean runs the tool: {ran}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "900", "STEPTOOL edit.delete deleted the 100 selected frames: {state}");

    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"), "SELECT 100 200");
    assert!(!ask(&mut app, "STEP check").starts_with("ERR"), "STEP check");
    let refused = ask(&mut app, "STEPTOOL edit.delete");
    assert!(refused.starts_with("ERR"), "STEPTOOL edit.delete at step=check answers ERR: {refused}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "900", "a refused STEPTOOL leaves the document alone: {state}");
    assert_eq!(field(&state, "step"), "check", "STATE shows step=check with a document open: {state}");
}

#[test]
fn podcast_draws_the_four_step_buttons() {
    let scratch = Scratch::new("step-bar-drawn");
    let mut app = a_window(&scratch);
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");
    let texts = drawn_text(&mut app);
    let labels = ["Record", "Clean", "Check", "Publish"];
    let rects: Vec<egui::Rect> = labels
        .iter()
        .map(|label| {
            texts
                .iter()
                .filter(|(t, _)| t == label)
                .map(|(_, r)| *r)
                .find(|r| texts.iter().any(|(t, o)| t == "Record" && (o.center().y - r.center().y).abs() < 4.0))
                .unwrap_or_else(|| panic!("podcast draws a {label} step button on the step bar's row; drawn: {texts:?}"))
        })
        .collect();
    for pair in rects.windows(2) {
        assert!(pair[0].center().x < pair[1].center().x, "the step buttons run Record, Clean, Check, Publish left to right: {rects:?}");
    }

    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let at = rects[1].center();
    let screen = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
    let presses = [
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
        vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
        vec![],
    ];
    for events in presses {
        <WaveApp as eframe::App>::logic(&mut app, &ctx, &mut frame);
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame)
        });
        output.textures_delta.clear();
    }
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "step"), "clean", "clicking the Clean step button moves the step: {state}");
}
