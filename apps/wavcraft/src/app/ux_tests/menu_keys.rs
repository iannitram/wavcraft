//! An open menu is walked with real key presses through whole frames (menus-19).

use egui::{Event, Key, Modifiers};

use super::Win;

/// Press and release a key, then let the menus settle.
pub(super) fn press(win: &mut Win, key: Key) {
    for pressed in [true, false] {
        win.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]);
    }
    win.draw();
}

/// The text of the highlighted row.
pub(super) fn highlighted(win: &mut Win) -> String {
    win.app.ctx.enable_accesskit();
    let focus = win.app.ctx.memory(|m| m.focused());
    let output = win.frame(Vec::new());
    let Some(focus) = focus else { return String::new() };
    let nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
    let node = nodes.iter().find(|(id, _)| *id == focus.accesskit_id());
    node.and_then(|(_, n)| n.label().or_else(|| n.value())).unwrap_or_default().to_string()
}

/// Press `key` until the highlight is on a row starting with `label`.
pub(super) fn walk_to(win: &mut Win, key: Key, label: &str) {
    for _ in 0..60 {
        press(win, key);
        if highlighted(win).starts_with(label) {
            return;
        }
    }
    panic!("no row {label:?}; last {:?}", highlighted(win));
}

pub(super) fn open_menu(win: &mut Win, label: &str) {
    win.click(&format!("#0 {label}"));
}

pub(super) fn any_menu(win: &Win) -> bool {
    egui::Popup::is_any_open(&win.app.ctx)
}

#[test]
fn down_and_up_walk_the_enabled_rows_and_wrap() {
    let mut win = Win::with_file("ux-walk");
    open_menu(&mut win, "View");
    let state = win.ask("STATE");
    press(&mut win, Key::ArrowDown);
    assert_eq!(highlighted(&mut win), "Studio");
    press(&mut win, Key::ArrowDown);
    assert_eq!(highlighted(&mut win), "Podcast");
    press(&mut win, Key::ArrowUp);
    press(&mut win, Key::ArrowUp);
    let last = highlighted(&mut win);
    assert!(!last.is_empty() && last != "Studio" && last != "Podcast", "wraps to the last row: {last:?}");
    press(&mut win, Key::ArrowDown);
    assert_eq!(highlighted(&mut win), "Studio", "and back to the first");
    assert_eq!(win.ask("STATE"), state, "no key reached the file");
}

/// File > Save is greyed with no file open, so Down passes it.
#[test]
fn greyed_rows_are_passed_over() {
    let mut win = Win::empty("ux-greyed");
    open_menu(&mut win, "File");
    let mut seen = Vec::new();
    for _ in 0..30 {
        press(&mut win, Key::ArrowDown);
        seen.push(highlighted(&mut win));
    }
    assert!(seen.iter().any(|r| r.starts_with("Open")), "{seen:?}");
    assert!(!seen.iter().any(|r| r.starts_with("Save") || r.starts_with("Close")), "{seen:?}");
}

#[test]
fn right_opens_a_submenu_left_and_escape_close_one_level() {
    let mut win = Win::with_file("ux-sub");
    open_menu(&mut win, "Edit");
    walk_to(&mut win, Key::ArrowDown, "Set Current Clipboard");
    press(&mut win, Key::ArrowRight);
    assert!(win.shows("Set Current Clipboard: 5"), "the submenu is open");
    let first = highlighted(&mut win);
    assert!(first.ends_with("Set Current Clipboard: 1") || first.contains("Set Current Clipboard: 1 "), "{first}");
    press(&mut win, Key::ArrowLeft);
    assert!(!win.shows("Set Current Clipboard: 5"), "Left closes it");
    assert!(highlighted(&mut win).starts_with("Set Current Clipboard ⏵"));
    press(&mut win, Key::Enter);
    assert!(win.shows("Set Current Clipboard: 5"), "Enter opens a submenu too");
    press(&mut win, Key::Escape);
    assert!(!win.shows("Set Current Clipboard: 5") && any_menu(&win), "Esc closes one level");
    press(&mut win, Key::Escape);
    assert!(!any_menu(&win), "and then the menu");
}

/// Zero Crossings holds only greyed rows without a selection: Left still closes it.
#[test]
fn a_submenu_of_greyed_rows_closes_again() {
    let mut win = Win::with_file("ux-sub-greyed");
    open_menu(&mut win, "Edit");
    walk_to(&mut win, Key::ArrowDown, "Zero Crossings");
    press(&mut win, Key::ArrowRight);
    assert!(win.shows("Zero Crossings: Right Side to Right"));
    press(&mut win, Key::ArrowLeft);
    assert!(!win.shows("Zero Crossings: Right Side to Right") && any_menu(&win));
    assert!(highlighted(&mut win).starts_with("Zero Crossings"));
}

#[test]
fn left_and_right_go_to_the_neighbouring_menu() {
    let mut win = Win::with_file("ux-bar-keys");
    open_menu(&mut win, "File");
    press(&mut win, Key::ArrowLeft);
    assert!(win.shows("About WavCraft…"), "Left of File is the last menu");
    press(&mut win, Key::ArrowRight);
    assert!(win.shows("Open Append"), "and Right comes back");
    press(&mut win, Key::ArrowRight);
    assert!(win.shows("Set Current Clipboard") && !win.shows("Open Append"), "then Edit");
}

#[test]
fn enter_runs_the_row_closes_the_menu_and_gives_the_keys_back() {
    let mut win = Win::with_file("ux-enter");
    assert!(win.app.settings.show_hud);
    let both = win.ask("STATE");
    open_menu(&mut win, "View");
    walk_to(&mut win, Key::ArrowDown, "Show HUD");
    press(&mut win, Key::Enter);
    assert!(!win.app.settings.show_hud, "the row ran");
    assert!(!any_menu(&win), "the menu closed");
    assert_eq!(win.ask("STATE"), both);
    press(&mut win, Key::ArrowUp);
    assert_ne!(win.ask("STATE"), both, "Up picks a channel again");
}
