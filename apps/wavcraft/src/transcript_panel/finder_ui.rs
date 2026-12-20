//! Filler and pause finder UI rendering.

use super::finder::{Finder, FinderAction, FinderRow};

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
