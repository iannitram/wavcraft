//! L4.5 transcript finder test cases.

use super::*;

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
