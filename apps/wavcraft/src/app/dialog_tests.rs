//! Where dialogs open (design audit dialogs-17): in the middle, inside the window, and where the
//! user drags them while they are open. The helpers the other dialog tests use are here too.

use egui::{Event, Id, LayerId, Order, PointerButton, Pos2, Rect, pos2, vec2};

use super::ux_probe_tests::{Scratch, frame, settle, with_tone};
use super::*;

pub(super) const SCREEN: egui::Vec2 = vec2(1280.0, 800.0);

/// The windows above the panels that are on screen.
pub(super) fn windows(app: &WaveApp) -> Vec<(Id, Rect)> {
    app.ctx.memory(|m| {
        let shown = |l: &LayerId| l.order != Order::Background && m.areas().visible_last_frame(l);
        m.layer_ids().filter(shown).filter_map(|l| Some((l.id, m.area_rect(l.id)?))).collect()
    })
}

/// The window drawn last that is not in `before`.
pub(super) fn opened(app: &WaveApp, before: &[(Id, Rect)]) -> (Id, Rect) {
    let mut new = windows(app).into_iter().filter(|(id, _)| before.iter().all(|(b, _)| b != id));
    new.rfind(|(_, r)| r.width() > 100.0 && r.height() > 60.0).expect("a dialog opened")
}

/// Press, move and release the main button.
pub(super) fn drag(app: &mut WaveApp, from: Pos2, to: Pos2) {
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for events in [vec![Event::PointerMoved(from)], vec![press(from, true)], vec![Event::PointerMoved(to)], vec![press(to, false)]] {
        frame(app, SCREEN, events);
    }
}

pub(super) fn centred(rect: Rect) -> bool {
    (rect.center() - pos2(640.0, 400.0)).length() < 2.0
}

#[test]
fn a_dialog_stays_where_it_was_dragged_and_opens_in_the_middle_again() {
    let scratch = Scratch::new("dialog-move");
    let mut app = with_tone(&scratch);
    for resizable in [false, true] {
        let show = |app: &mut WaveApp, on: bool| match resizable {
            false => app.confirm_clear_history = on,
            true => app.show_about = on,
        };
        settle(&mut app);
        let before = windows(&app);
        show(&mut app, true);
        settle(&mut app);
        let (id, first) = opened(&app, &before);
        assert!(centred(first), "{first:?}");
        let title = pos2(first.center().x, first.top() + 10.0);
        drag(&mut app, title, title + vec2(120.0, 40.0));
        settle(&mut app);
        let moved = app.ctx.memory(|m| m.area_rect(id)).expect("still open");
        assert!((moved.min - first.min - vec2(120.0, 40.0)).length() < 8.0, "{first:?} -> {moved:?}");
        show(&mut app, false);
        // Long enough for the closing fade to end.
        for _ in 0..12 {
            settle(&mut app);
        }
        show(&mut app, true);
        settle(&mut app);
        let again = app.ctx.memory(|m| m.area_rect(id)).expect("open again");
        assert!(centred(again), "{again:?}");
        show(&mut app, false);
    }
}

#[test]
fn about_and_the_statistics_have_no_collapse_triangle() {
    for title in ["About WavCraft", "Sample Statistics", "Amplitude/Loudness Statistics"] {
        let scratch = Scratch::new("dialog-collapse");
        let mut app = with_tone(&scratch);
        (app.show_about, app.stats.show, app.meters.show_stats) =
            (title == "About WavCraft", title == "Sample Statistics", title.starts_with("Amplitude"));
        settle(&mut app);
        let id = Id::new(Some(title));
        let rect = app.ctx.memory(|m| m.area_rect(id)).expect("open");
        // Where the triangle would be.
        let corner = rect.left_top() + vec2(16.0, 16.0);
        drag(&mut app, corner, corner);
        for _ in 0..4 {
            settle(&mut app);
        }
        let after = app.ctx.memory(|m| m.area_rect(id)).expect("still open");
        assert!((after.height() - rect.height()).abs() < 2.0, "{title}: {rect:?} -> {after:?}");
    }
}
