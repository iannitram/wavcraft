//! Window › Transcript (L2.4): draws the open document's transcript words wrapped in order,
//! highlights the current word, and reports a clicked word's index. A drag over words (L3.5,
//! #1663) reports the first and last word indices dragged over, so `app.rs` can set the time
//! selection to the words' `range_of` (`TRANSCRIPT select <i> <j>`). The filler and pause finder
//! (L4.5, #1665) is drawn under the words: [`finder_rows`] works the rows out of the transcript,
//! [`show_finder`] draws them with the window's [`Finder`] state and reports what was asked for.

use wavcraft_core::check::list::time_text;
use wavcraft_core::transcript::{Transcript, Word, filler};

/// Draw `words` wrapped in order, highlighting `current` if set. Returns the index of the word
/// clicked this frame, if any.
// Kept for the L2.4 tests: the panel's call site in app.rs uses `show_with_matches`, so nothing in
// a release build calls this wrapper.
#[cfg(test)]
pub fn show(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> Option<usize> {
    show_with_drag(ui, words, current).0
}

/// The same drawing as [`show`], and the same click report, plus the first and last word indices
/// dragged over between press and release (`None` when the pointer did not drag). A drag is not a
/// click: the pressed word's response stops the drag on the release frame, and the word under the
/// pointer there is the other end of the range, in either order.
#[cfg(test)]
pub fn show_with_drag(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> (Option<usize>, Option<(usize, usize)>) {
    show_with_matches(ui, words, current, &[])
}

/// The same drawing and click report as `show_with_drag`, plus the L5.5 search highlight: each
/// word marked in `matched` (one flag per word, in the words' order, as the window's search gives)
/// is drawn over a filled highlight rectangle, so a search's matches stand out from the words that
/// do not match. An empty `matched` marks nothing, which is what `show_with_drag` passes, so the
/// drawing is exactly the one it has always been.
pub fn show_with_matches(ui: &mut egui::Ui, words: &[Word], current: Option<usize>, matched: &[bool]) -> (Option<usize>, Option<(usize, usize)>) {
    if words.is_empty() {
        ui.label("Run Transcribe to see the transcript.");
        return (None, None);
    }
    let m = crate::theme::metrics();
    let pal = crate::theme::pal();
    let font = egui::FontId::proportional(m.text_14);
    let pad = egui::vec2(m.space_3, m.space_xs);
    let mut items: Vec<(egui::Rect, egui::Response)> = Vec::with_capacity(words.len());

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(m.space_s, m.space_xs);
        for (index, word) in words.iter().enumerate() {
            let is_current = current == Some(index);
            let is_match = matched.get(index).copied().unwrap_or(false);
            let text_color = if is_current { ui.visuals().selection.stroke.color } else { pal.text };
            let galley = ui.painter().layout_no_wrap(word.text.clone(), font.clone(), text_color);
            let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::click_and_drag());
            if ui.is_rect_visible(rect) {
                if is_current {
                    ui.painter().rect_filled(rect, m.space_3, ui.visuals().selection.bg_fill);
                } else if is_match {
                    ui.painter().rect_filled(rect, m.space_3, pal.caution);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, m.space_3, pal.button_off);
                }
                ui.painter().galley(rect.min + pad, galley, text_color);
            }
            items.push((rect, response));
        }
    });

    let clicked = items.iter().position(|(_, response)| response.clicked());
    let drag = items.iter().position(|(_, response)| response.drag_stopped()).and_then(|first| {
        let pos = items[first].1.interact_pointer_pos()?;
        let last = items.iter().position(|(rect, _)| rect.contains(pos)).unwrap_or(first);
        Some((first.min(last), first.max(last)))
    });

    (clicked, drag)
}

/// One row of the filler and pause finder (L4.5): the filler word's text or `"Pause"`, and where
/// it starts.
pub struct FinderRow {
    /// The filler word's text, or `"Pause"`.
    pub label: String,
    /// Where the filler or the pause starts, as `m:ss.mmm` ([`wavcraft_core::check::list::time_text`]).
    pub time: String,
}

/// One row per filler of `t` ([`filler::fillers`] with [`filler::DEFAULT_FILLERS`], in word order),
/// then one per pause ([`filler::pauses`] with [`filler::default_pause_frames`], in time order). A
/// filler's time is its word's start; a pause's time is where it starts.
pub fn finder_rows(t: &Transcript) -> Vec<FinderRow> {
    let rate = t.sample_rate;
    let mut rows: Vec<FinderRow> = filler::fillers(t, &filler::DEFAULT_FILLERS)
        .into_iter()
        .map(|index| {
            let word = &t.words[index];
            FinderRow { label: word.text.clone(), time: time_text(word.start, rate) }
        })
        .collect();
    rows.extend(
        filler::pauses(t, filler::default_pause_frames(rate))
            .into_iter()
            .map(|range| FinderRow { label: "Pause".to_string(), time: time_text(range.start, rate) }),
    );
    rows
}

/// The finder's state, kept by the window from frame to frame: the ticks and the Shorten Pauses To
/// value.
#[derive(Default)]
pub struct Finder {
    /// One tick per row; [`show_finder`] resizes it to the row count.
    pub ticked: Vec<bool>,
    /// The Shorten Pauses To field, in milliseconds.
    pub shorten_ms: u64,
}

/// What the finder asked for this frame.
#[derive(Debug, PartialEq, Eq)]
pub enum FinderAction {
    /// Remove the listed rows, in row order: the ticked rows (Remove Selected) or every row
    /// (Remove All).
    Remove(Vec<usize>),
    /// Shorten every pause longer than the field's milliseconds.
    Shorten(u64),
}

/// Draw the finder: a checkbox row per row with its time, then the Remove Selected and Remove All
/// buttons and the Shorten Pauses To field showing `finder.shorten_ms`. Resizes `finder.ticked`
/// to the row count. Returns [`FinderAction::Remove`] for the ticked rows in row order (Remove
/// Selected) or every row (Remove All), [`FinderAction::Shorten`] when the field is committed,
/// and `None` otherwise.
pub fn show_finder(ui: &mut egui::Ui, rows: &[FinderRow], finder: &mut Finder) -> Option<FinderAction> {
    finder.ticked.resize(rows.len(), false);
    let mut action = None;
    for (index, row) in rows.iter().enumerate() {
        let mut ticked = finder.ticked[index];
        ui.horizontal(|ui| {
            ui.checkbox(&mut ticked, &row.label);
            ui.label(&row.time);
        });
        finder.ticked[index] = ticked;
    }
    ui.horizontal(|ui| {
        if ui.button("Remove Selected").clicked() {
            let chosen: Vec<usize> = (0..rows.len()).filter(|&i| finder.ticked[i]).collect();
            action = Some(FinderAction::Remove(chosen));
        }
        if ui.button("Remove All").clicked() {
            action = Some(FinderAction::Remove((0..rows.len()).collect()));
        }
    });
    ui.horizontal(|ui| {
        ui.label("Shorten Pauses To");
        let field = ui.add(egui::DragValue::new(&mut finder.shorten_ms).suffix(" ms"));
        if field.drag_stopped() || field.lost_focus() {
            action = Some(FinderAction::Shorten(finder.shorten_ms));
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, words: &[Word], current: Option<usize>, events: Vec<egui::Event>) -> (Option<usize>, egui::FullOutput) {
        let mut clicked = None;
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() },
            |ui| {
                clicked = show(ui, words, current);
            },
        );
        output.textures_delta.clear();
        (clicked, output)
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
        ]
    }

    fn click_at(ctx: &egui::Context, words: &[Word], pos: egui::Pos2) -> Option<usize> {
        let _ = frame(ctx, words, None, vec![egui::Event::PointerMoved(pos)]);
        let _ = frame(ctx, words, None, pointer(pos, true));
        frame(ctx, words, None, pointer(pos, false)).0
    }

    fn find_word_rect(shape: &egui::epaint::Shape, target: &str) -> Option<egui::Rect> {
        match shape {
            egui::epaint::Shape::Text(text) if text.galley.text() == target => Some(text.galley.rect.translate(text.pos.to_vec2())),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find_word_rect(s, target)),
            _ => None,
        }
    }

    #[test]
    fn clicking_a_word_returns_its_index() {
        let ctx = egui::Context::default();
        let words = vec![
            Word { text: "Alfa".to_string(), start: 48_000, end: 54_000 },
            Word { text: "Bravo".to_string(), start: 60_000, end: 66_000 },
            Word { text: "Charlie".to_string(), start: 72_000, end: 78_000 },
        ];

        let (_, output) = frame(&ctx, &words, None, vec![]);
        let second = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Bravo")).expect("second word rectangle");

        assert_eq!(click_at(&ctx, &words, second.center()), Some(1));

        let empty = egui::pos2(160.0, 200.0);
        assert_eq!(click_at(&ctx, &words, empty), None);
    }

    /// One frame of `show_with_drag` with `events`: the `(clicked, dragged)` it reports.
    ///
    /// `show_with_drag` is the L3.5 extension of `show` the issue names: the same drawing and
    /// the same click report, plus the first and last word indices dragged over between press
    /// and release (`None` when the pointer did not drag). `show` keeps its signature so
    /// `clicking_a_word_returns_its_index` and the `frame` helper above stay as they are; the
    /// panel's call site in app.rs switches to `show_with_drag` and sends the dragged range as
    /// `TRANSCRIPT select {first} {last}`.
    fn drag_frame(ctx: &egui::Context, words: &[Word], events: Vec<egui::Event>) -> (Option<usize>, Option<(usize, usize)>) {
        let mut outcome = (None, None);
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() },
            |ui| {
                outcome = show_with_drag(ui, words, None);
            },
        );
        output.textures_delta.clear();
        outcome
    }

    /// A drag from `from` to `to`: a hover frame, a press frame at `from`, a move frame to `to`
    /// with the button held, and a release frame at `to`.
    fn drag(ctx: &egui::Context, words: &[Word], from: egui::Pos2, to: egui::Pos2) -> (Option<usize>, Option<(usize, usize)>) {
        let _ = drag_frame(ctx, words, vec![egui::Event::PointerMoved(from)]);
        let _ = drag_frame(ctx, words, pointer(from, true));
        let _ = drag_frame(ctx, words, vec![egui::Event::PointerMoved(to)]);
        drag_frame(ctx, words, pointer(to, false))
    }

    #[test]
    fn dragging_across_two_words_returns_both() {
        // The issue's Done-when (L3.5): pressing on word 0, moving to word 1 and releasing
        // reports both dragged word indices, first and last, and no click — the drag is the
        // selection gesture the app turns into `TRANSCRIPT select 0 1`, whose range is the
        // words' `range_of`. A drag is not a click: `clicked` stays `None`.
        //
        // Catches: the drag not reported at all (today `show` sees neither a click nor a drag in
        // this gesture — the release moves too far to be one — and reports nothing), the drag
        // reported as a click on the pressed or the released word alone, and the two indices
        // coming back in the wrong order or swapped.
        let ctx = egui::Context::default();
        let words = vec![
            Word { text: "Alfa".to_string(), start: 48_000, end: 54_000 },
            Word { text: "Bravo".to_string(), start: 60_000, end: 66_000 },
            Word { text: "Charlie".to_string(), start: 72_000, end: 78_000 },
        ];

        let (_, output) = frame(&ctx, &words, None, vec![]);
        let alfa = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Alfa")).expect("first word rectangle");
        let bravo = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Bravo")).expect("second word rectangle");
        let charlie = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Charlie")).expect("third word rectangle");

        assert_eq!(
            drag(&ctx, &words, alfa.center(), bravo.center()),
            (None, Some((0, 1))),
            "a drag from word 0 to word 1 must report both indices and no click"
        );

        // Catches: a constant answer. A second drag over other words reports those words.
        assert_eq!(
            drag(&ctx, &words, bravo.center(), charlie.center()),
            (None, Some((1, 2))),
            "a drag from word 1 to word 2 must report both indices and no click"
        );

        // Catches: every press taken for a drag. A press and release that do not move are a
        // click: `show_with_drag` reports the clicked word, as `show` does, and no drag.
        assert_eq!(drag(&ctx, &words, bravo.center(), bravo.center()), (Some(1), None), "a click on word 1 must report the click and no drag");
    }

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

    use wavcraft_core::transcript::Transcript;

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
    fn finder_frame(
        ctx: &egui::Context,
        rows: &[FinderRow],
        finder: &mut Finder,
        events: Vec<egui::Event>,
    ) -> (Option<FinderAction>, egui::FullOutput) {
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
        assert_eq!(
            finder_click(&ctx, &rows, &mut finder, remove_all),
            Some(FinderAction::Remove(vec![0, 1, 2, 3])),
            "Remove All must return every row"
        );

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
}
