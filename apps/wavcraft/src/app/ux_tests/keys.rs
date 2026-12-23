//! Which keys reach the file: Ctrl+W, and none while a menu is open.

use egui::{Event, Key, Modifiers};

use super::Win;

/// Press and release a key, as the keyboard would.
fn press(win: &mut Win, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        win.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
    }
    win.draw();
}

/// menus-04: Ctrl+W is File > Close, also with the pointer over a panel.
#[test]
fn ctrl_w_closes_the_file_not_the_panel_under_the_pointer() {
    let mut win = Win::with_file("ux-ctrl-w");
    let over = egui::pos2(500.0, 300.0);
    win.frame(vec![Event::PointerMoved(over)]);
    win.draw();
    assert!(win.app.hover.is_some(), "the pointer is over a panel");
    let before = win.ask("PANELS");
    press(&mut win, Key::W, Modifiers::COMMAND);
    assert!(win.app.editor.is_none() || win.app.confirm_close, "the file is closed, or asks first");
    assert_eq!(win.ask("PANELS"), before, "no panel was hidden");
}

/// menus-19: with a menu open, Up does not pick the left channel.
#[test]
fn an_open_menu_keeps_the_keys_from_the_file() {
    let mut win = Win::with_file("ux-menu-keys");
    let both = win.ask("STATE");
    win.click("#0 View");
    press(&mut win, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(win.ask("STATE"), both, "Up reached the file behind the menu");
    win.ask("UI key Escape");
    press(&mut win, Key::ArrowUp, Modifiers::NONE);
    assert_ne!(win.ask("STATE"), both, "with the menu closed Up picks a channel");
}
