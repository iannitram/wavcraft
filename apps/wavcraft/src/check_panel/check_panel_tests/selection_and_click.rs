//! Row click selection and current-row highlighting checks for the Episode Check panel.

use super::*;

#[test]
fn clicking_a_row_returns_its_index() {
    let ctx = egui::Context::default();
    let rows = vec![
        check::list::Row { kind: "Clipping", time: "0:03.000".to_string(), severity: "Error", range: 144_000..144_480 },
        check::list::Row { kind: "True peak", time: "0:09.000".to_string(), severity: "Error", range: 432_000..432_480 },
    ];
    let mut origin = egui::Pos2::ZERO;
    let mut output = ctx.run_ui(Default::default(), |ui| {
        origin = ui.available_rect_before_wrap().min;
        findings_list(ui, &rows, Some(0), &[], false);
    });
    output.textures_delta.clear();
    let pos = egui::pos2(origin.x + 12.0, origin.y + 42.0);
    let mut clicked = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
        |ui| clicked = findings_list(ui, &rows, Some(0), &[], false).0,
    );
    output.textures_delta.clear();
    let mut output = ctx.run_ui(
        egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
        |ui| clicked = findings_list(ui, &rows, Some(0), &[], false).0,
    );
    output.textures_delta.clear();
    // Catches: clicking the second finding's row rectangle returns its list index.
    assert_eq!(clicked, Some(1));
}

/// The rectangles in a frame that are filled with `fill`, looking inside shape groups too.
fn rects_filled(shapes: &[egui::epaint::ClippedShape], fill: egui::Color32) -> Vec<egui::Rect> {
    fn walk(shape: &egui::epaint::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::epaint::Shape::Rect(rect) if rect.fill == fill => out.push(rect.rect),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, fill, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, fill, &mut out);
    }
    out
}

#[test]
fn the_current_row_is_highlighted_and_no_other() {
    let ctx = egui::Context::default();
    let rows = vec![
        check::list::Row { kind: "Clipping", time: "0:03.000".to_string(), severity: "Error", range: 144_000..144_480 },
        check::list::Row { kind: "True peak", time: "0:09.000".to_string(), severity: "Error", range: 432_000..432_480 },
    ];
    let mut origin = egui::Pos2::ZERO;
    let mut fill = egui::Color32::TRANSPARENT;
    let mut output = ctx.run_ui(Default::default(), |ui| {
        origin = ui.available_rect_before_wrap().min;
        fill = ui.visuals().selection.bg_fill;
        findings_list(ui, &rows, Some(1), &[], false);
    });
    output.textures_delta.clear();
    let highlighted = rects_filled(&output.shapes, fill);
    // Catches: removing the highlight from findings_list paints no rectangle in the selection colour, so this fails.
    assert_eq!(highlighted.len(), 1, "exactly one row is highlighted");
    // The second row sits below the first (28 pt tall, plus the spacing between rows).
    assert!(highlighted[0].min.y >= origin.y + 28.0, "the highlight is on the second row, not the first");
    assert!((highlighted[0].height() - 28.0).abs() < 0.01, "a highlight covers one 28 pt row");

    let mut output = ctx.run_ui(Default::default(), |ui| {
        findings_list(ui, &rows, None, &[], false);
    });
    output.textures_delta.clear();
    // Catches: a highlight drawn with no current row (current == None) makes this fail.
    assert!(rects_filled(&output.shapes, fill).is_empty(), "no row is highlighted when current is None");
}
