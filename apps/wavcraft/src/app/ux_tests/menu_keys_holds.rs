//! What an open list or menu keeps hold of: a combo box list scrolls to the row, a submenu shuts
//! when the highlight leaves it, a text field keeps its keys and the mouse takes the highlight over.

use egui::{Event, Key, Pos2};

use super::super::l5_5_find_tests::write_wav;
use super::Win;
use super::menu_keys::{any_menu, highlighted, open_menu, press, walk_to};

/// The Effects Rack on screen.
fn with_rack(name: &str) -> Win {
    let mut win = Win::with_file(name);
    win.app.set_panel("rack", true);
    win.app.layout.activate("rack");
    win.draw();
    win
}

#[test]
fn a_combo_box_list_scrolls_to_the_highlighted_row() {
    let mut win = with_rack("ux-combo");
    win.click("#0 (empty)");
    assert!(any_menu(&win), "the list opened");
    for step in 0..12 {
        press(&mut win, Key::ArrowDown);
        let focus = win.app.ctx.memory(|m| m.focused()).expect("a highlighted row");
        let r = win.app.ctx.read_response(focus).expect("drawn");
        assert!(r.interact_rect.height() >= r.rect.height() - 1.0, "step {step}: {:?} of {:?}", r.interact_rect, r.rect);
    }
}

#[test]
fn down_in_the_parent_menu_shuts_the_open_submenu() {
    let mut win = Win::with_file("ux-shut-sub");
    open_menu(&mut win, "Edit");
    win.click("Set Current Clipboard");
    assert!(win.shows("Set Current Clipboard: 5"), "the mouse opened the submenu");
    press(&mut win, Key::ArrowDown);
    assert!(!win.shows("Set Current Clipboard: 5"), "the submenu is gone");
    let row = highlighted(&mut win);
    assert!(!row.is_empty() && !row.starts_with("Set Current Clipboard"), "the next row: {row:?}");
}

#[test]
fn a_text_field_in_a_menu_keeps_its_keys() {
    let mut win = with_rack("ux-menu-field");
    win.app.rack.config.set_slot(0, "amplify", None).expect("a slot");
    win.draw();
    win.click("#0 ...");
    win.click("preset name");
    let text = |t: &str| vec![Event::Text(t.to_string())];
    win.frame(text("ab"));
    win.draw();
    press(&mut win, Key::ArrowLeft);
    win.frame(text("c"));
    win.draw();
    assert!(win.shows("acb"), "Left moved the caret");
    assert!(any_menu(&win));
}

#[test]
fn the_mouse_takes_the_highlight_from_the_keys() {
    let mut win = Win::with_file("ux-mouse-takes");
    open_menu(&mut win, "View");
    press(&mut win, Key::ArrowDown);
    assert_eq!(highlighted(&mut win), "Studio");
    let hud = win.ask("UI find Show HUD");
    let mut words = hud.split_whitespace().skip(1).map(|w| w.parse::<f32>().expect("a point"));
    let pos = Pos2::new(words.next().expect("x"), words.next().expect("y"));
    win.frame(vec![Event::PointerMoved(pos)]);
    win.draw();
    assert_eq!(highlighted(&mut win), "", "one highlight at a time");
    let before = win.app.settings.show_hud;
    press(&mut win, Key::Enter);
    assert_ne!(win.app.settings.show_hud, before, "Enter runs the row under the pointer");
}

/// menus-28: the words of the rows that were renamed.
#[test]
fn an_imported_files_menu_and_a_tabs_menu_use_the_new_words() {
    let mut win = Win::with_file("ux-renamed");
    let wav = win.dir.join("later.wav");
    write_wav(&wav);
    let answer = win.ask(&format!("IMPORT {}", wav.display()));
    assert!(answer.starts_with("OK"), "{answer}");
    win.ask("DIVIDER drag left 250 0");
    win.click("Files");
    win.ask("UI state");
    let answer = win.ask("UI rclick later.wav");
    assert!(answer.starts_with("OK"), "{answer}");
    assert!(win.shows("Open This File") && win.shows("Remove from the List"));
    press(&mut win, Key::Escape);
    assert!(win.ask("UI rclick History").starts_with("OK"));
    assert!(win.shows("Undock Panel (Float)"));
    walk_to(&mut win, Key::ArrowDown, "Undock Panel (Float)");
}
