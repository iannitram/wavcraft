//! The Help list of shortcuts as a table: one striped row per command, its keys joined.

/// Draw `rows` (action name, label, one chord each; a command's chords are next to each other).
pub(super) fn table(ui: &mut egui::Ui, rows: &[(&'static str, &'static str, String)]) {
    egui::Grid::new("shortcut_help_list").striped(true).num_columns(2).show(ui, |ui| {
        for command in rows.chunk_by(|a, b| a.0 == b.0) {
            let Some((_, label, _)) = command.first() else { continue };
            ui.label(*label);
            ui.label(command.iter().map(|row| row.2.as_str()).collect::<Vec<_>>().join(", "));
            ui.end_row();
        }
    });
}
