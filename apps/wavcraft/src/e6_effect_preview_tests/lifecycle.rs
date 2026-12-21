//! Lifecycle tests for E6.2 `EFFECT_DIALOG PREVIEW` start, stop, and dialog dismissal.

use super::{Scratch, a_loaded_window, a_window, ask, field, silent_child};

#[test]
fn e6_effect_preview_starts_and_stops() {
    if silent_child("app::e6_effect_preview_tests::lifecycle::e6_effect_preview_starts_and_stops") {
        return;
    }
    let scratch = Scratch::new("starts");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    let before = ask(&mut app, "STATE");
    let (steps, undo) = (field(&before, "steps"), field(&before, "undo"));
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    assert!(app.effect_preview.as_ref().is_some_and(|p| p.is_running()));
    assert_eq!(app.effect_preview.as_ref().and_then(|p| p.error()), None);
    let during = ask(&mut app, "STATE");
    assert_eq!(field(&during, "steps"), steps);
    assert_eq!(field(&during, "undo"), undo);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=0");
    assert!(app.effect_preview.is_none());
    assert_eq!(field(&ask(&mut app, "STATE"), "steps"), steps);
}

#[test]
fn e6_effect_preview_needs_an_open_effect_dialog() {
    if silent_child("app::e6_effect_preview_tests::lifecycle::e6_effect_preview_needs_an_open_effect_dialog") {
        return;
    }
    let scratch = Scratch::new("needs");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "ERR no effect dialog is open");
    assert!(app.effect_preview.is_none());
    assert_eq!(ask(&mut app, "GENERATE_DIALOG tone"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "ERR no effect dialog is open");
    assert!(app.effect_preview.is_none());
}

#[test]
fn e6_effect_preview_stops_when_the_dialog_closes() {
    if silent_child("app::e6_effect_preview_tests::lifecycle::e6_effect_preview_stops_when_the_dialog_closes") {
        return;
    }
    let scratch = Scratch::new("closes");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    assert!(app.effect_preview.is_some());
    assert!(ask(&mut app, "EFFECT_DIALOG CANCEL").starts_with("OK"));
    assert!(app.effect_preview.is_none());
}

#[test]
fn e6_effect_preview_stops_when_another_dialog_opens() {
    if silent_child("app::e6_effect_preview_tests::lifecycle::e6_effect_preview_stops_when_another_dialog_opens") {
        return;
    }
    let scratch = Scratch::new("another");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    assert_eq!(ask(&mut app, "GENERATE_DIALOG tone"), "OK");
    assert!(app.effect_preview.is_none(), "the Amplify worker is gone");
    assert!(!app.player.has_monitor());
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "ERR no effect dialog is open");
}
