//! The keys of an open menu with a cut-off menu, the mouse and a right-click menu (menus-19).

use egui::{Event, Key, Modifiers, Pos2, Shape};

use super::Win;
use super::menu_keys::{any_menu, highlighted, open_menu, press, walk_to};

/// A menu taller than the window scrolls to the highlighted row.
#[test]
fn a_cut_off_menu_scrolls_to_the_row() {
    let mut win = Win::with_file("ux-reveal");
    win.size = egui::vec2(900.0, 360.0);
    win.draw();
    open_menu(&mut win, "Edit");
    press(&mut win, Key::ArrowUp);
    let focus = win.app.ctx.memory(|m| m.focused()).expect("a highlighted row");
    let r = win.app.ctx.read_response(focus).expect("drawn");
    assert!(r.interact_rect.height() >= r.rect.height() - 1.0, "{:?} of {:?}", r.interact_rect, r.rect);
    assert!(r.rect.max.y <= 360.0, "{:?}", r.rect);
}

/// A pointer resting on the menu does not shut the submenu the keys opened, and still works after.
#[test]
fn the_mouse_and_the_keys_share_a_menu() {
    let mut win = Win::with_file("ux-mouse-keys");
    open_menu(&mut win, "Edit");
    press(&mut win, Key::ArrowDown);
    let id = win.app.ctx.memory(|m| m.focused()).expect("a row");
    let rest: Pos2 = win.app.ctx.read_response(id).expect("drawn").rect.center();
    win.frame(vec![Event::PointerMoved(rest)]);
    win.draw();
    walk_to(&mut win, Key::ArrowDown, "Set Current Clipboard");
    press(&mut win, Key::ArrowRight);
    assert!(win.shows("Set Current Clipboard: 5"));
    win.click("#0 View");
    assert!(win.shows("Show HUD"), "a click still opens a menu");
}

/// A right-click menu is walked the same way, and Left and Right leave it where it is.
#[test]
fn a_right_click_menu_is_walked_too() {
    let mut win = Win::with_file("ux-context");
    let pos = egui::pos2(500.0, 300.0);
    let button = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
    win.frame(vec![Event::PointerMoved(pos), button(true)]);
    win.frame(vec![button(false)]);
    win.draw();
    assert!(any_menu(&win), "the menu opened");
    let both = win.ask("STATE");
    press(&mut win, Key::ArrowDown);
    let first = highlighted(&mut win);
    press(&mut win, Key::ArrowDown);
    assert!(!first.is_empty() && highlighted(&mut win) != first);
    press(&mut win, Key::ArrowLeft);
    assert!(any_menu(&win));
    assert_eq!(win.ask("STATE"), both);
    press(&mut win, Key::Escape);
    assert!(!any_menu(&win));
}

/// The highlighted row has an edge in the accent colour, and only that row.
#[test]
fn the_highlighted_row_is_outlined() {
    let mut win = Win::with_file("ux-outline");
    open_menu(&mut win, "Edit");
    press(&mut win, Key::ArrowDown);
    let row = win.app.ctx.memory(|m| m.focused()).expect("a row");
    let rect = win.app.ctx.read_response(row).expect("drawn").rect;
    let width = crate::theme::metrics().line_width * 2.0;
    let edges: Vec<_> = win
        .frame(Vec::new())
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Rect(r) if r.stroke.width == width && r.stroke.color == crate::theme::pal().accent => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(edges, [rect]);
}
