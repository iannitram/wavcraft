//! Saved racks, presets and workspaces: names are asked for, and deleting asks first.

use super::*;
use crate::confirm_delete::Doomed;

const SIZE: (f32, f32) = (600.0, 700.0);

/// The saved presets of `kind`, read without leaving a reply in the panel.
fn saved(app: &WaveApp, kind: &str) -> Vec<String> {
    app.rack.preset_store().and_then(|p| p.list(kind).ok()).unwrap_or_default()
}

/// The rack panel with the window's delete question over it.
fn rack_and_question(app: &mut WaveApp, ui: &mut egui::Ui) {
    app.panel_body("rack", ui);
    app.delete_prompt(ui.ctx());
}

/// The window's delete question alone, as it is drawn with another panel in front.
fn question(app: &mut WaveApp, ui: &mut egui::Ui) {
    app.delete_prompt(ui.ctx());
}

/// Save a rack `Demo` and name it in Delete rack.
fn ask_to_delete_rack(app: &mut WaveApp) {
    assert_eq!(app.rack.preset("save rack Demo", &mut None), "OK saved rack \"Demo\"");
    let mut body = rack_and_question;
    let runs = draw(app, SIZE, &mut body);
    click(app, SIZE, at(&runs, "Delete rack"), &mut body);
    let runs = draw(app, SIZE, &mut body);
    click(app, SIZE, at(&runs, "Demo"), &mut body);
}

/// The centre of the question's button reading `answer`, the last such text drawn.
fn answer(runs: &[Run], answer: &str) -> egui::Pos2 {
    runs.iter().rev().find(|r| r.text == answer).expect("the answer").rect.center()
}

#[test]
fn deleting_a_saved_rack_asks_first() {
    let dir = scratch("delete-rack");
    let mut app = window(&dir);
    let mut body = rack_and_question;
    for (choice, left) in [("Cancel", 1), ("Delete", 0)] {
        ask_to_delete_rack(&mut app);
        let runs = draw(&mut app, SIZE, &mut body);
        assert!(runs.iter().any(|r| r.text == "Delete the rack \"Demo\"?"), "no question");
        assert_eq!(saved(&app, "rack"), ["Demo"], "nothing is deleted before the answer");
        click(&mut app, SIZE, answer(&runs, choice), &mut body);
        assert_eq!(saved(&app, "rack").len(), left, "after {choice}");
    }
}

#[test]
fn deleting_a_workspace_asks_first() {
    let dir = scratch("delete-workspace");
    let mut app = window(&dir);
    app.workspace_command("save Demo").expect("saved");
    app.workspace_command("switch Default").expect("switched");
    app.pending_delete = Some(Doomed::Workspace("Demo".to_string()));
    let mut body = question;
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(app.workspaces.names().iter().any(|n| n == "Demo"), "still there while asking");
    click(&mut app, SIZE, answer(&runs, "Delete"), &mut body);
    assert!(!app.workspaces.names().iter().any(|n| n == "Demo"));
    assert_eq!(app.pending_delete, None);
}

#[test]
fn one_click_never_answers_two_delete_questions() {
    let dir = scratch("two-questions");
    let mut app = window(&dir);
    app.workspace_command("save Demo").expect("saved");
    app.workspace_command("switch Default").expect("switched");
    ask_to_delete_rack(&mut app);
    app.pending_delete = Some(Doomed::Workspace("Demo".to_string()));
    let mut body = question;
    let runs = draw(&mut app, SIZE, &mut body);
    assert_eq!(runs.iter().filter(|r| r.text == "Cancel").count(), 1, "one question at a time");
    assert!(runs.iter().any(|r| r.text == "Delete the workspace \"Demo\"?"), "the later request is the one asked");
    click(&mut app, SIZE, answer(&runs, "Delete"), &mut body);
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(!runs.iter().any(|r| r.text == "Cancel"), "the dropped question does not come back");
    assert!(!app.workspaces.names().iter().any(|n| n == "Demo"));
    assert_eq!(saved(&app, "rack"), ["Demo"], "the rack was not confirmed, so it stays");
}

#[test]
fn a_delete_question_stays_in_sight_without_its_panel_and_escape_cancels_it() {
    let dir = scratch("question-escape");
    let mut app = window(&dir);
    ask_to_delete_rack(&mut app);
    let mut body = question;
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(runs.iter().any(|r| r.text == "Delete the rack \"Demo\"?"), "gone with its panel");
    let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    frame(&mut app, SIZE, vec![escape], &mut body);
    assert_eq!(app.pending_delete, None);
    assert_eq!(saved(&app, "rack"), ["Demo"]);
}

#[test]
fn record_on_transport_cancels_a_timed_take_as_shift_space_does() {
    let dir = scratch("record-armed");
    let mut app = window(&dir);
    let want = app.rec.start_format(app.rec.device_channels());
    app.rec.arm(want, std::time::Duration::from_secs(3600), None).expect("armed");
    let mut body = panel("transport");
    let runs = draw(&mut app, SIZE, &mut body);
    click(&mut app, SIZE, at(&runs, "\u{25cf} Record"), &mut body);
    assert!(!app.rec.is_armed() && !app.rec.is_active(), "cancelled, and no take started");
    // Without a device a take that was tried leaves only its failure here.
    assert_eq!(app.error, None, "no take was even tried");
}

#[test]
fn a_rack_needs_a_name_to_be_saved_and_replies_show_without_their_protocol_word() {
    let dir = scratch("save-rack");
    let mut app = window(&dir);
    let mut body = panel("rack");
    let runs = draw(&mut app, SIZE, &mut body);
    click(&mut app, SIZE, at(&runs, "Save rack"), &mut body);
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(!runs.iter().any(|r| r.text.contains("not a usable")), "Save rack is off with no name");
    app.rack.preset("save rack Demo", &mut None);
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(runs.iter().any(|r| r.text == "saved rack \"Demo\""), "the reply without OK");
    app.rack.preset("load rack Nope", &mut None);
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(!runs.iter().any(|r| r.text.starts_with("ERR ")), "the failure without ERR");
}

#[test]
fn a_slot_menu_saves_a_preset_under_the_name_typed_in_it() {
    let dir = scratch("slot-preset");
    let mut app = window(&dir);
    app.rack.command("set 1 gain");
    let mut body = panel("rack");
    let runs = draw(&mut app, SIZE, &mut body);
    let pos = at(&runs, "...");
    click(&mut app, SIZE, pos, &mut body);
    let runs = draw(&mut app, SIZE, &mut body);
    click(&mut app, SIZE, at(&runs, "Save preset"), &mut body);
    assert!(saved(&app, "gain").is_empty(), "nothing to save under without a name");
    let runs = draw(&mut app, SIZE, &mut body);
    click(&mut app, SIZE, at(&runs, "preset name"), &mut body);
    frame(&mut app, SIZE, vec![egui::Event::Text("Warm".to_string())], &mut body);
    let runs = draw(&mut app, SIZE, &mut body);
    click(&mut app, SIZE, at(&runs, "Save preset"), &mut body);
    assert_eq!(saved(&app, "gain"), ["Warm"]);
}
