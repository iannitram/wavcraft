// L4.5 (#1665): the filler and pause finder in the Transcript panel.
//
// The seam, named in the issue's API section, follows the panel functions beside it
// (`show_with_drag`, `check_panel::findings_rows`): the rows come in already worked out, the
// window owns the state, and the function reports what was asked for this frame.
//
// - `finder_rows(&Transcript) -> Vec<FinderRow>`: one row per filler
//   (`filler::fillers` with `DEFAULT_FILLERS`, in word order), then one per pause
//   (`filler::pauses` with `default_pause_frames`, in time order). `FinderRow { label, time }`:
//   the filler word's text or "Pause", and where it starts as `check::list::time_text`.
// - `Finder { ticked: Vec<bool>, shorten_ms: u64 }` (`Default`): the ticks and the Shorten
//   Pauses To value, kept by the window from frame to frame. `show_finder` resizes `ticked` to
//   the row count.
// - `show_finder(ui, rows: &[FinderRow], finder: &mut Finder) -> Option<FinderAction>`: a
//   checkbox row per row with its time, then Remove Selected, Remove All and a Shorten Pauses
//   To field showing `shorten_ms`. `FinderAction` (`Debug`, `PartialEq`):
//   `Remove(Vec<usize>)` with the ticked rows in row order (Remove Selected) or every row
//   (Remove All); `Shorten(u64)` with the field's milliseconds when the field is committed.

use wavcraft_core::transcript::{Transcript, Word};

use super::finder::FinderRow;
use super::tests::{find_word_rect, pointer};
use super::{Finder, FinderAction, finder_rows, show_finder};

/// Seven words with three fillers ("um", "uh", "umm") and one 2.0 s pause before "end": four
/// finder rows, the fillers at rows 0 to 2 and the pause at row 3.
fn finder_words() -> Transcript {
    let word = |text: &str, start: u64, end: u64| Word { text: text.to_string(), start, end };
    Transcript::new(
        48_000,
        vec![
            word("hello", 48_000, 72_000),
            word("um", 72_000, 84_000),
            word("world", 84_000, 96_000),
            word("uh", 96_000, 108_000),
            word("again", 108_000, 120_000),
            word("umm", 120_000, 132_000),
            word("end", 228_000, 240_000),
        ],
    )
}

/// One frame of `show_finder` with `events`: the action it reports and what it drew.
fn finder_frame(ctx: &egui::Context, rows: &[FinderRow], finder: &mut Finder, events: Vec<egui::Event>) -> (Option<FinderAction>, egui::FullOutput) {
    let mut action = None;
    let mut output = ctx.run_ui(
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 480.0))), events, ..Default::default() },
        |ui| {
            action = show_finder(ui, rows, finder);
        },
    );
    output.textures_delta.clear();
    (action, output)
}

/// A full click at `pos`: a hover frame, a press frame and a release frame; the action the
/// release frame reports.
fn finder_click(ctx: &egui::Context, rows: &[FinderRow], finder: &mut Finder, pos: egui::Pos2) -> Option<FinderAction> {
    let _ = finder_frame(ctx, rows, finder, vec![egui::Event::PointerMoved(pos)]);
    let _ = finder_frame(ctx, rows, finder, pointer(pos, true));
    finder_frame(ctx, rows, finder, pointer(pos, false)).0
}

/// Every small near-square rectangle drawn in `output` that holds no other such rectangle (an
/// egui checkbox paints its box as one, inside the widget's own frame when the checkbox has no
/// label), top to bottom: the finder's rows in order. Buttons and fields are wider.
fn checkbox_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::epaint::Shape::Rect(rect) => {
                let size = rect.rect.size();
                let (long, short) = (size.x.max(size.y), size.x.min(size.y));
                if long <= 48.0 && short > 0.0 && long <= short * 2.0 {
                    out.push(rect.rect);
                }
            }
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    let mut boxes: Vec<egui::Rect> =
        out.iter().filter(|outer| !out.iter().any(|inner| inner != *outer && outer.contains_rect(*inner))).copied().collect();
    boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y).then(a.min.x.total_cmp(&b.min.x)));
    boxes
}

/// Every text run drawn in `output`: its text and rectangle.
fn drawn_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::epaint::Shape::Text(text) => out.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The rectangle of the drawn text run that is exactly `label`: a button's label.
fn button_rect(output: &egui::FullOutput, label: &str) -> egui::Rect {
    match output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, label)) {
        Some(rect) => rect,
        None => panic!("the finder draws no {label:?} button"),
    }
}

#[test]
fn finder_rows_are_the_fillers_then_the_pauses_with_their_times() {
    // The issue's What (L4.5): a row per filler and pause, with its time. Fillers in word
    // order, then pauses in time order; a filler's time is its word's start, a pause's time
    // is where it starts (the end of the word before it), as `m:ss.mmm`.
    //
    // Catches: a filler or the pause missing or doubled, "umm" not taken as a filler, pauses
    // before fillers, and a time from the wrong frame (a word's end, a pause's end).
    let transcript = finder_words();
    let rows = finder_rows(&transcript);
    let got: Vec<(&str, &str)> = rows.iter().map(|row| (row.label.as_str(), row.time.as_str())).collect();
    assert_eq!(got, vec![("um", "0:01.500"), ("uh", "0:02.000"), ("umm", "0:02.500"), ("Pause", "0:02.750")]);
    assert_eq!(transcript, finder_words(), "finder_rows must not change the transcript");

    // Catches: a constant answer. No filler and no pause gives no rows.
    let clean = Transcript::new(48_000, vec![Word { text: "hello".to_string(), start: 0, end: 24_000 }]);
    assert!(finder_rows(&clean).is_empty(), "a transcript with no filler and no pause has no finder rows");
}

#[test]
fn the_finder_draws_a_row_per_filler_and_pause() {
    // The issue's What (L4.5): a row per filler and pause with a checkbox and time, buttons
    // Remove Selected and Remove All, and a Shorten Pauses To field.
    //
    // Catches: the finder not drawn, a row missing or doubled, a row without its time, a
    // missing button or field, and a field that does not show the window's value.
    let ctx = egui::Context::default();
    let rows = finder_rows(&finder_words());
    let mut finder = Finder { ticked: Vec::new(), shorten_ms: 500 };

    let (action, output) = finder_frame(&ctx, &rows, &mut finder, vec![]);
    assert_eq!(action, None, "drawing the finder asks for nothing");
    assert_eq!(finder.ticked, vec![false; 4], "show_finder sizes the ticks to the rows, none ticked");

    let boxes = checkbox_rects(&output);
    assert_eq!(boxes.len(), 4, "the finder draws one checkbox per filler and pause");
    let texts = drawn_texts(&output);
    for (row, checkbox) in rows.iter().zip(&boxes) {
        assert!(
            texts.iter().any(|(text, rect)| text.contains(&row.time) && (rect.center().y - checkbox.center().y).abs() <= 8.0),
            "the finder row at {:?} does not show its time {}",
            checkbox,
            row.time
        );
    }

    button_rect(&output, "Remove Selected");
    button_rect(&output, "Remove All");
    assert!(texts.iter().any(|(text, _)| text.contains("Shorten Pauses To")), "the finder draws no Shorten Pauses To field");
    assert!(texts.iter().any(|(text, _)| text.contains("500")), "the Shorten Pauses To field does not show 500");
}

#[test]
fn remove_selected_returns_the_ticked_rows() {
    // The issue's Verify (L4.5): with rows 0 and 2 ticked, a click on Remove Selected returns
    // [0, 2]; Remove All returns every row.
    //
    // Catches: ticks not kept between frames, the ticked rows reported out of order or not
    // at all, Remove All reporting anything but every row, and buttons that do nothing.
    let ctx = egui::Context::default();
    let rows = finder_rows(&finder_words());
    let mut finder = Finder::default();

    let (_, output) = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let boxes = checkbox_rects(&output);
    assert_eq!(boxes.len(), 4, "the fixture has four rows");
    let remove_selected = button_rect(&output, "Remove Selected").center();
    let remove_all = button_rect(&output, "Remove All").center();

    assert_eq!(finder_click(&ctx, &rows, &mut finder, boxes[0].center()), None, "ticking a row asks for nothing");
    assert_eq!(finder_click(&ctx, &rows, &mut finder, boxes[2].center()), None, "ticking a row asks for nothing");
    assert_eq!(finder.ticked, vec![true, false, true, false], "rows 0 and 2 are ticked");

    assert_eq!(
        finder_click(&ctx, &rows, &mut finder, remove_selected),
        Some(FinderAction::Remove(vec![0, 2])),
        "Remove Selected with rows 0 and 2 ticked must return [0, 2]"
    );
    assert_eq!(finder_click(&ctx, &rows, &mut finder, remove_all), Some(FinderAction::Remove(vec![0, 1, 2, 3])), "Remove All must return every row");

    // Catches: a constant answer. A fresh finder with rows 1 and 3 ticked reports [1, 3].
    let ctx = egui::Context::default();
    let mut finder = Finder::default();
    let _ = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let _ = finder_click(&ctx, &rows, &mut finder, boxes[1].center());
    let _ = finder_click(&ctx, &rows, &mut finder, boxes[3].center());
    assert_eq!(
        finder_click(&ctx, &rows, &mut finder, remove_selected),
        Some(FinderAction::Remove(vec![1, 3])),
        "Remove Selected with rows 1 and 3 ticked must return [1, 3]"
    );
}
