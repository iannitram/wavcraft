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
    let (one, two) = ((settings::Face::Studio, one), (settings::Face::Studio, two));
    assert_eq!(place.follow(one, false, one.1.min, None), Some(one.1.min));
    assert_eq!(place.follow(one, false, one.1.min, None), None, "the same editor");
    assert_eq!(place.follow(two, true, two.1.min, None), None, "pinned");
    place.user_moved();
    assert_eq!(place.follow(one, false, one.1.min, None), None, "dragged, and not drawn yet");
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

/// Pointer to `from`, press, move to `to`, release, at 1280x800.
fn drag(app: &mut WaveApp, from: egui::Pos2, to: egui::Pos2) {
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let steps = [egui::Event::PointerMoved(from), press(from, true), egui::Event::PointerMoved(to), press(to, false)];
    for event in steps {
        frame(app, vec2(1280.0, 800.0), vec![event]);
    }
    frame(app, vec2(1280.0, 800.0), Vec::new());
}

fn click(app: &mut WaveApp, pos: egui::Pos2) {
    drag(app, pos, pos);
}

#[test]
fn a_drag_on_the_gain_text_moves_it() {
    let scratch = Scratch::new("hud-drag-text");
    let mut app = selected(&scratch);
    let from = at(&texts(&settle(&mut app)), "Gain 0.0 dB").center();
    let before = hud_rect(&app);
    drag(&mut app, from, from + vec2(60.0, 80.0));
    assert!((hud_rect(&app).min - before.min - vec2(60.0, 80.0)).length() < 1.5, "{before:?} then {:?}", hud_rect(&app));
}

#[test]
fn hide_unticks_show_hud_and_show_hud_brings_it_back() {
    let scratch = Scratch::new("hud-hide");
    let mut app = selected(&scratch);
    let path = scratch.0.join("settings.txt");
    app.settings_path = Some(path.clone());
    let button = at(&texts(&settle(&mut app)), "Hide").center();
    click(&mut app, button);
    assert!(!app.settings.show_hud, "Hide turns View > Show HUD off");
    assert!(Settings::load(&path).to_text().contains("show_hud = off"), "and that is saved");
    assert!(!texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT));
    // Back through the menu, in a window the size of a small laptop's.
    let view = at(&texts(&settle(&mut app)), "View").center();
    click(&mut app, view);
    let row = at(&texts(&settle(&mut app)), "Show HUD");
    assert!(row.bottom() <= 800.0, "View > Show HUD is below a 1280x800 window: {row:?}");
    click(&mut app, row.center());
    assert!(app.settings.show_hud, "the menu row ticks it");
    assert!(texts(&settle(&mut app)).iter().any(|(t, ..)| t == HINT), "back again");
}
