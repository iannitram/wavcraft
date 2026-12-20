//! Locked I3 tests verifying rendered shortcut-help UI text on Windows and macOS.

use super::shortcut_help_content;

/// Collect all text galley strings drawn by `shortcut_help_content`.
fn rendered_text(mac: bool) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shortcut_help_content(ui, mac));
    output.textures_delta.clear();
    let mut labels = Vec::new();
    for shape in &output.shapes {
        if let egui::epaint::Shape::Text(text) = &shape.shape {
            labels.push(text.galley.text().to_string());
        }
    }
    labels
}

#[test]
fn i3_help_content_draws_windows_labels_and_keys() {
    let text = rendered_text(false);
    assert!(text.contains(&"Undo".to_string()));
    assert!(text.contains(&"Ctrl+Z".to_string()));
}

#[test]
fn i3_help_content_draws_mac_labels_and_keys() {
    let text = rendered_text(true);
    assert!(text.contains(&"Undo".to_string()));
    assert!(text.contains(&"⌘Z".to_string()));
}
