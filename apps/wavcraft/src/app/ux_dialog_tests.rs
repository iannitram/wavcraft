//! Dialog fixes: the shortcut editor's own window, Auto Save's seconds,
//! Noise Reduction's labels and the Help list's table.

use super::ux_probe_tests::{Scratch, at, texts, window};
use super::*;
use egui::{Pos2, Rect, vec2};

/// Draw `content` a few times in a bare window and give the last frame's text.
fn drawn(mut content: impl FnMut(&mut egui::Ui)) -> Vec<(String, Rect, Color32)> {
    let ctx = egui::Context::default();
    let mut last = Vec::new();
    for _ in 0..3 {
        let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0)));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: screen, ..Default::default() }, &mut content);
        out.textures_delta.clear();
        last = texts(&out.shapes);
    }
    last
}

#[test]
fn the_shortcut_editor_does_not_draw_the_help_list_over_itself() {
    let scratch = Scratch::new("shortcuts");
    let mut app = window(&scratch);
    let ctx = app.ctx.clone();
    app.shortcut_dialog = Some(ShortcutDialog::default());
    let mut last = Vec::new();
    for _ in 0..6 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {
            app.shortcut_help_window(&ctx);
            app.shortcut_dialog_ui(&ctx);
        });
        out.textures_delta.clear();
        last = texts(&out.shapes);
    }
    assert!(last.iter().any(|(t, ..)| t == "Search:"), "the editor is drawn: {last:?}");
    assert!(!ctx.memory(|m| m.areas().visible_last_frame(&egui::LayerId::new(egui::Order::Middle, egui::Id::new(Some("Keyboard Shortcuts"))))));
}

#[test]
fn auto_save_shows_its_interval_in_seconds() {
    let scratch = Scratch::new("autosave");
    let mut app = window(&scratch);
    assert_eq!(app.settings.autosave_interval_secs, 2, "the default is as it was");
    let mut action = None;
    let drawn = drawn(|ui| app.preferences_page(ui, PrefPage::AutoSave, &mut action));
    assert!(drawn.iter().any(|(t, ..)| t == "2"), "{drawn:?}");
    assert!(drawn.iter().any(|(t, ..)| t == "seconds"), "{drawn:?}");
    assert!(!drawn.iter().any(|(t, ..)| t == "minutes" || t == "0.0"), "{drawn:?}");
}

#[test]
fn every_noise_reduction_label_is_whole() {
    let effect = wavcraft_core::effects::all().iter().find(|e| e.id() == "noise_reduction").expect("Noise Reduction");
    let descs = effect.parameters();
    let mut values: Vec<f64> = descs.iter().map(|d| d.default).collect();
    let mut body = Default::default();
    let drawn = drawn(|ui| crate::effect_bodies::body(ui, "noise_reduction", descs, &mut values, &mut body, 2));
    // A label wider than its column sticks out on the left and pushes its row right: every
    // label's colon then no longer lines up.
    let right: Vec<f32> = descs.iter().map(|d| at(&drawn, &format!("{}:", d.label)).right()).collect();
    assert!(right.iter().all(|r| (r - right[0]).abs() < 0.5), "{right:?}");
}

#[test]
fn the_help_list_is_one_row_a_command() {
    let rows = shortcut_help_rows(false);
    let twice = rows.iter().find(|r| rows.iter().filter(|o| o.0 == r.0).count() > 1).expect("a command with two keys");
    let keys: Vec<_> = rows.iter().filter(|r| r.0 == twice.0).map(|r| r.2.clone()).collect();
    let drawn = drawn(|ui| {
        egui::ScrollArea::vertical().show(ui, |ui| shortcut_help_content(ui, false));
    });
    let labels: Vec<_> = drawn.iter().filter(|(t, ..)| t == twice.1).collect();
    assert_eq!(labels.len(), rows.iter().filter(|r| r.1 == twice.1).map(|r| r.0).collect::<std::collections::HashSet<_>>().len());
    let key = at(&drawn, &keys.join(", "));
    assert!(labels.iter().any(|(_, r, _)| (r.center().y - key.center().y).abs() < 1.0 && r.right() < key.left()), "side by side");
}
