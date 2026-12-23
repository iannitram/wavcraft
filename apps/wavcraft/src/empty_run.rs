//! An empty result panel: what to run, with the button that runs it, or that a file is needed first.

use wavcraft_core::i18n::tr;

/// Draw `line` over a button `label`, enabled when `enabled`. With no file open the panel says to
/// open one and draws no button. Returns whether the button was clicked.
pub(crate) fn empty_run(ui: &mut egui::Ui, has_file: bool, enabled: bool, line: &str, label: &str) -> bool {
    if !has_file {
        ui.label(tr("panel.open_first"));
        return false;
    }
    ui.label(line);
    ui.add_enabled(enabled, egui::Button::new(label)).clicked()
}
