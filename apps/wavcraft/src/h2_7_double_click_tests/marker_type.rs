//! H2.8 tests: `MARKER type <i> start|end <time>` editing, undo, and refusal checks.

use super::*;

/// `MARKER type <i> start <time>` takes the panel's time text into the marker's Start cell: the
/// start moves to the typed time and the end stays.
#[test]
fn marker_type_start_types_the_start_cell() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_start_types_the_start_cell");
        return;
    }
    let scratch = Scratch::new("marker-type-start");
    let (mut app, ctx) = open_with_marker(&scratch);
    assert_eq!(app.control_request("MARKER type 0 start 0:00.500", &ctx), "OK");
    assert_eq!(marker_spans(&app), vec![(24_000, 96_000)], "the start moved to 0:00.500 and the end stayed");
}

/// `MARKER type <i> end <time>` takes the panel's time text into the marker's End cell: the end
/// moves to the typed time and the start stays.
#[test]
fn marker_type_end_types_the_end_cell() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_end_types_the_end_cell");
        return;
    }
    let scratch = Scratch::new("marker-type-end");
    let (mut app, ctx) = open_with_marker(&scratch);
    assert_eq!(app.control_request("MARKER type 0 end 0:02.500", &ctx), "OK");
    assert_eq!(marker_spans(&app), vec![(48_000, 120_000)], "the end moved to 0:02.500 and the start stayed");
}

/// Typing a Start or End commits through `commit_typed_extent` as one "Move Marker" step: the step
/// count goes up by one and Undo is labelled "Move Marker".
#[test]
fn marker_type_adds_one_move_marker_step() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_adds_one_move_marker_step");
        return;
    }
    let scratch = Scratch::new("marker-type-step");
    let (mut app, ctx) = open_with_marker(&scratch);
    let (before, _) = steps_and_undo(&app);
    assert_eq!(app.control_request("MARKER type 0 start 0:00.500", &ctx), "OK");
    let (after, undo) = steps_and_undo(&app);
    assert_eq!(after, before + 1, "one step added");
    assert_eq!(undo.as_deref(), Some("Move Marker"), "the step is a Move Marker");
}

/// The typed move is undoable with `ACTION edit.undo`: the marker goes back to its old extent.
#[test]
fn marker_type_is_undoable_with_edit_undo() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_is_undoable_with_edit_undo");
        return;
    }
    let scratch = Scratch::new("marker-type-undo");
    let (mut app, ctx) = open_with_marker(&scratch);
    assert_eq!(app.control_request("MARKER type 0 start 0:00.500", &ctx), "OK");
    assert_eq!(marker_spans(&app), vec![(24_000, 96_000)], "the start moved");
    assert!(app.control_request("ACTION edit.undo", &ctx).starts_with("OK"));
    assert_eq!(marker_spans(&app), vec![(48_000, 96_000)], "undo put the marker back");
}

/// Text that is not a time is refused: `MARKER type` answers `ERR` and adds no step, and the marker
/// does not move.
#[test]
fn marker_type_unparsable_text_is_err_with_no_step() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_unparsable_text_is_err_with_no_step");
        return;
    }
    let scratch = Scratch::new("marker-type-bad");
    let (mut app, ctx) = open_with_marker(&scratch);
    let (before, _) = steps_and_undo(&app);
    let reply = app.control_request("MARKER type 0 start abc", &ctx);
    assert!(reply.starts_with("ERR the typed time was refused"), "the text is refused: {reply}");
    assert_eq!(marker_spans(&app), vec![(48_000, 96_000)], "the marker did not move");
    let (after, _) = steps_and_undo(&app);
    assert_eq!(after, before, "no step was added");
}

/// A time past the end of the file is refused: `MARKER type` answers `ERR` and adds no step, and the
/// marker does not move.
#[test]
fn marker_type_out_of_range_is_err_with_no_step() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        rerun_silent("marker_type", "marker_type_out_of_range_is_err_with_no_step");
        return;
    }
    let scratch = Scratch::new("marker-type-range");
    let (mut app, ctx) = open_with_marker(&scratch);
    let (before, _) = steps_and_undo(&app);
    let reply = app.control_request("MARKER type 0 end 0:04.000", &ctx);
    assert!(reply.starts_with("ERR the typed time was refused"), "0:04.000 is past the 3 s file: {reply}");
    assert_eq!(marker_spans(&app), vec![(48_000, 96_000)], "the marker did not move");
    let (after, _) = steps_and_undo(&app);
    assert_eq!(after, before, "no step was added");
}
