use egui::{Rect, pos2};
use wavcraft_core::actions::Editor;
use wavcraft_core::{MarkerPick, Markers, Viewport};

use crate::theme;

use super::state::{MarkersUi, PickButtons, buttons_for, point_range};
use super::time_edit::{Edge, commit_typed_extent, parse_time, typed_extent};

#[test]
fn typed_start_and_end_give_the_new_extent() {
    // 48 kHz; the marker covers 1.000..2.000 s in a 4 s file.
    let (rate, len, range) = (48_000, 192_000, 48_000..96_000);
    assert_eq!(typed_extent(range.clone(), Edge::Start, "0:00.500", rate, len), Some(24_000..96_000));
    assert_eq!(typed_extent(range.clone(), Edge::End, "0:03.000", rate, len), Some(48_000..144_000));
    assert_eq!(typed_extent(range.clone(), Edge::End, "0:00.500", rate, len), None, "an end before the start");
    assert_eq!(typed_extent(range.clone(), Edge::Start, "0:02.500", rate, len), None, "a start after the end");
    assert_eq!(typed_extent(range.clone(), Edge::Start, "abc", rate, len), None);
    assert_eq!(typed_extent(range.clone(), Edge::End, "0:05.000", rate, len), None, "past the 4 s file");
    assert_eq!(typed_extent(range.clone(), Edge::End, "0:04.000", rate, len), Some(48_000..192_000), "the file's last frame is in it");
    assert_eq!(typed_extent(range, Edge::Start, "0:02.000", rate, len), Some(96_000..96_000), "a start at the end is a point");
    assert_eq!(typed_extent(48_000..48_000, Edge::Start, "0:02.000", rate, len), Some(96_000..96_000), "a point moves as a whole");
}

#[test]
fn typing_a_start_commits_one_move_marker_step() {
    // A 4 s, 48 kHz, one-channel file with a point marker at 1.000 s.
    let audio = wavcraft_core::AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 192_000]] };
    let state = wavcraft_core::Document::from_buffer(audio).expect("a document").state;
    let mut e = Editor::new(wavcraft_core::doc::history::History::new(state, u64::MAX));
    e.run(wavcraft_core::actions::ActionId::MarkerAdd, 48_000..48_000).expect("a marker");
    let id = e.history.current().markers().id_at(0).expect("the marker");
    let span = |e: &Editor| e.history.current().markers().iter().map(|m| (m.start, m.end)).collect::<Vec<_>>();
    assert_eq!(span(&e), [(48_000, 48_000)]);

    let steps = e.history.steps().len();
    assert!(commit_typed_extent(&mut e, id, Edge::Start, "0:02.000"));
    assert_eq!(span(&e), [(96_000, 96_000)]);
    assert_eq!(e.history.steps().len(), steps + 1, "one step");
    assert_eq!(e.history.undo_label(), Some("Move Marker"));
    e.run(wavcraft_core::actions::ActionId::Undo, 0..0).expect("undo");
    assert_eq!(span(&e), [(48_000, 48_000)]);

    // Refusals change nothing and add no step.
    let steps = e.history.steps().len();
    assert!(!commit_typed_extent(&mut e, id, Edge::Start, "abc"));
    assert!(!commit_typed_extent(&mut e, id, Edge::End, "0:00.500"), "an end before the start");
    assert!(!commit_typed_extent(&mut e, id, Edge::End, "0:05.000"), "past the 4 s file");
    assert_eq!(span(&e), [(48_000, 48_000)]);
    assert_eq!(e.history.steps().len(), steps);
}

#[test]
fn parse_time_reads_the_panel_form_and_refuses_the_rest() {
    assert_eq!(parse_time("1:02.250", 44_100), Some(62 * 44_100 + 11_025));
    assert_eq!(parse_time("1:00:00.000", 48_000), Some(3600 * 48_000));
    assert_eq!(parse_time("0:00.5", 48_000), Some(24_000), "a short fraction is tenths");
    assert_eq!(parse_time("0:60.000", 48_000), None, "seconds stop at 59");
    assert_eq!(parse_time("60:00.000", 48_000), None, "minutes stop at 59");
    assert_eq!(parse_time("-1:00.000", 48_000), None);
    assert_eq!(parse_time("0:00.1234", 48_000), None, "at most three fraction digits");
    assert_eq!(parse_time("", 48_000), None);
    assert_eq!(parse_time("0:00.500", 0), None, "a zero rate");
}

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
