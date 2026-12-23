//! Filler and pause finder UI rendering.

use wavcraft_core::i18n::tr;
use wavcraft_core::transcript::Word;

use super::finder::{Finder, FinderAction, FinderRow};
use super::words::show_with_matches;

/// Draw the finder: its heading, a checkbox row per row with its time in a scroll area of their
/// own, then the Remove Selected and Remove All buttons and the Shorten Pauses To field showing
/// `finder.shorten_ms` with its Shorten button. Resizes `finder.ticked` to the row count. Returns
/// [`FinderAction::Remove`] for the ticked rows in row order (Remove Selected) or every row (Remove
/// All), [`FinderAction::Shorten`] for the Shorten button or Enter in the field, and `None`
/// otherwise: leaving the field never cuts anything.
pub fn show_finder(ui: &mut egui::Ui, rows: &[FinderRow], finder: &mut Finder) -> Option<FinderAction> {
    finder.ticked.resize(rows.len(), false);
    let mut action = None;
    ui.strong(tr("transcript.finder"));
    let buttons = 2.0 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
    let room = (ui.available_height() - buttons).max(ui.spacing().interact_size.y);
    egui::ScrollArea::vertical().id_salt("finder-rows").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
        for (index, row) in rows.iter().enumerate() {
            let mut ticked = finder.ticked[index];
            ui.horizontal(|ui| {
                ui.checkbox(&mut ticked, &row.label);
                ui.label(&row.time);
            });
            finder.ticked[index] = ticked;
        }
    });
    ui.horizontal(|ui| {
        if ui.add_enabled(finder.ticked.contains(&true), egui::Button::new("Remove Selected")).clicked() {
            let chosen: Vec<usize> = (0..rows.len()).filter(|&i| finder.ticked[i]).collect();
            action = Some(FinderAction::Remove(chosen));
        }
        if ui.add_enabled(!rows.is_empty(), egui::Button::new("Remove All")).clicked() {
            action = Some(FinderAction::Remove((0..rows.len()).collect()));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Shorten Pauses To");
        let field = ui.add(egui::DragValue::new(&mut finder.shorten_ms).suffix(" ms"));
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(tr("transcript.shorten")).clicked() || entered {
            action = Some(FinderAction::Shorten(finder.shorten_ms));
        }
    });
    action
}

/// What [`show_with_matches`] reports: the clicked word, and the first and last word dragged over.
pub type WordsOutcome = (Option<usize>, Option<(usize, usize)>);

/// The words over the finder, each in a scroll area of its own, so the finder is in sight however
/// long the transcript is. The finder takes what it needs, at most half the height. Returns what the
/// words report ([`show_with_matches`]) and what the finder asked for.
pub fn words_and_finder(
    ui: &mut egui::Ui,
    words: &[Word],
    current: Option<usize>,
    matched: &[bool],
    rows: &[FinderRow],
    finder: &mut Finder,
) -> (WordsOutcome, Option<FinderAction>) {
    let line = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    let height = ui.available_height();
    let wanted = (line * (rows.len() + 4) as f32).min(height * 0.5);
    let outcome = egui::ScrollArea::vertical()
        .id_salt("transcript-words")
        .max_height((height - wanted).max(line))
        .auto_shrink([false, false])
        .show(ui, |ui| show_with_matches(ui, words, current, matched))
        .inner;
    ui.separator();
    (outcome, show_finder(ui, rows, finder))
}
