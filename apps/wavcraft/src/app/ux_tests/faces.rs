//! The Podcast face, the Episode Map, the toolbar's fit and the empty window.

use wavcraft_core::settings::Face;

use super::Win;
use crate::app::Tool;

/// faces-05: the Episode Map is on the default Studio screen.
#[test]
fn the_studio_face_draws_the_map_across_the_top() {
    let mut win = Win::with_file("ux-map");
    assert_eq!(win.app.face, Face::Studio);
    let map = win.ask("EPISODEMAP");
    assert!(!map.contains("cols=0 "), "{map}");
}

/// faces-16, faces-18, faces-30: the Record step's meter, numbered steps and idle tools.
#[test]
fn the_record_step_has_a_meter_and_greys_what_cannot_run() {
    let mut win = Win::with_file("ux-record");
    win.ask("FACE podcast");
    win.ask("STEP record");
    assert!(win.shows("-inf / -inf"), "the level bars are drawn");
    for step in ["1.", "2.", "3.", "4.", "→"] {
        assert!(win.shows(step), "{step}");
    }
    assert!(!win.enabled("Stop"), "nothing is recording");
    win.ask("STEP clean");
    assert!(!win.enabled("Delete") && !win.enabled("Silence"), "nothing is selected");
    assert_eq!(win.app.step_tool_blocked("edit.delete"), Some("Select some audio first"));
    win.ask("SELECT 100 200");
    assert!(win.enabled("Delete") && win.enabled("Silence"));
}

/// faces-17: no spectral entry in Podcast, and an active spectral tool falls back.
#[test]
fn the_podcast_face_offers_no_spectral_entry() {
    let mut win = Win::with_file("ux-pod-tools");
    assert!(win.shows("Spectral") && win.shows("Marquee (E)") && win.shows("Lasso (D)"));
    win.app.tool = Tool::Lasso;
    win.ask("FACE podcast");
    assert_eq!(win.app.tool, Tool::Select);
    assert!(!win.shows("Spectral") && !win.shows("Marquee (E)") && !win.shows("Lasso (D)"));
    win.click("#0 View");
    for row in ["Spectral Frequency Display*", "Marquee Selection Tool*", "Lasso Selection Tool*"] {
        assert!(!win.enabled(row), "{row}");
    }
}

/// faces-31, faces-33: with no file, Play and Preview are grey and the hint fits the face.
#[test]
fn an_empty_window_offers_only_what_works() {
    let mut win = Win::empty("ux-empty");
    assert!(!win.enabled("▶ Play"), "the menu bar's Play");
    win.ask("PANEL activate rack");
    assert!(!win.enabled("▶ Preview"), "the rack's Preview");
    win.ask("FACE podcast");
    assert!(win.shows("Open or drop an audio file here, or press Record."));
}

/// With no file the greyed Spectral button looks the same whether or not the panel is shown.
#[test]
fn an_empty_window_does_not_light_the_spectral_button() {
    let mut win = Win::empty("ux-empty-spectral");
    // The boxes drawn behind the button's text.
    let mut boxes = |shown: bool| {
        win.app.set_panel("spectral", shown);
        win.draw();
        let shapes = win.frame(Vec::new()).shapes;
        let text = shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "Spectral" => Some(t.pos),
            _ => None,
        });
        let at = text.expect("the button is drawn");
        let behind = |c: &egui::epaint::ClippedShape| match &c.shape {
            egui::Shape::Rect(r) if r.rect.contains(at) => Some((r.fill, r.stroke)),
            _ => None,
        };
        shapes.iter().filter_map(behind).collect::<Vec<_>>()
    };
    assert_eq!(boxes(true), boxes(false), "drawn lit");
}

/// menus-22: at 800 x 600 the right-hand group takes its own row instead of covering buttons.
#[test]
fn the_toolbar_does_not_overlap_in_a_small_window() {
    let mut win = Win::with_file("ux-narrow");
    let labels = ["Check", "Snap", "Spectral", "Studio", "Podcast", "Workbench Layout"];
    for width in [640.0, 800.0, 1280.0] {
        win.size = egui::vec2(width, 600.0);
        win.draw();
        let output = win.frame(Vec::new());
        let mut rects = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(t) = &clipped.shape
                && labels.contains(&t.galley.text())
                && t.visual_bounding_rect().top() < 120.0
            {
                rects.push((t.galley.text().to_string(), t.visual_bounding_rect()));
            }
        }
        assert_eq!(rects.len(), labels.len(), "width {width}: {rects:?}");
        for (i, (a, ra)) in rects.iter().enumerate() {
            assert!(ra.right() <= width, "{a} at width {width}");
            for (b, rb) in &rects[i + 1..] {
                assert!(!ra.intersects(*rb), "{a} covers {b} at width {width}");
            }
        }
    }
}
