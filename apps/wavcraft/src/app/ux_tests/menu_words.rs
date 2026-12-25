//! The words in the menus: title case (menus-28) and full column names (menus-29).

use egui::{Event, Modifiers, PointerButton, pos2};
use wavcraft_core::actions;
use wavcraft_core::statusbar::StatusField;
use wavcraft_core::view::AmpScale;

use super::Win;

/// Words that stay small inside a title, and units.
const SMALL: [&str; 16] = ["a", "and", "as", "at", "by", "for", "from", "in", "into", "of", "on", "the", "to", "dB", "fps", "kHz"];

/// Rows that are not titles: a note, two number boxes of the toolbar and the sample types.
const NOT_TITLES: [&str; 5] = ["FLAC takes 16 or 24 bit; it uses 24 bit for the others.", "vol ", " bar count-in", "32-bit integer", "32-bit float"];

/// Whether every word of `label` starts with a capital, a figure or a sign.
fn titled(label: &str) -> bool {
    let words = label.split_whitespace().map(|w| w.trim_matches(['(', ')', ',', '.', '…', ':']));
    // "mm:ss.ddd" and the like are patterns, not words.
    let mut words = words.filter(|w| !w.is_empty() && !w.contains(':'));
    let lower = |w: &str| w.starts_with(char::is_lowercase);
    !words.next().is_some_and(lower) && words.all(|w| !lower(w) || SMALL.contains(&w))
}

#[test]
fn every_fixed_menu_row_is_a_title() {
    let mut labels = crate::menus::inventory::bar_labels(false);
    labels.extend(StatusField::ALL.iter().map(|f| f.label()));
    labels.extend(AmpScale::ALL.iter().map(|s| s.menu().to_string()));
    labels.extend(actions::TABLE.iter().map(|a| a.menu.to_string()));
    let odd: Vec<&String> = labels.iter().filter(|l| !titled(l) && !NOT_TITLES.contains(&l.as_str())).collect();
    assert!(odd.is_empty(), "{odd:?}");
}

/// The right-click menus of the status bar and of a Zoom panel preset, and a changed workspace.
#[test]
fn right_click_menus_and_a_changed_workspace_are_in_title_case() {
    let mut win = Win::with_file("ux-title-context");
    let pos = pos2(1100.0, win.size.y - 10.0);
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
    win.frame(vec![Event::PointerMoved(pos), button(true)]);
    win.frame(vec![button(false)]);
    win.draw();
    assert!(win.shows("Show in the Status Bar") && win.shows("File Name") && win.shows("File Size (Uncompressed)"));
    win.ask("UI key Escape");
    win.ask("PANEL close rack");
    win.click("Zoom");
    assert!(win.ask("UI rclick 30 s").starts_with("OK"));
    assert!(win.shows("Set from Current View"));
    win.ask("UI key Escape");
    win.click("#0 Window");
    win.click("Workspace");
    assert!(win.shows("Default (Changed)"));
}

/// menus-29.
#[test]
fn the_files_columns_menu_names_its_columns_in_full() {
    let mut win = Win::with_file("ux-columns");
    win.ask("DIVIDER drag left 250 0");
    win.click("Files");
    win.click("Columns");
    assert!(win.shows("Unsaved") && win.shows("Channels"));
}

#[test]
fn menu_rows_are_in_title_case() {
    let mut win = Win::with_file("ux-title-case");
    win.size = egui::vec2(1280.0, 1400.0);
    win.draw();
    win.click("#0 View");
    assert!(win.shows("Frequency Scale") && win.shows("Spectral Display") && win.shows("Metadata Panel"));
    win.click("Spectral Display");
    assert!(win.shows("Resolution Up") && win.shows("Blackman-Harris") && !win.shows("hann"));
    (0..2).for_each(|_| _ = win.ask("UI key Escape"));
    win.click("Markers");
    win.click("Columns");
    assert!(win.shows("Description") && !win.shows("description"));
}
