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

fn centred(rect: Rect) -> bool {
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

/// Every dialog the window or the control channel can open, opened in turn.
#[test]
fn every_dialog_opens_in_the_middle_of_a_1280_by_800_window() {
    type Open = Box<dyn Fn(&mut WaveApp)>;
    let ask = |line: String| -> Open {
        Box::new(move |app: &mut WaveApp| {
            let ctx = app.ctx.clone();
            let answer = app.control_request(&line, &ctx);
            assert!(answer.starts_with("OK"), "{line}: {answer}");
        })
    };
    let mut all: Vec<(String, Open)> = Vec::new();
    for page in offered::pref_pages(&PrefPage::ALL, v1::RELEASE) {
        all.push((page.title().to_string(), Box::new(move |a: &mut WaveApp| a.open_preferences_at(page))));
    }
    for e in wavcraft_core::effects::all() {
        all.push((e.id().to_string(), ask(format!("EFFECT_DIALOG {}", e.id()))));
    }
    for g in ["tone", "noise"] {
        all.push((g.to_string(), ask(format!("GENERATE_DIALOG {g}"))));
    }
    for a in ["edit.convertSampleType", "edit.interpretSampleRate", "edit.insertSilence", "view.editTempo", "view.time_display.custom"] {
        all.push((a.to_string(), ask(format!("ACTION {a}"))));
    }
    all.push(("about".into(), ask("ABOUT".into())));
    all.push(("help".into(), ask("HELP shortcuts".into())));
    all.push(("editor".into(), Box::new(|a| a.shortcut_dialog = Some(ShortcutDialog::default()))));
    all.push(("new audio".into(), Box::new(|a| a.new_audio = Some(Default::default()))));
    all.push(("clear history".into(), Box::new(|a| a.confirm_clear_history = true)));
    all.push(("reset".into(), Box::new(|a| a.confirm_reset_prefs = true)));
    all.push(("speech model".into(), Box::new(|a| a.transcript_confirm = Some(true))));
    all.push(("metadata".into(), Box::new(|a| a.metadata_dialog = true)));
    all.push(("sample stats".into(), Box::new(|a| a.stats.show = true)));
    all.push(("loudness stats".into(), Box::new(|a| a.meters.show_stats = true)));
    for (name, open) in all {
        let scratch = Scratch::new("dialog-place");
        let mut app = with_tone(&scratch);
        settle(&mut app);
        let before = windows(&app);
        open(&mut app);
        settle(&mut app);
        let (_, rect) = opened(&app, &before);
        let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
        assert!(screen.contains_rect(rect), "{name}: {rect:?}");
        assert!(centred(rect), "{name}: {rect:?}");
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
