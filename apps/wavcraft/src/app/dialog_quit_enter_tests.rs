//! While the quit question is up Enter presses nothing, so no button is filled for it, not even
//! one with the keyboard (design audit dialogs-18).

use egui::Key;

use super::dialog_enter_tests::{open, press, tab_to};
use super::dialog_keys_tests::marked;
use super::dialog_tests::drag;
use super::ux_probe_tests::{Scratch, settle, texts, with_tone};
use super::*;

/// Put the question up over running work.
fn ask(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    assert!(app.control_request("JOB testslow 30000", &ctx).starts_with("OK"));
    app.quit.asking = true;
    settle(app);
}

#[test]
fn the_quit_question_s_button_with_the_keyboard_is_not_filled() {
    for label in ["Quit and Stop It", "Keep Working"] {
        let scratch = Scratch::new("enter-quit");
        let mut app = with_tone(&scratch);
        ask(&mut app);
        tab_to(&mut app, label);
        assert!(!marked(&mut app, label), "{label}");
        press(&mut app, Key::Enter);
        assert!(app.quit.asking && app.running.is_some(), "{label}: still asked");
    }
}

#[test]
fn a_dialog_behind_the_question_is_not_filled_either() {
    let scratch = Scratch::new("enter-behind-quit");
    let mut app = open(&scratch, "EFFECT_DIALOG amplify");
    tab_to(&mut app, "Apply");
    assert!(marked(&mut app, "Apply"));
    ask(&mut app);
    assert!(!marked(&mut app, "Apply"));
    press(&mut app, Key::Enter);
    assert!(app.effect_dialog.is_some() && app.quit.asking);
}

/// An open list takes Enter for its rows, highlighted or not, so the dialog behind fills no button.
#[test]
fn an_open_list_in_the_dialog_takes_enter_and_the_mark() {
    let scratch = Scratch::new("enter-list");
    let mut app = open(&scratch, "EFFECT_DIALOG amplify");
    assert!(marked(&mut app, "Apply"));
    let drawn = texts(&settle(&mut app));
    let list = drawn.iter().rev().find(|(t, ..)| t == "(Default)").unwrap_or_else(|| panic!("no list: {drawn:?}")).1.center();
    drag(&mut app, list, list);
    settle(&mut app);
    assert!(egui::Popup::is_any_open(&app.ctx));
    assert!(!marked(&mut app, "Apply"), "the list has Enter");
    press(&mut app, Key::Enter);
    assert!(app.effect_dialog.is_some(), "nothing was applied");
    if egui::Popup::is_any_open(&app.ctx) {
        press(&mut app, Key::Escape);
    }
    assert!(app.effect_dialog.is_some() && !egui::Popup::is_any_open(&app.ctx));
    assert!(marked(&mut app, "Apply"), "and gives it back");
    press(&mut app, Key::Enter);
    assert!(app.effect_dialog.is_none(), "applied");
}
