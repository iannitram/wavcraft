//! A take at the edges: a timed one as the window goes, one with no audio, one its writer gave up
//! on, and one that ends while another file is on its way.

use super::super::transcript_land::tests::in_child;
#[cfg(unix)]
use super::super::ux_close_tests::until;
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::take_tests::unopened;
use super::tests::{click, frame, saved};

#[test]
fn a_timed_recording_agreed_to_ends_as_the_window_goes() {
    if in_child("app::quit_guard::take_edge_tests::a_timed_recording_agreed_to_ends_as_the_window_goes") {
        return;
    }
    let scratch = Scratch::new("take-timed-ends");
    let mut app = saved(&scratch);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let fmt = app.rec.start_format(Some(2));
    app.rec.arm(fmt, std::time::Duration::ZERO, None).expect("armed");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    let (fmt, max) = app.quit_due().expect("due");
    app.start_timed(fmt, max);
    assert!(app.rec.is_active());
    assert!(!frame(&mut app, true, Vec::new()).0 && !app.rec.is_active());
}

#[test]
fn a_take_with_no_audio_is_not_opened_when_the_user_stays() {
    if in_child("app::quit_guard::take_edge_tests::a_take_with_no_audio_is_not_opened_when_the_user_stays") {
        return;
    }
    let scratch = Scratch::new("take-empty");
    let mut app = with_tone(&scratch);
    app.rec.recordings_folder = Some(scratch.0.join("takes"));
    app.settings.recordings_folder = app.rec.recordings_folder.clone();
    let fmt = app.rec.start_format(Some(2));
    // Its input is held back, so not one frame gets in.
    let take = app.rec.start_with(fmt, None, true).expect("a take");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && !app.rec.is_active());
    app.notice = None;
    click(&mut app, "button.cancel");
    assert!(unopened(&app, &take) && app.quit.takes.is_empty());
    assert_eq!(app.notice, None);
}

/// A file size limit makes the take's writer fail, as a full disk does.
#[cfg(unix)]
#[test]
fn a_take_stopped_by_an_error_opens_without_saying_it_was_recorded() {
    let path = "app::quit_guard::take_edge_tests::a_take_stopped_by_an_error_opens_without_saying_it_was_recorded";
    if std::env::var("WAVCRAFT_FAKE_INPUT").as_deref() != Ok("sine:441") {
        let limited = r#"trap '' XFSZ; ulimit -f 4096; exec "$0" --exact "$1""#;
        let child = std::process::Command::new("sh")
            .args(["-c", limited])
            .arg(std::env::current_exe().expect("the test executable"))
            .arg(path)
            .env("WAVCRAFT_NO_AUDIO", "1")
            .env("WAVCRAFT_FAKE_INPUT", "sine:441")
            .output()
            .expect("run the test with a file size limit");
        let out = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && out.contains("1 passed"), "{out}{}", String::from_utf8_lossy(&child.stderr));
        return;
    }
    let scratch = Scratch::new("take-error");
    let mut app = with_tone(&scratch);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let mut fmt = app.rec.start_format(Some(2));
    (fmt.rate, fmt.channels) = (192_000, 8);
    let take = app.start_recording(fmt).expect("a take");
    let started = Instant::now();
    while app.rec.refresh().is_none() {
        assert!(started.elapsed().as_secs() < 60, "the writer never failed");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && !app.rec.is_active());
    app.notice = None;
    click(&mut app, "button.cancel");
    assert_eq!(app.notice, None, "{:?}", app.error);
    until(&mut app, |a| a.doc_path == take);
}

#[test]
fn a_take_waits_behind_a_file_that_is_still_opening() {
    let scratch = Scratch::new("take-behind-open");
    let mut app = saved(&scratch);
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (path, result) = (scratch.0.join("other.wav"), std::sync::mpsc::channel().1);
    app.opening = Some(Opening { path, result, cancel: cancel.clone(), progress: Default::default(), fresh: false, started: Instant::now() });
    let take = scratch.0.join("take.wav");
    app.quit.takes.push((take.clone(), true));
    frame(&mut app, false, Vec::new());
    assert!(app.open_queue.contains(&take) && !cancel.load(std::sync::atomic::Ordering::Relaxed));
}
