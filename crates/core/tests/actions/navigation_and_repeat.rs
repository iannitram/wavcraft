//! Undo/redo labels, cursor navigation, window-delegated actions, and Repeat Last Command.

use wavcraft_core::actions::{ActionId, Repeat, action, by_name};

use super::{TempDir, editor, now, stereo};

#[test]
fn t8_undo_and_redo_labels_name_the_step() {
    let t = TempDir::new("labels");
    let mut e = editor(&t.0, &stereo(1000));
    assert_eq!(e.label(ActionId::Undo), "Undo");
    assert!(!e.enabled(ActionId::Undo, &(0..0)));
    e.run(ActionId::Cut, 10..20).unwrap();
    assert_eq!(e.label(ActionId::Undo), "Undo Cut");
    let out = e.run(ActionId::Undo, 10..10).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.label(ActionId::Redo), "Redo Cut");
    assert_eq!(e.history.current().len_frames(), 1000);
    e.run(ActionId::Redo, 10..10).unwrap();
    assert_eq!(e.history.current().len_frames(), 990);
}

#[test]
fn delete_needs_a_selection_and_says_so() {
    let t = TempDir::new("nosel");
    let mut e = editor(&t.0, &stereo(100));
    assert!(!e.enabled(ActionId::Delete, &(5..5)));
    let out = e.run(ActionId::Delete, 5..5).unwrap();
    assert!(!out.doc_changed);
    assert_eq!(out.message.as_deref(), Some("Delete is not available now"));
    assert_eq!(e.history.steps().len(), 1);
}

#[test]
fn select_all_and_clear_time_selection() {
    let t = TempDir::new("select");
    let mut e = editor(&t.0, &stereo(777));
    assert_eq!(e.run(ActionId::SelectAll, 3..3).unwrap().selection, 0..777);
    assert_eq!(e.run(ActionId::ClearTimeSelection, 10..50).unwrap().selection, 10..10);
    assert_eq!(e.run(ActionId::DeselectAll, 10..50).unwrap().selection, 10..10);
}

#[test]
fn home_and_end_move_the_cursor_and_insert_silence_selects_what_it_inserted() {
    let t = TempDir::new("nav");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    assert_eq!(e.run(ActionId::CursorToEnd, 10..20).unwrap().selection, 1000..1000);
    assert_eq!(e.run(ActionId::CursorToStart, 10..20).unwrap().selection, 0..0);
    let out = e.insert_silence(400, 250).unwrap();
    assert!(out.doc_changed);
    assert_eq!(out.selection, 400..650);
    assert_eq!(out.message.as_deref(), Some("Insert Silence"));
    let c = now(&e);
    assert_eq!(c[0].len(), 1250);
    assert!(c[0][400..650].iter().chain(&c[1][400..650]).all(|x| *x == 0.0));
    assert_eq!(&c[0][650..], &data[0][400..]);
    assert_eq!(e.label(ActionId::Undo), "Undo Insert Silence");
}

#[test]
fn window_actions_are_left_to_the_window() {
    let t = TempDir::new("window");
    let mut e = editor(&t.0, &stereo(100));
    for id in [
        ActionId::ZoomIn,
        ActionId::ZoomOut,
        ActionId::SetIn,
        ActionId::SetOut,
        ActionId::InsertSilence,
        ActionId::ZoomOutFull,
        ActionId::ToolSelect,
        ActionId::ToolHand,
        ActionId::ToolZoom,
        ActionId::ToolMarquee,
        ActionId::ToolLasso,
    ] {
        assert_eq!(action(id).kind, wavcraft_core::actions::Kind::Window, "{id:?}");
        let out = e.run(id, 5..9).unwrap();
        assert!(!out.doc_changed && out.selection == (5..9), "{id:?}: the editor leaves it alone");
    }
    assert_eq!(e.history.steps().len(), 1);
    assert_eq!(wavcraft_core::actions::by_name("tool.hand").map(|a| a.id), Some(ActionId::ToolHand));
    assert_eq!(wavcraft_core::actions::by_name("tool.zoom").map(|a| a.id), Some(ActionId::ToolZoom));
}

#[test]
fn t7_repeat_last_command_after_insert_silence_inserts_the_same_length_at_the_cursor() {
    let t = TempDir::new("repeat-insert");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    assert!(!e.enabled(ActionId::RepeatLast, &(0..0)), "nothing to repeat yet");
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Last Command");
    e.insert_silence(100, 250).unwrap();
    assert_eq!(e.last, Some(Repeat::InsertSilence(250)));
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Insert Silence");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Insert Silence…");
    // The cursor at 800 (in the new length): Shift+R inserts 250 more there.
    let out = e.run(ActionId::RepeatLast, 800..800).unwrap();
    assert!(out.doc_changed);
    assert_eq!(out.selection, 800..1050);
    let c = now(&e);
    assert_eq!(c[0].len(), 1500);
    assert!(c[0][800..1050].iter().chain(&c[1][800..1050]).all(|x| *x == 0.0));
    assert_eq!(&c[0][1050..], &data[0][550..]);
    assert_eq!(e.history.steps().len(), 3, "Open + two inserts");
    assert_eq!(e.label(ActionId::Undo), "Undo Insert Silence");
}

#[test]
fn repeat_last_command_runs_silence_again_on_the_new_selection_but_never_delete() {
    let t = TempDir::new("repeat-silence");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    e.run(ActionId::Silence, 10..20).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Silence");
    e.run(ActionId::RepeatLast, 500..600).unwrap();
    let c = now(&e);
    assert!(c[0][500..600].iter().all(|x| *x == 0.0) && c[0][600] == 600.0);
    // Delete is not repeatable: Repeat still means Silence.
    e.run(ActionId::Delete, 700..710).unwrap();
    assert_eq!(e.last, Some(Repeat::Action(ActionId::Silence)));
    e.run(ActionId::RepeatLast, 0..5).unwrap();
    assert_eq!(e.history.undo_label(), Some("Silence"));
    // Repeat follows the repeated command's enabled rule: Silence needs a selection.
    assert!(!e.enabled(ActionId::RepeatLast, &(3..3)));
    assert_eq!(by_name("edit.zeroCrossings.outward").map(|a| a.id), Some(ActionId::ZeroOutward));
}
