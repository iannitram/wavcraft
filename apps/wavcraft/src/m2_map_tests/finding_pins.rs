//! Episode Map finding-pin rendering tests driven by Episode Check reports.

use super::wav_fixtures::write_fifteen_second_wav;
use super::*;

/// Frames until the running Episode Check has finished, so `EPISODEMAP` sees its report.
fn check_until_done(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.check_run.poll();
        });
        output.textures_delta.clear();
        if ask(app, "CHECK state").starts_with("OK running=0 progress=100 ") {
            return;
        }
        assert!(Instant::now() < deadline, "the Episode Check did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `a-b` span fields of a control answer, in thousandths of the strip.
fn spans(answer: &str) -> Vec<(i64, i64)> {
    field(answer, "pin_spans")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (a, b) = s.split_once('-').expect("a start-end pin span");
            (a.parse().expect("a start"), b.parse().expect("an end"))
        })
        .collect()
}

/// The M2.7 case: on a 15 s file with digital silence from 5 s to 10 s, Episode Check reports one
/// Dead air warning, the navigator draws it as one pin at `span_x`, and `EPISODEMAP` answers
/// `pins=1` with the pin span 333-667 in thousandths of the strip (within 1).
///
/// Before any check runs there is no report, so `pins=0`; a file with no finding also has `pins=0`,
/// so a stub that always answers one constant count fails.
#[test]
fn the_map_shows_finding_pins() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::finding_pins::the_map_shows_finding_pins", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("pins");
    let wav = scratch.0.join("fifteen-seconds.wav");
    write_fifteen_second_wav(&wav, true);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(15 * 48_000), "the file is 15 s");

    // Before any check runs there is no report, so no pins.
    draw_map(&mut app);
    let before = ask(&mut app, "EPISODEMAP");
    assert!(before.starts_with("OK "), "EPISODEMAP answers OK: {before}");
    assert_eq!(field(&before, "pins").parse::<usize>(), Ok(0), "no pins before a check: {before}");
    assert!(spans(&before).is_empty(), "no pin spans before a check: {before}");

    // Episode Check finds the digital silence from 5 s to 10 s: one Dead air warning.
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    check_until_done(&mut app);
    assert!(ask(&mut app, "CHECK state").contains(" findings=1 "), "the check finds one thing");
    let list = ask(&mut app, "CHECK list");
    assert!(list.starts_with("OK rows=1 0,Dead air,240000,"), "the finding is Dead air from 5 s: {list}");

    // One frame of the navigator draws that finding as one pin at its span, 333-667.
    draw_map(&mut app);
    let after = ask(&mut app, "EPISODEMAP");
    assert_eq!(field(&after, "pins").parse::<usize>(), Ok(1), "one finding pin: {after}");
    let pin_spans = spans(&after);
    assert_eq!(pin_spans.len(), 1, "each pin has one span: {after}");
    let (start, end) = pin_spans[0];
    assert!((start - 333).abs() <= 1, "the pin starts at 333 thousandths (got {start}): {after}");
    assert!((end - 667).abs() <= 1, "the pin ends at 667 thousandths (got {end}): {after}");

    // A file with nothing to report has no pins, so `pins=0` is really a count.
    let clean = scratch.0.join("clean.wav");
    write_fifteen_second_wav(&clean, false);
    app.open(clean, &ctx);
    settle(&mut app);
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    check_until_done(&mut app);
    assert!(ask(&mut app, "CHECK state").contains(" findings=0 "), "a clean file has no findings");
    draw_map(&mut app);
    let clean_answer = ask(&mut app, "EPISODEMAP");
    assert_eq!(field(&clean_answer, "pins").parse::<usize>(), Ok(0), "no findings, no pins: {clean_answer}");
    assert!(spans(&clean_answer).is_empty(), "no findings, no pin spans: {clean_answer}");
}
