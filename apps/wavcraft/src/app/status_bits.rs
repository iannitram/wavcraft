//! Small pieces of the status bar: a job's progress bar, and the short line for a file that
//! could not be opened.

use std::path::Path;

use crate::theme;

/// The progress bar beside a running job, `permille` thousandths done.
pub(super) fn job_progress(ui: &mut egui::Ui, permille: u64) {
    let done = (permille as f32 / 1000.0).clamp(0.0, 1.0);
    ui.add(egui::ProgressBar::new(done).desired_width(theme::metrics().progress_width));
}

/// `<file name>: <reason>`, so the reason is seen however long the folder's path is.
pub(super) fn short_failure(path: &Path, reason: &str) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    format!("{name}: {reason}")
}

/// The status bar's error: the short form of `error` when `short` belongs to it, on one line cut
/// to the room there is, with the whole text as hover text.
pub(super) fn error_line(ui: &mut egui::Ui, error: &str, short: Option<&(String, String)>) {
    let shown = short.filter(|(full, _)| full == error).map_or(error, |(_, short)| short.as_str());
    let text = egui::RichText::new(shown).color(theme::pal().cursor);
    ui.add(egui::Label::new(text).truncate().show_tooltip_when_elided(false)).on_hover_text(error);
}

/// Several failed files as one message, with the given form of each.
pub(super) fn failures(items: &[String]) -> String {
    match items {
        [one] => one.clone(),
        _ => format!("{} files could not be opened: {}", items.len(), items.join("; ")),
    }
}
