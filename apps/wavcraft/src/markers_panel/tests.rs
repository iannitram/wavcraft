//! Unit tests for markers panel time parsing and typed Start/End edits.

mod interaction_tests;

pub(super) use egui::{Rect, pos2};
use wavcraft_core::actions::Editor;
pub(super) use wavcraft_core::{MarkerPick, Markers, Viewport};

pub(super) use crate::theme;

pub(super) use super::state::{MarkersUi, PickButtons, buttons_for, point_range};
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
