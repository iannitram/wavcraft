//! Frame-text capture helpers plus face-switching and Episode Map visibility tests.

use super::super::*;
use super::{Scratch, a_window, ask, field, finish};
use wavcraft_core::{AudioBuffer, Document};

/// Draw one whole frame of the window, the way eframe does, and read back the text it drew.
pub(super) fn drawn_text(app: &mut WaveApp) -> Vec<(String, egui::Rect)> {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let mut texts = Vec::new();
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

/// Recursively collects text galley strings and their bounding rectangles.
fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::epaint::Shape::Text(text) => {
            out.push((text.galley.text().to_string(), egui::Rect::from_min_size(text.pos, text.galley.size())));
        }
        egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

#[test]
fn switching_face_leaves_document_selection_and_history_unchanged() {
    let scratch = Scratch::new("switch");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();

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

/// M2.8: the Episode Map is shown across the top in both Studio and Podcast faces for every step.
#[test]
fn the_map_is_shown_in_both_faces() {
    let scratch = Scratch::new("map-both-faces");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 48_000]] }).expect("1 s doc").state;
    app.add_document(state, &ctx);
    finish(&mut app);

    app.settings.layout_style = settings::LayoutStyle::Workbench;
    let _ = drawn_text(&mut app);
    let studio_map = ask(&mut app, "EPISODEMAP");
    assert!(studio_map.starts_with("OK "), "studio EPISODEMAP: {studio_map}");
    let studio_cols: usize = field(&studio_map, "cols").parse().unwrap_or(0);
    assert!(studio_cols > 0, "studio Episode Map cols > 0: {studio_map}");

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
