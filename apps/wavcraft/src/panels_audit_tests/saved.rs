//! Saved racks, presets and workspaces: names are asked for, and deleting asks first.

use super::*;

const SIZE: (f32, f32) = (600.0, 700.0);

/// The saved presets of `kind`, read without leaving a reply in the panel.
fn saved(app: &WaveApp, kind: &str) -> Vec<String> {
    app.rack.preset_store().and_then(|p| p.list(kind).ok()).unwrap_or_default()
}

#[test]
fn deleting_a_saved_rack_asks_first() {
    let dir = scratch("delete-rack");
    let mut app = window(&dir);
    assert_eq!(app.rack.preset("save rack Demo", &mut None), "OK saved rack \"Demo\"");
    let mut body = panel("rack");
    for (answer, left) in [("Cancel", 1), ("Delete", 0)] {
        let runs = draw(&mut app, SIZE, &mut body);
        click(&mut app, SIZE, at(&runs, "Delete rack"), &mut body);
        let runs = draw(&mut app, SIZE, &mut body);
        click(&mut app, SIZE, at(&runs, "Demo"), &mut body);
        let runs = draw(&mut app, SIZE, &mut body);
        assert!(runs.iter().any(|r| r.text == "Delete the rack \"Demo\"?"), "no question");
        assert_eq!(saved(&app, "rack"), ["Demo"], "nothing is deleted before the answer");
        let button = runs.iter().rev().find(|r| r.text == answer).expect("the answer").rect.center();
        click(&mut app, SIZE, button, &mut body);
        assert_eq!(saved(&app, "rack").len(), left, "after {answer}");
    }
}

#[test]
fn deleting_a_workspace_asks_first() {
    let dir = scratch("delete-workspace");
    let mut app = window(&dir);
    app.workspace_command("save Demo").expect("saved");
    app.workspace_command("switch Default").expect("switched");
    app.pending_delete_workspace = Some("Demo".to_string());
    let mut body = |app: &mut WaveApp, ui: &mut egui::Ui| app.delete_workspace_prompt(ui.ctx());
    let runs = draw(&mut app, SIZE, &mut body);
    assert!(app.workspaces.names().iter().any(|n| n == "Demo"), "still there while asking");
    let button = runs.iter().rev().find(|r| r.text == "Delete").expect("Delete").rect.center();
    click(&mut app, SIZE, button, &mut body);
    assert!(!app.workspaces.names().iter().any(|n| n == "Demo"));
    assert_eq!(app.pending_delete_workspace, None);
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
