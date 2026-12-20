//! Episode Map classification (silence, speech, loud) and point-marker tick tests.

use super::wav_fixtures::write_three_second_wav;
use super::*;

/// The step's case: open the 3 s file, draw one frame of the window (the navigator paints the
/// map), then ask EPISODEMAP. It answers with the columns of the strip, and silence, speech and
/// loud each hold one third of them, within 1.
#[test]
fn the_map_classes_silence_speech_and_loud() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::classes_and_markers::the_map_classes_silence_speech_and_loud", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("classes");
    let wav = scratch.0.join("three-seconds.wav");
    write_three_second_wav(&wav);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(3 * 48_000), "the file is 3 s");

    // One frame of the window, on a 1400 x 800 screen: the navigator paints the whole file.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();

    let answer = ask(&mut app, "EPISODEMAP");
    assert!(answer.starts_with("OK "), "EPISODEMAP answers OK: {answer}");
    let cols: usize = field(&answer, "cols").parse().expect("cols is a count");
    assert!(cols > 0, "the strip has columns: {answer}");
    let third = cols as f64 / 3.0;
    for class in ["silence", "speech", "loud"] {
        let n: usize = field(&answer, class).parse().expect("a class count");
        assert!((n as f64 - third).abs() <= 1.0, "{class} is one third of {cols} columns (within 1): {answer}");
    }
}

/// The M2.5 case: the same 3 s file with a point marker at 0.5 s and one at 2.0 s. The navigator
/// paints a tick for each, and `EPISODEMAP` answers `markers=2` and the two ticks in thousandths of
/// the strip — 167 and 667 — each within 1.
#[test]
fn the_map_shows_markers() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::classes_and_markers::the_map_shows_markers", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("markers");
    let wav = scratch.0.join("three-seconds.wav");
    write_three_second_wav(&wav);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(3 * 48_000), "the file is 3 s");

    // Add Marker on an empty selection is a point: one at 0.5 s and one at 2.0 s of the 3 s file.
    for at in [24_000_usize, 96_000] {
        app.selection = Selection { anchor: at, head: at };
        app.run_action(ActionId::MarkerAdd, &ctx).expect("a point marker");
    }
    let markers = app.editor.as_ref().map(|e| e.history.current().markers().len());
    assert_eq!(markers, Some(2), "the document has the two markers");

    // One frame of the window, on a 1400 x 800 screen: the navigator paints the map and its markers.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();

    let answer = ask(&mut app, "EPISODEMAP");
    assert!(answer.starts_with("OK "), "EPISODEMAP answers OK: {answer}");
    assert_eq!(field(&answer, "markers").parse(), Ok(2), "EPISODEMAP counts the markers: {answer}");
    let ticks: Vec<i64> = field(&answer, "ticks").split(',').filter(|t| !t.is_empty()).map(|t| t.parse().expect("a tick")).collect();
    assert_eq!(ticks.len(), 2, "each point marker has a tick: {answer}");
    for (tick, want) in ticks.iter().zip([167_i64, 667]) {
        assert!((tick - want).abs() <= 1, "a tick at {tick} thousandths of the strip (want {want}): {answer}");
    }
}
