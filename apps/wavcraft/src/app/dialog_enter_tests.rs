//! The filled button against what a real Enter press does (design audit dialogs-18): typing in a
//! value field, a widget reached with Tab, and a field of several lines behind the dialog.

use egui::{Event, Key, Modifiers};

use super::dialog_keys_tests::marked;
use super::dialog_tests::{SCREEN, drag};
use super::ux_probe_tests::{Scratch, frame, settle, texts, with_tone};
use super::*;

pub(super) fn press(app: &mut WaveApp, key: Key) {
    let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(app, SCREEN, vec![event]);
    settle(app);
}

/// One press of Tab, in a single frame.
fn tab(app: &mut WaveApp) {
    let event = Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(app, SCREEN, vec![event]);
}

/// Press Tab until the widget around the last drawn `label` has the keyboard.
pub(super) fn tab_to(app: &mut WaveApp, label: &str) {
    for _ in 0..200 {
        let drawn = texts(&frame(app, SCREEN, Vec::new()));
        let at = drawn.iter().rev().find(|(t, ..)| t == label).unwrap_or_else(|| panic!("no {label}: {drawn:?}")).1;
        let focused = app.ctx.memory(|m| m.focused()).and_then(|id| app.ctx.read_response(id));
        // A checkbox's label is inside its rectangle, as a button's is.
        if focused.is_some_and(|r| r.rect.width() < 400.0 && r.rect.contains(at.center())) {
            return;
        }
        tab(app);
    }
    panic!("Tab never reached {label}");
}

/// Press Tab until a value or text field has the keyboard: it is being typed in.
fn tab_to_a_field(app: &mut WaveApp) {
    for _ in 0..200 {
        if app.ctx.text_edit_focused() {
            return;
        }
        tab(app);
    }
    panic!("Tab never reached a field");
}

pub(super) fn open(scratch: &Scratch, line: &str) -> WaveApp {
    let mut app = with_tone(scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request(line, &ctx).starts_with("OK"), "{line}");
    settle(&mut app);
    app
}

/// Each effect dialog that draws its own row: how to open it, a checkbox or radio button in it,
/// and the button that confirms.
const EFFECTS: [(&str, &str); 3] = [
    ("EFFECT_DIALOG amplify", "Link Sliders"),
    ("EFFECT_DIALOG parametric_eq", "Ultra-Quiet"),
    ("EFFECT_DIALOG normalize", "Normalize All Channels Equally"),
];

#[test]
fn a_value_being_typed_leaves_apply_filled_and_enter_applies() {
    for (line, _) in EFFECTS {
        let scratch = Scratch::new("enter-field");
        let mut app = open(&scratch, line);
        tab_to_a_field(&mut app);
        assert!(marked(&mut app, "Apply"), "{line}");
        press(&mut app, Key::Enter);
        assert!(app.effect_dialog.is_none(), "{line}: applied");
    }
}

#[test]
fn a_focused_checkbox_or_close_takes_enter_from_apply() {
    for (line, check) in EFFECTS {
        for (label, closes) in [(check, false), ("Close", true)] {
            let scratch = Scratch::new("enter-taken");
            let mut app = open(&scratch, line);
            tab_to(&mut app, label);
            assert!(!marked(&mut app, "Apply"), "{line}: {label}");
            press(&mut app, Key::Enter);
            assert_eq!(app.effect_dialog.is_none(), closes, "{line}: {label}");
            assert!(app.running.is_none(), "{line}: {label}: nothing was applied");
        }
        let scratch = Scratch::new("enter-own");
        let mut app = open(&scratch, line);
        tab_to(&mut app, "Apply");
        assert!(marked(&mut app, "Apply"), "{line}: its own");
        press(&mut app, Key::Enter);
        assert!(app.effect_dialog.is_none(), "{line}: applied");
    }
}

/// The marker description in the Markers panel and the coding history in the Metadata panel.
#[test]
fn a_field_of_several_lines_behind_the_dialog_keeps_enter() {
    for label in ["Description", "Coding history"] {
        let scratch = Scratch::new("enter-lines");
        let mut app = with_tone(&scratch);
        let ctx = app.ctx.clone();
        let line = |app: &mut WaveApp, line: &str| assert!(app.control_request(line, &ctx).starts_with("OK"), "{line}");
        if label == "Description" {
            line(&mut app, "ACTION marker.add");
            line(&mut app, "PANEL activate markers");
            let row = texts(&settle(&mut app)).iter().find(|(t, ..)| t == "Marker 01").expect("its row").1.center();
            drag(&mut app, row, row);
        } else {
            app.show_metadata = true;
        }
        line(&mut app, "EFFECT_DIALOG amplify");
        let drawn = texts(&settle(&mut app));
        let below = drawn.iter().rev().find(|(t, ..)| t == label).unwrap_or_else(|| panic!("{drawn:?}")).1;
        let field = below.left_bottom() + egui::vec2(20.0, 14.0);
        drag(&mut app, field, field);
        settle(&mut app);
        assert!(app.ctx.text_edit_focused() && !marked(&mut app, "Apply"), "{label}");
        press(&mut app, Key::Enter);
        assert!(app.effect_dialog.is_some(), "{label}: Enter was a new line");
    }
}

#[test]
fn a_generator_s_ok_is_filled_unless_another_button_has_the_keyboard() {
    // Reached with Tab, whether OK is filled, and what Enter then does: the tone goes in.
    for (label, fill, inserts, closes) in [("Cancel", false, false, true), ("Preview", false, false, false), ("Reset", true, true, true)] {
        let scratch = Scratch::new("enter-generator");
        let mut app = open(&scratch, "GENERATE_DIALOG tone");
        let length = |a: &WaveApp| a.editor.as_ref().map_or(0, |e| e.history.current().len_frames());
        let before = length(&app);
        tab_to(&mut app, label);
        assert_eq!(marked(&mut app, "OK"), fill, "{label}");
        press(&mut app, Key::Enter);
        while app.running.is_some() {
            settle(&mut app);
        }
        assert_eq!(length(&app) > before, inserts, "{label}");
        assert_eq!(app.effect_dialog.is_none(), closes, "{label}");
    }
    let scratch = Scratch::new("enter-generator-field");
    let mut app = open(&scratch, "GENERATE_DIALOG tone");
    tab_to_a_field(&mut app);
    assert!(marked(&mut app, "OK"));
    press(&mut app, Key::Enter);
    assert!(app.effect_dialog.is_none());
}
