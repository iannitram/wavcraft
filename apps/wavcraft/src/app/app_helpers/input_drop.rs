//! Scroll-wheel input adapter and dropped-file path helpers.

use crate::app::*;

/// The file to open from the files dropped on the window this frame: the first with a path. The
/// path is empty or missing where the platform hands over no file (a browser, some Wayland
/// compositors, #66); then nothing is opened.
/// This frame's wheel turns, read from the raw events rather than egui's smoothed deltas: each notch
/// is one whole step (as in Audition) and Ctrl reaches the mapping instead of becoming egui's
/// zoom gesture. Line deltas count one notch each; point deltas (trackpads, smooth wheels) count
/// egui's line height as a notch.
pub(crate) fn wheel_input(ui: &egui::Ui) -> wheel::WheelInput {
    let line = ui.ctx().options(|o| o.input_options.line_scroll_speed).max(1.0);
    ui.input(|i| {
        let mut w = wheel::WheelInput::default();
        for e in &i.events {
            if let egui::Event::MouseWheel { unit, delta, modifiers, .. } = e {
                let per_notch = match unit {
                    egui::MouseWheelUnit::Line => 1.0,
                    egui::MouseWheelUnit::Point => 1.0 / line,
                    egui::MouseWheelUnit::Page => 3.0,
                };
                let mods = wheel::WheelMods { shift: modifiers.shift, ctrl: modifiers.command, alt: modifiers.alt };
                w.add(delta.x * per_notch, delta.y * per_notch, mods);
            }
        }
        w
    })
}

/// Return the first dropped file that has a local path.
pub(in crate::app) fn dropped_path(files: &[Arc<dyn egui::DroppedFile + Send + Sync>]) -> Option<PathBuf> {
    files.iter().map(|f| f.path()).find(|p| !p.as_os_str().is_empty()).map(std::path::Path::to_path_buf)
}

/// Return all dropped files that have local paths.
pub(in crate::app) fn dropped_paths(files: &[Arc<dyn egui::DroppedFile + Send + Sync>]) -> Vec<PathBuf> {
    files.iter().map(|f| f.path()).filter(|p| !p.as_os_str().is_empty()).map(std::path::Path::to_path_buf).collect()
}
