//! Marker deletion, point/range conversion, renaming, moving, and extent edits.

use wavcraft_core::actions::{ActionId, Editor};

use super::{TempDir, editor, marked, markers, stereo};

#[test]
fn m9_delete_marker_removes_those_the_selection_touches_and_undo_restores() {
    let t = TempDir::new("marker-delete");
    let mut e = marked(&t.0);
    assert!(!e.enabled(ActionId::MarkerDelete, &(200..200)));
    assert!(e.run(ActionId::MarkerDelete, 200..200).unwrap().message.unwrap().contains("not available"));
    e.run(ActionId::MarkerDelete, 100..100).unwrap();
    assert_eq!(markers(&e).len(), 4);
    // A cursor inside a range touches it; a selection touches every marker it overlaps.
    e.run(ActionId::MarkerDelete, 350..350).unwrap();
    assert_eq!(markers(&e), [(450, 450), (700, 900), (950, 950)]);
    e.run(ActionId::MarkerDelete, 400..800).unwrap();
    assert_eq!(markers(&e), [(950, 950)]);
    assert_eq!(e.history.undo_label(), Some("Delete Marker"));
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e).len(), 3);
    assert_eq!(e.history.current().len_frames(), 1000, "the audio is untouched");
}

#[test]
fn m10_convert_point_to_range_uses_the_selection_and_range_to_point_keeps_its_start() {
    let t = TempDir::new("marker-convert");
    let mut e = marked(&t.0);
    // Needs a selection that touches a point marker.
    assert!(!e.enabled(ActionId::MarkerToRange, &(100..100)));
    assert!(!e.enabled(ActionId::MarkerToRange, &(500..600)));
    assert!(e.enabled(ActionId::MarkerToRange, &(80..160)));
    let name = e.history.current().markers().iter().find(|m| m.start == 100).unwrap().name.clone();
    e.run(ActionId::MarkerToRange, 80..160).unwrap();
    assert_eq!(markers(&e), [(80, 160), (300, 400), (450, 450), (700, 900), (950, 950)]);
    assert_eq!(e.history.current().markers().as_slice()[0].name, name, "the name is kept");
    // Range to point: a cursor inside the range will do.
    assert!(!e.enabled(ActionId::MarkerToPoint, &(500..500)));
    e.run(ActionId::MarkerToPoint, 750..750).unwrap();
    assert_eq!(markers(&e), [(80, 160), (300, 400), (450, 450), (700, 700), (950, 950)]);
    assert_eq!(e.history.undo_label(), Some("Convert Marker to Point"));
    e.run(ActionId::Undo, 0..0).unwrap();
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e)[0], (100, 100));
}

#[test]
fn h2_delete_markers_by_id_is_one_undo_step() {
    let t = TempDir::new("marker-delete-ids");
    let mut e = marked(&t.0);
    let id_of = |e: &Editor, frame: u64| e.history.current().markers().iter().find(|m| m.start == frame).unwrap().id;
    let ids = [id_of(&e, 100), id_of(&e, 450)];
    let (steps, cursor) = (e.history.steps().len(), e.history.cursor());
    assert!(e.delete_markers(&ids));
    assert_eq!(markers(&e), [(300, 400), (700, 900), (950, 950)]);
    assert_eq!(e.history.undo_label(), Some("Delete Marker"));
    // Both markers went in one step.
    assert_eq!((e.history.steps().len(), e.history.cursor()), (steps + 1, cursor + 1));
    // An empty id list returns false and adds no step, even right after a "Delete Marker".
    assert!(!e.delete_markers(&[]));
    assert_eq!((e.history.steps().len(), e.history.cursor()), (steps + 1, cursor + 1));
    assert_eq!(markers(&e).len(), 3);
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e).len(), 5);
    assert_eq!(e.history.cursor(), cursor);
    // Nor after the Undo: the Redo step is kept.
    assert!(!e.delete_markers(&[]));
    assert_eq!((e.history.steps().len(), e.history.cursor()), (steps + 1, cursor));
    assert_eq!(e.history.redo_label(), Some("Delete Marker"));
    assert_eq!(markers(&e).len(), 5);
}

#[test]
fn m6_rename_and_move_a_marker_are_one_undo_step_each() {
    let t = TempDir::new("marker-rename-move");
    let mut e = editor(&t.0, &stereo(2000));
    e.run(ActionId::MarkerAdd, 100..100).unwrap();
    e.run(ActionId::MarkerAdd, 300..400).unwrap();
    let steps = e.history.steps().len();
    let id = e.history.current().markers().id_at(1).unwrap();
    assert!(e.rename_marker(id, "Chorus"));
    assert_eq!(e.history.steps().len(), steps + 1);
    assert_eq!(e.history.undo_label(), Some("Rename Marker"));
    assert!(!e.rename_marker(id, "Chorus") && !e.rename_marker(id, " "), "no change, no step");
    assert_eq!(e.history.steps().len(), steps + 1);
    assert!(e.move_marker(id, 1900));
    assert_eq!(e.history.undo_label(), Some("Move Marker"));
    let m = e.history.current().markers().as_slice()[1].clone();
    assert_eq!((m.name.as_str(), m.start, m.end), ("Chorus", 1900, 2000), "length kept, held inside the file");
    assert!(!e.move_marker(id, 1900));
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e), [(100, 100), (300, 400)]);
    assert_eq!(e.history.current().markers().as_slice()[1].name, "Chorus");
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(e.history.current().markers().as_slice()[1].name, "Marker 02");
    e.run(ActionId::Redo, 0..0).unwrap();
    e.run(ActionId::Redo, 0..0).unwrap();
    assert_eq!(markers(&e)[1], (1900, 2000));
}

#[test]
fn h2_set_marker_extent_is_one_move_marker_step() {
    let fresh = |name: &str| {
        let t = TempDir::new(name);
        let mut e = editor(&t.0, &stereo(48_000));
        e.run(ActionId::MarkerAdd, 10_000..10_000).unwrap();
        let id = e.history.current().markers().id_at(0).unwrap();
        (t, e, id)
    };
    // (1) A point becomes a range, as one "Move Marker" step that undo takes back.
    let (_t, mut e, id) = fresh("h2-extent-range");
    let steps = e.history.steps().len();
    assert!(e.set_marker_extent(id, 10_000..20_000));
    assert_eq!(markers(&e), [(10_000, 20_000)]);
    assert_eq!(e.history.steps().len(), steps + 1);
    assert_eq!(e.history.undo_label(), Some("Move Marker"));
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(markers(&e), [(10_000, 10_000)]);
    // (2) An empty range moves the point.
    let (_t, mut e, id) = fresh("h2-extent-point");
    let steps = e.history.steps().len();
    assert!(e.set_marker_extent(id, 5_000..5_000));
    assert_eq!(markers(&e), [(5_000, 5_000)]);
    assert_eq!(e.history.steps().len(), steps + 1);
    // (3) A range past the end of the file is refused and nothing changes.
    let (_t, mut e, id) = fresh("h2-extent-past-end");
    let steps = e.history.steps().len();
    assert!(!e.set_marker_extent(id, 40_000..50_000), "50_000 is past the end");
    assert_eq!(markers(&e), [(10_000, 10_000)]);
    assert_eq!(e.history.steps().len(), steps);
    // (4) An unknown id is refused.
    let (_t, mut e, id) = fresh("h2-extent-unknown");
    let steps = e.history.steps().len();
    assert!(!e.set_marker_extent(id + 1_000, 10_000..20_000));
    assert_eq!(markers(&e), [(10_000, 10_000)]);
    assert_eq!(e.history.steps().len(), steps);
    // A range ending exactly at the end of the file is allowed.
    let (_t, mut e, id) = fresh("h2-extent-to-end");
    assert!(e.set_marker_extent(id, 40_000..48_000));
    assert_eq!(markers(&e), [(40_000, 48_000)]);
}
