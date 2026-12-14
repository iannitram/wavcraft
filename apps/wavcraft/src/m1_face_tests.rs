//! M1.3 tests: the face lives in the window's app state, loaded from the setting, and the `FACE`
//! control verb switches it, writes the setting and shows it in `STATE`.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "m1_face_tests.rs"] mod m1_face_tests;`

use super::*;
use wavcraft_core::{AudioBuffer, Document};

/// A folder for one test, removed when it ends. Declare it before the window.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m1-face-{}-{name}", std::process::id()));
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

/// The window as the program builds it, with its settings file and session folder in `scratch`.
fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = Some(scratch.0.join("settings.txt"));
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

fn finish(app: &mut WaveApp) {
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn switching_face_leaves_document_selection_and_history_unchanged() {
    let scratch = Scratch::new("switch");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();

    // A 1000-frame document, then a delete of frames 100 to 200.
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 1_000]] }).expect("a 1000 frame document").state;
    app.add_document(state, &ctx);
    finish(&mut app);
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"));
    assert!(ask(&mut app, "ACTION edit.delete").starts_with("OK"));
    finish(&mut app);

    let before = ask(&mut app, "STATE");
    let (cursor, steps, selection, frames) =
        (field(&before, "cursor"), field(&before, "steps"), field(&before, "selection"), field(&before, "frames"));
    assert!(!frames.is_empty() && !steps.is_empty(), "the delete left a state to compare: {before}");

    let switched = ask(&mut app, "FACE podcast");
    assert_eq!(switched, "OK face=podcast", "FACE podcast: {switched}");
    let podcast = ask(&mut app, "STATE");
    assert_eq!(field(&podcast, "face"), "podcast", "STATE shows the podcast face: {podcast}");
    let saved = std::fs::read_to_string(scratch.0.join("settings.txt")).expect("the settings file");
    assert!(saved.contains("face = podcast"), "switching writes the setting: {saved}");

    assert_eq!(ask(&mut app, "FACE studio"), "OK face=studio");
    let after = ask(&mut app, "STATE");
    assert_eq!(field(&after, "face"), "studio", "STATE shows the studio face again: {after}");
    assert_eq!(field(&after, "cursor"), cursor, "the history cursor is unchanged: {after}");
    assert_eq!(field(&after, "steps"), steps, "the history steps are unchanged: {after}");
    assert_eq!(field(&after, "selection"), selection, "the selection is unchanged: {after}");
    assert_eq!(field(&after, "frames"), frames, "the frame count is unchanged: {after}");
}

/// A podcast window with a 1000-frame document open and frames 100 to 200 selected.
fn a_podcast_window_with_a_selection(scratch: &Scratch) -> WaveApp {
    let mut app = a_window(scratch);
    let ctx = app.ctx.clone();
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 1_000]] }).expect("a 1000 frame document").state;
    app.add_document(state, &ctx);
    finish(&mut app);
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"), "SELECT 100 200");
    assert_eq!(field(&ask(&mut app, "STATE"), "frames"), "1000", "the document has 1000 frames");
    app
}

/// Draw one whole frame of the window, the way eframe does, and read back the text it drew.
fn drawn_text(app: &mut WaveApp) -> Vec<(String, egui::Rect)> {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let mut texts = Vec::new();
    // A window settles its size on the first frame and paints on the second, so run two.
    for _ in 0..2 {
        <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(app, ui, &mut frame));
        output.textures_delta.clear();
        texts.clear();
        for shape in &output.shapes {
            collect_text(&shape.shape, &mut texts);
        }
    }
    texts
}

fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::epaint::Shape::Text(text) => {
            out.push((text.galley.text().to_string(), egui::Rect::from_min_size(text.pos, text.galley.size())));
        }
        egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

/// M1.5: the Podcast step bar. `STEP <name>` moves the current step and `STATE` shows it as
/// `step=`; an unknown step name, `STEP` in Studio, and a tool of another step all answer `ERR`.
#[test]
fn the_step_bar_moves_between_the_four_steps() {
    // Catches: no step bar and no STEP or STEPTOOL verbs yet (both answer `ERR unknown request`),
    // and no step= field in STATE (the step fields below read empty).
    let scratch = Scratch::new("step-bar");
    let mut app = a_window(&scratch);
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");

    // In podcast, STEP clean moves the step bar, and STATE contains step=clean.
    let moved = ask(&mut app, "STEP clean");
    assert!(!moved.starts_with("ERR"), "STEP clean: {moved}");
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "step"), "clean", "STATE contains step=clean after STEP clean: {state}");

    // STEP banana answers ERR, and the step stays where it was.
    let banana = ask(&mut app, "STEP banana");
    assert!(banana.starts_with("ERR"), "STEP banana answers ERR: {banana}");
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "step"), "clean", "STEP banana leaves the step at clean: {state}");

    // In studio STEP answers ERR.
    assert!(ask(&mut app, "FACE studio").starts_with("OK"), "FACE studio: the window must be in studio");
    let studio = ask(&mut app, "STEP clean");
    assert!(studio.starts_with("ERR"), "STEP in studio answers ERR: {studio}");

    // A new podcast session starts at step=record.
    let fresh = Scratch::new("step-bar-new-session");
    let mut fresh_app = a_window(&fresh);
    assert!(ask(&mut fresh_app, "FACE podcast").starts_with("OK"), "FACE podcast on the new window");
    let fresh_state = ask(&mut fresh_app, "STATE");
    assert_eq!(field(&fresh_state, "step"), "record", "a new podcast session starts at step=record: {fresh_state}");
}

/// M1.5: the bar has four steps, Record, Clean, Check, Publish, and STEP reaches each one.
#[test]
fn step_reaches_each_of_the_four_steps() {
    // Catches: a STEP that knows only some of the four names, or a STATE that reports a fixed step.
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

/// M1.5: STEPTOOL runs a tool of the current step and answers ERR for a tool of another step.
#[test]
fn steptool_runs_only_the_current_steps_tools() {
    // Catches: a STEPTOOL that refuses everything (the ERR case alone passes), one that runs any
    // tool whatever the step, and one that answers OK without running the tool.
    let scratch = Scratch::new("steptool");
    let mut app = a_podcast_window_with_a_selection(&scratch);
    assert_eq!(field(&ask(&mut app, "STATE"), "step"), "record", "the window starts at step=record");

    // At step=record, edit.delete (a Clean tool) answers ERR and deletes nothing, though a
    // document and a selection are there for it.
    let refused = ask(&mut app, "STEPTOOL edit.delete");
    assert!(refused.starts_with("ERR"), "STEPTOOL edit.delete at step=record answers ERR: {refused}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "1000", "a refused STEPTOOL leaves the document alone: {state}");

    // At step=clean, edit.delete runs: frames 100 to 200 are gone.
    assert!(!ask(&mut app, "STEP clean").starts_with("ERR"), "STEP clean");
    let ran = ask(&mut app, "STEPTOOL edit.delete");
    assert!(!ran.starts_with("ERR"), "STEPTOOL edit.delete at step=clean runs the tool: {ran}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "900", "STEPTOOL edit.delete deleted the 100 selected frames: {state}");

    // At step=check, the same Clean tool answers ERR again.
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"), "SELECT 100 200");
    assert!(!ask(&mut app, "STEP check").starts_with("ERR"), "STEP check");
    let refused = ask(&mut app, "STEPTOOL edit.delete");
    assert!(refused.starts_with("ERR"), "STEPTOOL edit.delete at step=check answers ERR: {refused}");
    finish(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "frames"), "900", "a refused STEPTOOL leaves the document alone: {state}");
    assert_eq!(field(&state, "step"), "check", "STATE shows step=check with a document open: {state}");
}

/// M1.5: in Podcast the window draws a bar of four step buttons, Record, Clean, Check, Publish,
/// left to right on one row; clicking Clean moves the step to clean.
#[test]
fn podcast_draws_the_four_step_buttons() {
    // Catches: STEP and STATE done with no bar drawn, a bar missing a step, steps out of order,
    // and buttons that do not move the step.
    let scratch = Scratch::new("step-bar-drawn");
    let mut app = a_window(&scratch);
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");
    let texts = drawn_text(&mut app);
    let labels = ["Record", "Clean", "Check", "Publish"];
    // The bar is the one row where all four labels are drawn, in order, left to right.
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

    // Clicking the Clean button moves the step.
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

/// M2.8: the Episode Map is shown across the top in both Studio and Podcast faces for every step.
#[test]
fn the_map_is_shown_in_both_faces() {
    let scratch = Scratch::new("map-both-faces");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 48_000]] }).expect("1 s doc").state;
    app.add_document(state, &ctx);
    finish(&mut app);

    // Studio face (Workbench shows the map across the top; Standard shows it via the zoom panel).
    app.settings.layout_style = settings::LayoutStyle::Workbench;
    let _ = drawn_text(&mut app);
    let studio_map = ask(&mut app, "EPISODEMAP");
    assert!(studio_map.starts_with("OK "), "studio EPISODEMAP: {studio_map}");
    let studio_cols: usize = field(&studio_map, "cols").parse().unwrap_or(0);
    assert!(studio_cols > 0, "studio Episode Map cols > 0: {studio_map}");

    // Podcast face: Episode Map paints non-zero columns for all four steps in both layouts.
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    for style in [settings::LayoutStyle::Standard, settings::LayoutStyle::Workbench] {
        app.settings.layout_style = style;
        for step in ["record", "clean", "check", "publish"] {
            assert!(ask(&mut app, &format!("STEP {step}")).starts_with("OK"), "STEP {step}");
            let _ = drawn_text(&mut app);
            let reply = ask(&mut app, "EPISODEMAP");
            assert!(reply.starts_with("OK "), "style={style:?} step={step} EPISODEMAP: {reply}");
            let cols: usize = field(&reply, "cols").parse().unwrap_or(0);
            assert!(cols > 0, "style={style:?} step={step} cols > 0: {reply}");
        }
    }
}
