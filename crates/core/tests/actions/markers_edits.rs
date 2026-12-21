//! Marker creation, navigation, and marker position updates across audio edits (A170, A171, A176).

use wavcraft_core::actions::ActionId;
use wavcraft_core::shortcuts::{Command, Keymap};

use super::{TempDir, editor, marked, markers, stereo};

#[test]
fn m1_add_marker_is_a_point_at_the_cursor_or_a_range_for_a_selection_and_undo_redo_restore_it() {
    let t = TempDir::new("markers");
    let mut e = editor(&t.0, &stereo(1000));
    assert_eq!(Keymap::new().menu_text(Command::Action(ActionId::MarkerAdd), false), "M");
    let steps = e.history.steps().len();
    let out = e.run(ActionId::MarkerAdd, 100..100).unwrap();
    assert!(!out.doc_changed, "the audio is untouched");
    assert_eq!(out.selection, 100..100);
    e.run(ActionId::MarkerAdd, 300..400).unwrap();
    assert_eq!(markers(&e), [(100, 100), (300, 400)]);
    assert_eq!(e.history.steps().len(), steps + 2);
    assert_eq!(e.history.undo_label(), Some("Add Marker"));
    // The same place twice adds nothing and records nothing.
    e.run(ActionId::MarkerAdd, 100..100).unwrap();
    assert_eq!(e.history.steps().len(), steps + 2);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e), [(100, 100)]);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert!(markers(&e).is_empty());
    e.run(ActionId::Redo, 0..0).unwrap();
    e.run(ActionId::Redo, 0..0).unwrap();
    assert_eq!(markers(&e), [(100, 100), (300, 400)]);
}

#[test]
fn m2_next_and_previous_marker_move_the_cursor_and_are_disabled_at_the_ends() {
    let t = TempDir::new("marker-nav");
    let mut e = editor(&t.0, &stereo(1000));
    for at in [200, 500, 800] {
        e.run(ActionId::MarkerAdd, at..at).unwrap();
    }
    assert!(!e.enabled(ActionId::MarkerPrev, &(200..200)));
    assert!(e.enabled(ActionId::MarkerNext, &(200..200)));
    assert_eq!(e.run(ActionId::MarkerNext, 0..0).unwrap().selection, 200..200);
    assert_eq!(e.run(ActionId::MarkerNext, 200..200).unwrap().selection, 500..500);
    assert_eq!(e.run(ActionId::MarkerNext, 600..650).unwrap().selection, 800..800, "from the selection's start");
    assert!(!e.enabled(ActionId::MarkerNext, &(800..800)));
    assert_eq!(e.run(ActionId::MarkerPrev, 800..800).unwrap().selection, 500..500);
    assert_eq!(e.run(ActionId::MarkerPrev, 501..501).unwrap().selection, 500..500);
    assert_eq!(e.run(ActionId::MarkerPrev, 100..100).unwrap().message.as_deref(), Some("Playhead to Previous Marker is not available now"));
    // Moving the playhead is not an edit.
    assert_eq!(e.history.steps().len(), 4);
}

#[test]
fn m3_a_marker_inside_a_deleted_range_goes_and_undo_brings_it_back() {
    let t = TempDir::new("marker-edit");
    let mut e = editor(&t.0, &stereo(1000));
    e.run(ActionId::MarkerAdd, 100..100).unwrap();
    e.run(ActionId::MarkerAdd, 900..950).unwrap();
    e.run(ActionId::Delete, 500..1000).unwrap();
    assert_eq!(e.history.current().len_frames(), 500);
    assert_eq!(markers(&e), [(100, 100)]);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e), [(100, 100), (900, 950)], "undo brings the original positions back");
}

#[test]
fn m4_delete_and_cut_shift_trim_and_remove_markers() {
    for id in [ActionId::Delete, ActionId::Cut] {
        let t = TempDir::new("marker-del");
        let mut e = marked(&t.0);
        e.run(id, 350..800).unwrap();
        // 100 stays; 300..400 loses its tail (ends at 350); 450 is inside: gone; 700..900 keeps 800..900 (350..450);
        // 950 moves back by 450.
        assert_eq!(markers(&e), [(100, 100), (300, 350), (350, 450), (500, 500)], "{id:?}");
        e.run(ActionId::Undo, 0..0).unwrap();
        assert_eq!(markers(&e).len(), 5);
    }
}

#[test]
fn m5_insert_silence_and_paste_shift_markers_after_the_point_and_grow_a_range_across_it() {
    let t = TempDir::new("marker-ins");
    let mut e = marked(&t.0);
    e.insert_silence(350, 100).unwrap();
    assert_eq!(markers(&e), [(100, 100), (300, 500), (550, 550), (800, 1000), (1050, 1050)]);
    // A point exactly at the insertion stays; the one after moves.
    let t2 = TempDir::new("marker-paste");
    let mut e = marked(&t2.0);
    e.run(ActionId::Copy, 0..40).unwrap();
    e.run(ActionId::Paste, 450..450).unwrap();
    assert_eq!(markers(&e), [(100, 100), (300, 400), (450, 450), (740, 940), (990, 990)]);
}

#[test]
fn m6_paste_over_a_selection_replaces_markers_inside_and_a_same_length_paste_moves_nothing() {
    let t = TempDir::new("marker-repl");
    let mut e = marked(&t.0);
    e.run(ActionId::Copy, 0..40).unwrap();
    e.run(ActionId::Paste, 420..500).unwrap();
    // 450 is inside the replaced 420..500 and goes; later markers move by 40 - 80.
    assert_eq!(markers(&e), [(100, 100), (300, 400), (660, 860), (910, 910)]);
    let t2 = TempDir::new("marker-same");
    let mut e = marked(&t2.0);
    e.run(ActionId::Copy, 0..80).unwrap();
    e.run(ActionId::Paste, 420..500).unwrap();
    assert_eq!(markers(&e).len(), 5, "a same-length overwrite keeps every marker");
    e.run(ActionId::Silence, 0..1000).unwrap();
    assert_eq!(markers(&e).len(), 5, "silence moves nothing");
}

#[test]
fn m7_crop_keeps_what_is_inside_shifted_to_the_start_and_trims_ranges() {
    let t = TempDir::new("marker-crop");
    let mut e = marked(&t.0);
    e.run(ActionId::Crop, 350..800).unwrap();
    assert_eq!(e.history.current().len_frames(), 450);
    assert_eq!(markers(&e), [(0, 50), (100, 100), (350, 450)]);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e).len(), 5);
}

#[test]
fn m8_one_channel_edits_leave_markers_alone() {
    let t = TempDir::new("marker-onech");
    let mut e = marked(&t.0);
    e.run(ActionId::LeftChannel, 0..0).unwrap();
    e.run(ActionId::Delete, 350..800).unwrap();
    assert_eq!(e.history.current().len_frames(), 1000);
    assert_eq!(markers(&e).len(), 5);
}
