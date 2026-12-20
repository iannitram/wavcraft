//! Unit tests for markers panel flag dragging, button state, and row click behavior.

use super::*;

#[test]
fn a_press_near_a_flag_grabs_it_and_dragging_keeps_the_grab_offset() {
    // The grab width comes from the theme's Large controls switch: hold it off.
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    theme::set_large(false);
    let m = Markers::from_items(vec![("a".into(), 1000, 1000), ("b".into(), 5000, 5400)]);
    let view = Viewport { start: 0.0, frames_per_px: 10.0 };
    let ruler = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 20.0));
    let mut ui = MarkersUi::new();
    let b = m.id_at(1).unwrap();
    assert_eq!(ui.handle_at(&m, &view, ruler, pos2(503.0, 5.0)), Some(b), "3 px from 5000/10");
    assert_eq!(ui.handle_at(&m, &view, ruler, pos2(520.0, 5.0)), None);
    assert_eq!(ui.handle_at(&m, &view, ruler, pos2(503.0, 40.0)), None, "below the ruler");
    ui.start_drag(&m, b, 5030);
    ui.drag_to(6030);
    assert_eq!(ui.drag.unwrap().start, 6000);
    assert_eq!(ui.shown(&m, 10_000).as_slice()[1].range(), 6000..6400);
    ui.drag_to(0);
    assert_eq!(ui.drag.unwrap().start, 0, "held at the start of the file");
}

#[test]
fn buttons_follow_the_picked_rows() {
    let m = Markers::from_items(vec![("p".into(), 1000, 1000), ("r".into(), 5000, 6000)]);
    let none = PickButtons::default();
    assert_eq!(buttons_for(&m, &MarkerPick::default()), none, "nothing picked: all false");

    let mut pick = MarkerPick::default();
    pick.click(&m, 0, false, false);
    assert_eq!(buttons_for(&m, &pick), PickButtons { delete: true, merge: false, to_range: true, to_point: false }, "one point: delete and to_range");

    pick.click(&m, 1, false, false);
    assert_eq!(buttons_for(&m, &pick), PickButtons { delete: true, merge: false, to_range: false, to_point: true }, "one range: delete and to_point");

    pick.click(&m, 0, false, true);
    assert_eq!(
        buttons_for(&m, &pick),
        PickButtons { delete: true, merge: true, to_range: false, to_point: false },
        "a point and a range: delete and merge only"
    );
}

#[test]
fn to_range_makes_one_second_and_clamps_at_file_end() {
    assert_eq!(point_range(48_000, 48_000, 240_000), 48_000..96_000);
    assert_eq!(point_range(216_000, 48_000, 240_000), 216_000..240_000);
    assert_eq!(point_range(240_000, 48_000, 240_000), 240_000..240_000);
}

#[test]
fn large_grab_widens_the_marker_flags() {
    let m = Markers::from_items(vec![("a".into(), 5000, 5000)]);
    let view = Viewport { start: 0.0, frames_per_px: 10.0 };
    let ruler = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 20.0));
    let ui = MarkersUi::new();
    let a = m.id_at(0).unwrap();
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    theme::set_large(true);
    let large = ui.handle_at(&m, &view, ruler, pos2(520.0, 5.0));
    theme::set_large(false);
    let normal = ui.handle_at(&m, &view, ruler, pos2(520.0, 5.0));
    assert_eq!(large, Some(a), "20 px from the flag is picked with Large controls on");
    assert_eq!(normal, None, "and not with it off");
}

#[test]
fn a_single_click_picks_and_a_double_click_goes() {
    let m = Markers::from_items(vec![("a".into(), 1000, 1000), ("b".into(), 5000, 5400)]);
    let mut ui = MarkersUi::new();
    let (a, b) = (m.id_at(0).unwrap(), m.id_at(1).unwrap());
    assert_eq!(ui.row_click(&m, 1, false, false, false, true), None, "a single click only picks");
    assert_eq!(ui.pick.ids, vec![b]);
    assert_eq!(ui.renaming, None);
    assert_eq!(ui.row_click(&m, 1, false, false, true, true), Some(5000..5400), "a double click goes");
    assert_eq!(ui.pick.ids, vec![b]);
    assert_eq!(ui.row_click(&m, 0, false, false, true, false), Some(1000..1000), "a double click on another cell goes too");
    assert_eq!(ui.pick.ids, vec![a]);
    assert_eq!(ui.renaming, None, "a double click starts no rename");
    assert_eq!(ui.row_click(&m, 0, false, false, false, true), None, "a click on the Name of the only picked row edits it");
    assert_eq!(ui.renaming, Some((a, "a".to_string())));
    assert_eq!(ui.row_click(&m, 1, false, false, false, true), None);
    assert_eq!(ui.pick.ids, vec![b]);
    assert_eq!(ui.renaming, None, "picking another row ends the edit");
}

#[test]
fn a_click_on_another_cell_of_the_picked_row_does_not_rename() {
    let m = Markers::from_items(vec![("a".into(), 1000, 1000), ("b".into(), 5000, 5400)]);
    let mut ui = MarkersUi::new();
    let a = m.id_at(0).unwrap();
    assert_eq!(ui.row_click(&m, 0, false, false, false, true), None);
    assert_eq!(ui.renaming, None, "the first click only picks the row");
    assert_eq!(ui.row_click(&m, 0, false, false, false, false), None, "a click on its Start cell");
    assert_eq!(ui.renaming, None, "starts no rename");
    assert_eq!(ui.pick.ids, vec![a], "and keeps the pick");
    assert_eq!(ui.row_click(&m, 0, false, false, false, true), None);
    assert_eq!(ui.renaming, Some((a, "a".to_string())), "a click on the Name does");
}
