//! What the File, Edit, View, Effects, Window and toolbar rows are.

use wavcraft_core::shortcuts::Shortcut;

use super::Win;
use crate::app::{PrefPage, offered};

/// How this system's menus write `chord` (a Mac shows signs in place of names).
fn keys(chord: &str) -> String {
    Shortcut::parse(chord).expect(chord).text(cfg!(target_os = "macos"))
}

/// menus-02: in a 1280 x 800 window Edit fits whole, and the wheel reaches the end of View.
#[test]
fn the_edit_and_view_menus_reach_their_last_rows_at_1280_by_800() {
    let mut win = Win::with_file("ux-fit");
    win.click("#0 Edit");
    assert!(win.shows("Preferences*"), "Edit reaches Preferences");
    win.ask("UI key Escape");
    win.click("#0 View");
    win.wheel_down("Studio");
    assert!(win.shows("Time Display*") && win.shows("Metadata Panel"), "View reaches its last rows");
}

/// menus-02: the same in a window too low for any of it.
#[test]
fn a_menu_taller_than_the_window_scrolls() {
    let mut win = Win::with_file("ux-scroll");
    win.size = egui::vec2(900.0, 360.0);
    win.draw();
    win.click("#0 View");
    assert!(!win.shows("Metadata Panel"), "the last row starts below the window");
    win.wheel_down("Studio");
    assert!(win.shows("Metadata Panel"), "the wheel reaches it");
}

impl Win {
    /// Turn the wheel to the bottom with the pointer in the open menu, under its row `label`.
    fn wheel_down(&mut self, label: &str) {
        let at = egui::pos2(self.ask_pos(label).x, 250.0);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -4000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(at), wheel]);
        for _ in 0..4 {
            self.draw();
        }
    }

    /// Where the drawn text `label` is.
    fn ask_pos(&mut self, label: &str) -> egui::Pos2 {
        self.ask("UI state");
        let answer = self.ask(&format!("UI find {label}"));
        let mut words = answer.split_whitespace().skip(1).filter_map(|w| w.parse::<f32>().ok());
        egui::pos2(words.next().unwrap_or(0.0), words.next().unwrap_or(0.0))
    }
}

/// menus-01, menus-03, menus-12: no row twice; spectral resolution and scale are in submenus.
#[test]
fn close_and_the_synchronise_rows_are_listed_once() {
    let mut win = Win::with_file("ux-once");
    win.size = egui::vec2(1280.0, 1400.0);
    // The Files panel has a Close button of its own: only the menus' rows are counted.
    win.ask("PANEL close files");
    assert!(!win.shows("Close"), "no Close is on screen before the menu opens");
    win.click("#0 File");
    assert!(win.shows("Close") && !win.shows("#1 Close"));
    win.click("#0 View");
    let sync = "Synchronise Selection Across Files";
    assert!(win.shows(sync) && !win.shows(&format!("#1 {sync}")));
    assert!(!win.shows("Spectral Resolution Up") && !win.shows("Spectral Display: Fully Linear"));
    win.click("Frequency Scale");
    assert!(win.shows("Spectral Display: Fully Linear") && win.shows(&keys("Ctrl+Alt+PageDown")));
}

/// menus-13: the clipboard, zero-crossing and marker rows are in submenus.
#[test]
fn edit_groups_its_long_blocks() {
    let mut win = Win::with_file("ux-groups");
    for (menu, row) in
        [("Set Current Clipboard", "Set Current Clipboard: 5"), ("Zero Crossings", "Zero Crossings: Right Side to Right"), ("Marker", "Add Marker")]
    {
        win.click("#0 Edit");
        assert!(!win.shows(row), "{row} is not in the menu itself");
        win.click(menu);
        assert!(win.shows(row), "{menu} has {row}");
        // Once for the submenu, once for the menu.
        win.ask("UI key Escape");
        win.ask("UI key Escape");
    }
}

/// menus-14: the rows that hold a state are tick boxes and radios.
#[test]
fn view_rows_with_a_state_show_it() {
    let mut win = Win::with_file("ux-state");
    win.click("#0 View");
    win.app.ctx.enable_accesskit();
    let output = win.frame(Vec::new());
    let nodes = output.platform_output.accesskit_update.expect("a tree").nodes;
    for (start, on) in [("Snap to Frames", true), ("Spectral Frequency Display", true), ("Layer Channels", false), ("Stack Channels", true)] {
        let row = nodes.iter().find(|(_, n)| n.label().is_some_and(|l| l.starts_with(start)));
        let toggled = row.and_then(|(_, n)| n.toggled());
        assert_eq!(toggled, Some(egui::accesskit::Toggled::from(on)), "{start}");
    }
}

/// menus-17: rows with a key show it.
#[test]
fn effects_and_snapping_rows_show_their_keys() {
    let mut win = Win::with_file("ux-keys-shown");
    win.click("#0 Effects");
    assert!(win.shows(&keys("Alt+5")), "Match Loudness");
    win.click("Noise Reduction / Restoration");
    assert!(win.shows(&keys("Shift+P")) && win.shows(&keys("Ctrl+Shift+P")));
    win.ask("UI key Escape");
    win.click("#0 Edit");
    win.click("Snapping");
    assert!(win.shows("S"));
}

/// menus-05, menus-07: what a release build leaves out.
#[test]
fn a_release_build_lists_no_empty_page_and_no_test_language() {
    for all in [PrefPage::ALL, PrefPage::MENU] {
        let titles: Vec<&str> = offered::pref_pages(&all, true).into_iter().map(PrefPage::title).collect();
        for out in ["Multitrack", "Multitrack Clips", "Video", "Control Surface", "Effects"] {
            assert!(!titles.contains(&out), "{out}");
        }
        assert_eq!(titles.len(), all.len() - 5);
        assert_eq!(offered::pref_pages(&all, false).len(), all.len());
    }
    assert_eq!(offered::languages(true), ["en"]);
    assert_eq!(offered::languages(false), ["en", "pseudo"]);
}

/// menus-16: unticking a panel behind another tab shows it; unticking the front one closes it.
#[test]
fn the_window_menu_brings_a_back_tab_forward() {
    let mut win = Win::with_file("ux-window");
    assert!(win.ask("PANELS").contains("playlist=1"));
    win.click("#0 Window");
    win.click("Playlist");
    let panels = win.ask("PANELS");
    assert!(panels.contains("playlist=1") && panels.contains("front.right=playlist"), "{panels}");
    assert!(!win.shows("Reset Panel Layout"), "the menu closed to show the panel");
    win.click("#0 Window");
    assert!(win.shows("Reset Panel Layout"));
    win.click("Playlist"); // the menu's entry, drawn over the tab
    let panels = win.ask("PANELS");
    assert!(panels.contains("playlist=0"), "{panels}");
}
