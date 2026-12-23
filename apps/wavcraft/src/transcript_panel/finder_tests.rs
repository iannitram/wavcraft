//! L4.5 (#1665): the filler and pause finder in the Transcript panel.
//!
//! The seam, named in the issue's API section, follows the panel functions beside it
//! (`show_with_drag`, `check_panel::findings_rows`): the rows come in already worked out, the
//! window owns the state, and the function reports what was asked for this frame.
//!
//! - `finder_rows(&Transcript) -> Vec<FinderRow>`: one row per filler
//!   (`filler::fillers` with `DEFAULT_FILLERS`, in word order), then one per pause
//!   (`filler::pauses` with `default_pause_frames`, in time order). `FinderRow { label, time }`:
//!   the filler word's text or "Pause", and where it starts as `check::list::time_text`.
//! - `Finder { ticked: Vec<bool>, shorten_ms: u64 }` (`Default`): the ticks and the Shorten
//!   Pauses To value, kept by the window from frame to frame. `show_finder` resizes `ticked` to
//!   the row count.
//! - `show_finder(ui, rows: &[FinderRow], finder: &mut Finder) -> Option<FinderAction>`: a
//!   checkbox row per row with its time, then Remove Selected, Remove All and a Shorten Pauses
//!   To field showing `shorten_ms`. `FinderAction` (`Debug`, `PartialEq`):
//!   `Remove(Vec<usize>)` with the ticked rows in row order (Remove Selected) or every row
//!   (Remove All); `Shorten(u64)` with the field's milliseconds when the field is committed.

mod cases;
mod shorten;

pub(super) use wavcraft_core::transcript::{Transcript, Word};

use super::finder::FinderRow;
use super::tests::{find_word_rect, pointer};
pub(super) use super::{Finder, FinderAction, finder_rows, show_finder};

/// Seven words with three fillers ("um", "uh", "umm") and one 2.0 s pause before "end": four
/// finder rows, the fillers at rows 0 to 2 and the pause at row 3.
pub(super) fn finder_words() -> Transcript {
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
pub(super) fn finder_frame(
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
pub(super) fn finder_click(ctx: &egui::Context, rows: &[FinderRow], finder: &mut Finder, pos: egui::Pos2) -> Option<FinderAction> {
    let _ = finder_frame(ctx, rows, finder, vec![egui::Event::PointerMoved(pos)]);
    let _ = finder_frame(ctx, rows, finder, pointer(pos, true));
    finder_frame(ctx, rows, finder, pointer(pos, false)).0
}

/// Every small near-square rectangle drawn in `output` that holds no other such rectangle (an
/// egui checkbox paints its box as one, inside the widget's own frame when the checkbox has no
/// label), top to bottom: the finder's rows in order. Buttons and fields are wider.
pub(super) fn checkbox_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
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
pub(super) fn drawn_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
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
pub(super) fn button_rect(output: &egui::FullOutput, label: &str) -> egui::Rect {
    match output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, label)) {
        Some(rect) => rect,
        None => panic!("the finder draws no {label:?} button"),
    }
}
