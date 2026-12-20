//! Start-cell typing, commit, undo, and Escape cancellation test for H2.8 (#1744).

use super::*;

#[test]
fn h2_8_typing_start_cell_moves_marker_commits_one_step_and_undoes() {
    let dir = scratch("start-cell");
    let wav = dir.join("four.wav");
    write_wav(&wav);
    let mut app = window(&dir);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");

    // Place a point marker at 0:01.000 (frame 48000).
    assert_eq!(ask(&mut app, "SELECT 48000 48000"), "OK selection=48000-48000");
    assert!(ask(&mut app, "ACTION marker.add").starts_with("OK"));
    let before = ask(&mut app, "MARKERS");
    assert!(before.contains(",48000,48000,"), "expected marker at 48000: {before}");
    let steps_before = app.editor.as_ref().expect("editor").history.steps().len();

    // Frame 1: draw the Markers panel and locate the Start cell ("0:01.000").
    let out = run_panel_frame(&mut app, egui::RawInput { time: Some(1.0), ..Default::default() });
    let start_pos = find_text_center(&out.shapes, "0:01.000").expect("Start cell 0:01.000 should be drawn");

    // First click picks the row; second click (past double-click delay) opens the Start TextEdit.
    click_at(&mut app, start_pos, 1.1);
    click_at(&mut app, start_pos, 2.0);

    // Frame to let the TextEdit take focus, then type "0:02.000" and press Enter.
    let _ = run_panel_frame(&mut app, egui::RawInput { time: Some(2.1), ..Default::default() });
    let _ = run_panel_frame(
        &mut app,
        egui::RawInput {
            time: Some(2.2),
            events: vec![
                egui::Event::Text("0:02.000".to_string()),
                egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
    );

    let after = ask(&mut app, "MARKERS");
    assert!(after.contains(",96000,96000,"), "expected marker moved to 96000: {after}");
    let state = ask(&mut app, "STATE");
    let steps_after = app.editor.as_ref().expect("editor").history.steps().len();
    assert_eq!(steps_after, steps_before + 1, "expected exactly one Move Marker step");
    assert!(state.contains(" undo=Move Marker "), "expected undo=Move Marker in STATE: {state}");

    // Undo restores 48000 (0:01.000).
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    let undone = ask(&mut app, "MARKERS");
    assert!(undone.contains(",48000,48000,"), "expected undo to restore 48000: {undone}");
    let cursor_after_undo = app.editor.as_ref().expect("editor").history.cursor();

    // Opening the Start cell and pressing Escape cancels without moving or adding a step.
    let out = run_panel_frame(&mut app, egui::RawInput { time: Some(3.0), ..Default::default() });
    let start_pos = find_text_center(&out.shapes, "0:01.000").expect("Start cell 0:01.000 after undo");
    click_at(&mut app, start_pos, 4.0);
    let _ = run_panel_frame(&mut app, egui::RawInput { time: Some(4.1), ..Default::default() });
    let _ = run_panel_frame(
        &mut app,
        egui::RawInput {
            time: Some(4.2),
            events: vec![
                egui::Event::Text("0:03.000".to_string()),
                egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
    );
    let after_esc = ask(&mut app, "MARKERS");
    assert!(after_esc.contains(",48000,48000,"), "Escape should cancel without moving: {after_esc}");
    assert_eq!(app.editor.as_ref().expect("editor").history.cursor(), cursor_after_undo);
    assert_eq!(app.editor.as_ref().expect("editor").history.steps().len(), steps_after);

    let _ = std::fs::remove_dir_all(&dir);
}
