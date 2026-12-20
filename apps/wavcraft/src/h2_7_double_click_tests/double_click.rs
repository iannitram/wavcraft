//! H2.7 test: double-clicking a Markers row or running `MARKER select <i>`.

use super::*;

/// The step's case: a point marker at 10_000 and a range marker 30_000..40_000. `MARKER select 1`
/// replies with the range's span and the playhead goes to 30_000; `MARKER select 0` shows a cursor
/// at 10_000; a single click on a row leaves the selection where it was.
#[test]
fn double_click_goes_to_the_marker_span() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::h2_7_double_click_tests::double_click::double_click_goes_to_the_marker_span", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless marker test with silent output");
        assert!(status.success(), "the headless marker test passed");
        return;
    }
    let scratch = Scratch::new("double-click");
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    three_seconds(&mut app, &ctx);

    // Two markers, made the way the control channel makes them: the point first (index 0).
    assert!(app.control_request("SELECT 10000 10000", &ctx).starts_with("OK"));
    assert!(app.control_request("ACTION marker.add", &ctx).starts_with("OK"));
    assert!(app.control_request("SELECT 30000 40000", &ctx).starts_with("OK"));
    assert!(app.control_request("ACTION marker.add", &ctx).starts_with("OK"));
    let markers = app.editor.as_ref().expect("the document is open").history.current().markers().clone();
    let spans: Vec<(u64, u64)> = markers.iter().map(|m| (m.start, m.end)).collect();
    assert_eq!(spans, vec![(10_000, 10_000), (30_000, 40_000)], "a point at 10_000 and a range 30_000..40_000");

    // A single click on the range's row picks it and leaves the selection where it is.
    app.selection = Selection { anchor: 5_000, head: 6_000 };
    let picked = app.markers_ui.row_click(&markers, 1, false, false, false, false);
    assert_eq!(picked, None, "a single click only picks");
    assert_eq!(app.selection, Selection { anchor: 5_000, head: 6_000 }, "the selection is unchanged by a single click");
    assert_eq!(app.markers_ui.pick.ids, vec![markers.id_at(1).expect("the range")], "the range is picked");

    // The double-click's control line: the span is the selection and the playhead is at its start.
    assert_eq!(app.control_request("MARKER select 1", &ctx), "OK selection=30000-40000");
    assert_eq!(app.selection, Selection { anchor: 30_000, head: 40_000 });
    let state = app.control_request("STATE", &ctx);
    assert!(state.contains(" cursor_frame=30000 "), "the playhead is at 30_000: {state}");
    assert_eq!(app.playhead_secs(), Some(30_000.0 / 48_000.0), "the playhead is at 30_000 frames");

    // A point marker: the reply shows a cursor at 10_000.
    assert_eq!(app.control_request("MARKER select 0", &ctx), "OK selection=10000-10000");
    assert!(app.control_request("STATE", &ctx).contains(" cursor_frame=10000 "), "the cursor is at 10_000");
}
