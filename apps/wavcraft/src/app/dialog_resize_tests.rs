//! A dialog stays in the middle when the window changes size; a dragged one stays where it was put
//! (design audit dialogs-17).

use egui::{pos2, vec2};

use super::dialog_tests::{SCREEN, drag, opened, windows};
use super::ux_probe_tests::{Scratch, frame, settle, with_tone};
use super::*;

/// The window is restored to its saved size after the first frame, and can be resized later.
#[test]
fn a_dialog_follows_the_middle_when_the_window_changes_size_unless_it_was_dragged() {
    for resizable in [false, true] {
        let scratch = Scratch::new("dialog-resize");
        let mut app = with_tone(&scratch);
        settle(&mut app);
        let before = windows(&app);
        (app.confirm_clear_history, app.show_about) = (!resizable, resizable);
        settle(&mut app);
        let (id, _) = opened(&app, &before);
        let after = |app: &mut WaveApp, size: egui::Vec2| {
            for _ in 0..5 {
                frame(app, size, Vec::new());
            }
            app.ctx.memory(|m| m.area_rect(id)).expect("still open")
        };
        let big = vec2(1900.0, 1000.0);
        for size in [big, vec2(1000.0, 700.0), SCREEN] {
            let rect = after(&mut app, size);
            assert!((rect.center() - (size * 0.5).to_pos2()).length() < 2.0, "{size:?}: {rect:?}");
        }
        let rect = after(&mut app, SCREEN);
        let title = pos2(rect.center().x, rect.top() + 10.0);
        drag(&mut app, title, title + vec2(120.0, 40.0));
        let moved = after(&mut app, SCREEN);
        assert!((moved.min - rect.min).length() > 100.0, "{rect:?} -> {moved:?}");
        let resized = after(&mut app, big);
        assert!((resized.min - moved.min).length() < 2.0, "{moved:?} -> {resized:?}");
    }
}
