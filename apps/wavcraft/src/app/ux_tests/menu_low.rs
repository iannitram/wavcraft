//! In the smallest window the keys bring every row of every menu into sight (menus-19).

use egui::Key;

use super::Win;
use super::menu_keys::{highlighted, open_menu, press};

/// Press Down through the open list; each highlighted row is whole and inside the window.
/// `inside` runs on each row, to walk its submenu.
fn walk(win: &mut Win, menu: &str, hidden: &mut Vec<String>, inside: bool) {
    let mut first = None;
    for _ in 0..80 {
        press(win, Key::ArrowDown);
        let Some(focus) = win.app.ctx.memory(|m| m.focused()) else { return };
        if first == Some(focus) {
            return;
        }
        first.get_or_insert(focus);
        let label = highlighted(win);
        let r = win.app.ctx.read_response(focus).expect("a drawn row");
        if r.interact_rect.height() < r.rect.height() - 1.0 || r.rect.min.y < -0.5 || r.rect.max.y > win.size.y + 0.5 {
            hidden.push(format!("{menu}: {label} {:?}", r.rect));
        }
        if inside && label.ends_with('⏵') {
            press(win, Key::ArrowRight);
            // A submenu of greyed rows leaves the highlight where it was.
            if win.app.ctx.memory(|m| m.focused()) != Some(focus) {
                walk(win, &format!("{menu} > {label}"), hidden, false);
            }
            press(win, Key::ArrowLeft);
        }
    }
    panic!("{menu}: the list does not come round");
}

#[test]
fn every_row_of_every_menu_scrolls_into_sight() {
    let mut hidden = Vec::new();
    for title in ["File", "Edit", "Multitrack", "Clip", "Effects", "Favorites", "View", "Window", "Video", "Help"] {
        let mut win = Win::with_file("ux-low");
        win.size = egui::vec2(640.0, 360.0);
        win.draw();
        if !win.shows(title) {
            continue;
        }
        open_menu(&mut win, title);
        walk(&mut win, title, &mut hidden, true);
    }
    assert!(hidden.is_empty(), "{}", hidden.join("\n"));
}
