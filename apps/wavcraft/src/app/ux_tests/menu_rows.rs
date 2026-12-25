//! What the menus and the toolbar list and where: the audit's menus-18, menus-24, menus-27 and menus-31.

use super::Win;
use egui::{Event, Pos2, Shape};
use wavcraft_core::actions::ActionId;
use wavcraft_core::settings::{Face, LayoutStyle};
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};

/// A chord as this platform writes it.
fn keys(chord: &str) -> String {
    Shortcut::parse(chord).expect(chord).text(cfg!(target_os = "macos"))
}

type Placed = Vec<(String, egui::Rect)>;
/// Every drawn text with its rectangle.
fn drawn(win: &mut Win) -> Placed {
    fn walk(shape: &Shape, texts: &mut Placed) {
        match shape {
            Shape::Text(t) => texts.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    win.frame(Vec::new()).shapes.iter().for_each(|s| walk(&s.shape, &mut texts));
    texts
}

/// The rectangle of the text `label`, the last drawn (a menu lies over the window).
fn at(texts: &[(String, egui::Rect)], label: &str) -> egui::Rect {
    texts.iter().rev().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no text {label:?}")).1
}

/// menus-24, faces-28: the key stands apart, in the right-hand column.
#[test]
fn open_and_the_workspaces_keep_their_keys_in_the_key_column() {
    let mut win = Win::with_file("ux-key-column");
    win.click("#0 File");
    let texts = drawn(&mut win);
    assert!((at(&texts, &keys("Ctrl+O")).max.x - at(&texts, &keys("Ctrl+S")).max.x).abs() < 1.0);
    win.ask("UI key Escape");
    win.click("#0 Window");
    win.click("Workspace");
    let texts = drawn(&mut win);
    let (one, two) = (at(&texts, &keys("Alt+Shift+1")), at(&texts, &keys("Alt+Shift+2")));
    assert!((one.max.x - two.max.x).abs() < 1.0, "{one:?} {two:?}");
    assert!(one.min.x > at(&texts, "Default").max.x);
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
    assert!(drawn(&mut win).iter().any(|(t, _)| *t == tip), "{tip}");
}

/// menus-31: one Play in each face and layout, with Record to be had.
#[test]
fn play_and_record_stay_on_screen_in_every_face_and_layout() {
    for face in [Face::Studio, Face::Podcast] {
        let mut win = Win::with_file("ux-play");
        win.app.face = face;
        win.draw();
        let texts = drawn(&mut win);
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
