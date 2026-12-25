//! Who Esc is for (design audit dialogs-18): an open drop-down list and a panel's text field take
//! it before a dialog does, and a shortcut being recorded takes it too.

use egui::Popup;

use super::dialog_keys_tests::esc;
use super::dialog_tests::{drag, opened, windows};
use super::ux_probe_tests::{Scratch, at, settle, texts, with_tone};
use super::*;

/// A dialog with a list: how to open it, the text on the closed list, and whether it is up.
type List = (&'static str, fn(&mut WaveApp), &'static str, fn(&WaveApp) -> bool);

fn run(app: &mut WaveApp, line: &str) {
    let ctx = app.ctx.clone();
    assert!(app.control_request(line, &ctx).starts_with("OK"), "{line}");
}

#[test]
fn esc_closes_an_open_list_before_its_dialog() {
    let cases: [List; 3] = [
        ("convert", |a| run(a, "ACTION edit.convertSampleType"), "Common", |a| a.convert_dialog.is_some()),
        ("new audio", |a| a.new_audio = Some(Default::default()), "Stereo", |a| a.new_audio.is_some()),
        // Drawn before the others in a frame.
        ("new recording", |a| a.rec.dialog = Some(a.rec.start_format(Some(2))), "48000 Hz", |a| a.rec.dialog.is_some()),
    ];
    for (name, open, list, up) in cases {
        let scratch = Scratch::new("dialog-list");
        let mut app = with_tone(&scratch);
        settle(&mut app);
        let before = windows(&app);
        open(&mut app);
        let drawn = texts(&settle(&mut app));
        let (_, rect) = opened(&app, &before);
        let shown = drawn.iter().find(|(t, r, _)| t == list && rect.contains_rect(*r)).unwrap_or_else(|| panic!("{list}: {drawn:?}"));
        drag(&mut app, shown.1.center(), shown.1.center());
        settle(&mut app);
        assert!(Popup::is_any_open(&app.ctx), "{name}: the list is open");
        esc(&mut app);
        assert!(!Popup::is_any_open(&app.ctx) && up(&app), "{name}: Esc takes the list only");
        esc(&mut app);
        assert!(!up(&app), "{name}: the next one the dialog");
    }
}

/// Open Amplify, start typing in a panel with `edit`, press Esc: the text is dropped, the document
/// and the cursor stay, and the dialog waits for the next press.
fn esc_in_a_field(name: &str, edit: impl FnOnce(&mut WaveApp)) {
    let scratch = Scratch::new("dialog-field");
    let mut app = with_tone(&scratch);
    run(&mut app, "ACTION marker.add");
    run(&mut app, "EFFECT_DIALOG amplify");
    settle(&mut app);
    let markers = app.control_request("MARKERS", &app.ctx.clone());
    let selection = (app.selection.start(), app.selection.end());
    edit(&mut app);
    settle(&mut app);
    assert!(app.ctx.text_edit_focused(), "{name}: the field has the keyboard");
    esc(&mut app);
    assert!(!app.ctx.text_edit_focused() && app.effect_dialog.is_some(), "{name}: the field's own Esc");
    assert_eq!(app.control_request("MARKERS", &app.ctx.clone()), markers, "{name}");
    assert_eq!((app.selection.start(), app.selection.end()), selection, "{name}");
    esc(&mut app);
    assert!(app.effect_dialog.is_none(), "{name}: the next one is the dialog's");
}

#[test]
fn a_panel_field_keeps_its_own_esc() {
    esc_in_a_field("go to time", |a| {
        show(a, "time");
        a.goto = Some("0:02.000".into());
    });
    esc_in_a_field("selection end", |a| {
        show(a, "selection");
        a.panel_edit = Some(("sel_end", "0:02.000".into()));
    });
    esc_in_a_field("marker name", |a| {
        show(a, "markers");
        for _ in 0..2 {
            // Twice on the name, far enough apart not to be a double-click.
            for _ in 0..8 {
                settle(a);
            }
            let name = at(&texts(&settle(a)), "Marker 01").center();
            let row = texts(&settle(a))
                .iter()
                .filter(|(t, ..)| t == "Marker 01")
                .map(|(_, r, _)| r.center())
                .fold(name, |p, q| if q.y > p.y { q } else { p });
            drag(a, row, row);
        }
        settle(a);
        type_text(a, "Renamed");
    });
}

fn show(app: &mut WaveApp, panel: &str) {
    app.set_panel(panel, true);
    run(app, &format!("PANEL activate {panel}"));
    settle(app);
}

fn type_text(app: &mut WaveApp, text: &str) {
    super::ux_probe_tests::frame(app, super::dialog_tests::SCREEN, vec![egui::Event::Text(text.into())]);
}

#[test]
fn a_shortcut_being_recorded_takes_the_esc() {
    let scratch = Scratch::new("dialog-chord");
    let mut app = with_tone(&scratch);
    app.open_preferences();
    settle(&mut app);
    app.shortcut_dialog = Some(ShortcutDialog::default());
    settle(&mut app);
    app.shortcut_dialog.as_mut().expect("open").start_capture();
    settle(&mut app);
    esc(&mut app);
    assert!(!app.shortcut_dialog.as_ref().expect("open").capturing(), "it stopped waiting");
    assert!(app.prefs.is_some(), "and Preferences did not close");
}
