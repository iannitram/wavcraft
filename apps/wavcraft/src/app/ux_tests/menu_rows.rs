//! What the menus and the toolbar list and where: the audit's menus-18 and menus-23 to menus-31.

use super::Win;
use egui::{Event, Pos2, Shape};
use wavcraft_core::actions::ActionId;
use wavcraft_core::settings::{Face, LayoutStyle};
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};

/// A chord as this platform writes it.
fn keys(chord: &str) -> String {
    Shortcut::parse(chord).expect(chord).text(cfg!(target_os = "macos"))
}

type Placed<T> = Vec<(T, egui::Rect)>;
/// Every drawn text with its rectangle, and the y of every level line, on the topmost layers.
fn drawn(win: &mut Win) -> (Placed<String>, Placed<f32>) {
    fn walk(shape: &Shape, texts: &mut Vec<(String, egui::Rect)>, lines: &mut Vec<(f32, egui::Rect)>) {
        match shape {
            Shape::Text(t) => texts.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            Shape::LineSegment { points: [a, b], .. } if a.y == b.y => lines.push((a.y, egui::Rect::from_two_pos(*a, *b))),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts, lines)),
            _ => {}
        }
    }
    let (mut texts, mut lines) = (Vec::new(), Vec::new());
    win.frame(Vec::new()).shapes.iter().for_each(|s| walk(&s.shape, &mut texts, &mut lines));
    (texts, lines)
}

/// The rectangle of the text `label`, the last drawn (a menu lies over the window).
fn at(texts: &[(String, egui::Rect)], label: &str) -> egui::Rect {
    texts.iter().rev().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no text {label:?}")).1
}

#[test]
fn the_file_menu_is_grouped_and_never_doubles_a_separator() {
    let mut win = Win::with_file("ux-file-order");
    win.size = egui::vec2(1280.0, 1400.0);
    win.draw();
    win.click("#0 File");
    let (texts, lines) = drawn(&mut win);
    let order = [
        "Open…",
        "Open Recent",
        "New",
        "Close",
        "Close All",
        "Save",
        "Save As…",
        "Save Selection As…",
        "Save All",
        "Sample Type on Save",
        "Import",
        "Export",
        "Run Script…",
        "New Recording…",
        "Quit",
    ];
    let ys: Vec<f32> = order.iter().map(|l| at(&texts, l).center().y).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    let (open, quit) = (at(&texts, "Open…"), at(&texts, "Quit"));
    let mut rules: Vec<f32> = lines
        .iter()
        .filter(|(y, r)| *y > open.center().y && *y < quit.center().y && r.min.x < open.max.x && r.width() > 100.0)
        .map(|l| l.0)
        .collect();
    rules.sort_by(f32::total_cmp);
    let has_row = |a: f32, b: f32| texts.iter().any(|(_, r)| r.min.x < open.max.x + 20.0 && r.center().y > a && r.center().y < b);
    assert!(rules.windows(2).all(|w| has_row(w[0], w[1])), "two separators together: {rules:?}");
    for (above, below) in [("New", "Close"), ("Close All", "Save"), ("Sample Type on Save", "Import"), ("Export", "Run Script…")] {
        let (a, b) = (at(&texts, above).center().y, at(&texts, below).center().y);
        assert!(rules.iter().any(|y| *y > a && *y < b), "no separator between {above} and {below}");
    }
}

/// menus-24, faces-28: the key stands apart, in the right-hand column.
#[test]
fn open_and_the_workspaces_keep_their_keys_in_the_key_column() {
    let mut win = Win::with_file("ux-key-column");
    win.click("#0 File");
    let (texts, _) = drawn(&mut win);
    assert!((at(&texts, &keys("Ctrl+O")).max.x - at(&texts, &keys("Ctrl+S")).max.x).abs() < 1.0);
    win.ask("UI key Escape");
    win.click("#0 Window");
    win.click("Workspace");
    let (texts, _) = drawn(&mut win);
    let (one, two) = (at(&texts, &keys("Alt+Shift+1")), at(&texts, &keys("Alt+Shift+2")));
    assert!((one.max.x - two.max.x).abs() < 1.0, "{one:?} {two:?}");
    assert!(one.min.x > at(&texts, "Default").max.x);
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

/// menus-29.
#[test]
fn the_files_columns_menu_names_its_columns_in_full() {
    let mut win = Win::with_file("ux-columns");
    win.ask("DIVIDER drag left 250 0");
    win.click("Files");
    win.click("Columns");
    assert!(win.shows("Unsaved") && win.shows("Channels"));
}

/// menus-27: the tab's menu writes Maximize's key as it is bound, in the key column.
#[test]
fn the_panel_tab_menu_follows_the_keymap() {
    let mut win = Win::with_file("ux-tab-keys");
    let command = Command::Action(ActionId::WindowMaximizePanel);
    win.app.keymap = Keymap::with_overrides(&[(Shortcut::parse("F7").expect("F7"), command)]).expect("a keymap");
    win.ask("UI state");
    assert!(win.ask("UI rclick History").starts_with("OK"));
    assert!(win.shows("Move to Left") && win.shows("Move to Bottom"), "title case in the tab menu");
    assert!(win.shows("Maximize") && win.shows("F7") && !win.shows("Maximize (`)"));
}

/// menus-18: the hover text names the key.
#[test]
fn a_toolbar_button_names_its_key_on_hover() {
    let mut win = Win::with_file("ux-tip");
    win.ask("UI state");
    let answer = win.ask("UI find Save");
    let mut words = answer.split_whitespace().skip(1).map(|w| w.parse::<f32>().expect("a point"));
    let pos = Pos2::new(words.next().expect("x"), words.next().expect("y"));
    win.frame(vec![Event::PointerMoved(pos)]);
    for _ in 0..90 {
        win.frame(Vec::new());
    }
    let tip = format!("Save ({})", keys("Ctrl+S"));
    assert!(drawn(&mut win).0.iter().any(|(t, _)| *t == tip), "{tip}");
}

/// menus-31: one Play in each face and layout, with Record to be had.
#[test]
fn play_and_record_stay_on_screen_in_every_face_and_layout() {
    for face in [Face::Studio, Face::Podcast] {
        let mut win = Win::with_file("ux-play");
        win.app.face = face;
        win.draw();
        let texts = drawn(&mut win).0;
        assert!(!texts.iter().any(|(t, _)| t == "Play/Stop"), "{face:?}");
        let [play, record, metronome] = ["▶ Play", "● Record", "Metronome"].map(|label| at(&texts, label));
        assert!(play.max.x < record.min.x && record.max.x < metronome.min.x, "Record is beside Play");
        win.app.settings.layout_style = LayoutStyle::Workbench;
        win.draw();
        assert!(win.shows("▶"), "{face:?}: the Workbench transport has Play");
        // Record there is a painted red dot, with no text.
        let m = crate::theme::metrics();
        let (dot, red) = ((m.control_height * 0.34).max(m.space_s), crate::theme::pal().alert);
        let shapes = win.frame(Vec::new()).shapes;
        let record = shapes.iter().any(|s| matches!(&s.shape, Shape::Circle(c) if c.radius == dot && c.fill == red));
        assert!(record, "{face:?}: and Record");
    }
}
