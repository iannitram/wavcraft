//! The amplitude HUD: under windows, in the waveform lane, following the editor, and View >
//! Show HUD.

use egui::{LayerId, Order, Rect, pos2, vec2};

use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

const HINT: &str = "Drag left/right or up/down to change";

fn layer() -> LayerId {
    LayerId::new(Order::Background, egui::Id::new("amplitude-hud"))
}

fn hud_rect(app: &WaveApp) -> Rect {
    app.ctx.memory(|m| m.area_rect("amplitude-hud")).expect("the HUD has a place")
}

/// A window with a selection, so the HUD shows.
fn selected(scratch: &Scratch) -> WaveApp {
    let mut app = with_tone(scratch);
    app.selection = Selection { anchor: 48_000, head: 96_000 };
    app
}

#[test]
fn a_fresh_window_shows_it_only_over_a_selection_and_under_the_ruler() {
    let scratch = Scratch::new("hud-fresh");
    let mut app = with_tone(&scratch);
    assert!(!texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT), "no selection, no HUD");
    app.selection = Selection { anchor: 48_000, head: 96_000 };
    settle(&mut app);
    let (hud, editor) = (hud_rect(&app), app.editor_screen_rect.expect("an editor"));
    assert!(editor.contains_rect(hud), "{hud:?} in {editor:?}");
    assert!(hud.top() >= editor.top() + theme::metrics().ruler_height, "{hud:?} under the ruler of {editor:?}");
}

#[test]
fn panels_are_under_it_and_dialogs_over_it() {
    let scratch = Scratch::new("hud-order");
    let mut app = selected(&scratch);
    settle(&mut app);
    let middle = hud_rect(&app).center();
    assert_eq!(app.ctx.layer_id_at(middle), Some(layer()), "it is over the editor");
    app.show_about = true;
    settle(&mut app);
    let about = app.ctx.memory(|m| m.area_rect(egui::Id::new(Some("About WavCraft")))).expect("About");
    assert!(about.contains(middle), "About covers {middle:?}: {about:?}");
    assert_ne!(app.ctx.layer_id_at(middle), Some(layer()), "About is over the HUD");
}

#[test]
fn it_follows_the_editor_until_it_is_dragged() {
    let scratch = Scratch::new("hud-follow");
    let mut app = selected(&scratch);
    settle(&mut app);
    let first = hud_rect(&app);
    let small = vec2(1000.0, 700.0);
    for _ in 0..4 {
        frame(&mut app, small, Vec::new());
    }
    let editor = app.editor_screen_rect.expect("an editor");
    let expected = hud_place::amplitude_hud_default_rect(editor, app.toolbar_rect, amplitude_hud_size()).min;
    assert!((hud_rect(&app).min - expected).length() < 1.5, "{:?} then {:?}, expected {expected:?}", first, hud_rect(&app));

    let mut place = hud_place::HudPlacement::default();
    let (one, two) = (Rect::from_min_size(pos2(0.0, 0.0), vec2(9.0, 9.0)), Rect::from_min_size(pos2(1.0, 1.0), vec2(9.0, 9.0)));
    assert_eq!(place.follow(one, false, one.min), Some(one.min));
    assert_eq!(place.follow(one, false, one.min), None, "the same editor");
    assert_eq!(place.follow(two, true, two.min), None, "pinned");
    place.user_moved();
    assert_eq!(place.follow(one, false, one.min), None, "dragged");
}

#[test]
fn a_maximised_panel_has_no_hud() {
    let scratch = Scratch::new("hud-max");
    let mut app = selected(&scratch);
    assert!(texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT));
    let ctx = app.ctx.clone();
    assert!(app.control_request("PANEL maximize history", &ctx).starts_with("OK"));
    assert!(!texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT));
}

#[test]
fn hide_unticks_show_hud_and_show_hud_brings_it_back() {
    let scratch = Scratch::new("hud-hide");
    let mut app = selected(&scratch);
    let path = scratch.0.join("settings.txt");
    app.settings_path = Some(path.clone());
    let button = at(&texts(&settle(&mut app)), "Hide").center();
    let press = |pressed| egui::Event::PointerButton { pos: button, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let size = vec2(1280.0, 800.0);
    for events in [vec![egui::Event::PointerMoved(button)], vec![press(true)], vec![press(false)], Vec::new()] {
        frame(&mut app, size, events);
    }
    assert!(!app.settings.show_hud, "Hide turns View > Show HUD off");
    assert!(Settings::load(&path).to_text().contains("show_hud = off"), "and that is saved");
    assert!(!texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT));
    app.set_show_hud(true);
    assert!(texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT), "back again");
    assert!(menus::bar::SHOW_HUD.label() == "Show HUD");
}
