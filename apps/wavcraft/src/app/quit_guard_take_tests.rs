//! A take for a new file that closing the window ended opens as after Stop when the user stays,
//! and not at all when the window goes.

use egui::Key;

use super::super::transcript_land::tests::in_child;
use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::tests::{click, frame, key, saved};

fn record(app: &mut WaveApp, scratch: &Scratch) -> PathBuf {
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let path = app.start_recording(app.rec.start_format(Some(2))).expect("a take");
    std::thread::sleep(std::time::Duration::from_millis(300));
    path
}

/// The take opens, with the notice a Stop gives.
fn opened(app: &mut WaveApp, take: &std::path::Path) {
    let notice = app.notice.clone().unwrap_or_default();
    assert_eq!(notice, tr_args("record.recorded", &[&take.display().to_string()]));
    until(app, |a| a.doc_path == take);
}

/// Nothing has opened the take yet.
pub(super) fn unopened(app: &WaveApp, take: &std::path::Path) -> bool {
    app.doc_path != take && app.opening.is_none() && app.open_queue.is_empty()
}

#[test]
fn keeping_working_or_the_end_of_the_work_opens_the_take() {
    if in_child("app::quit_guard::take_tests::keeping_working_or_the_end_of_the_work_opens_the_take") {
        return;
    }
    for way in ["escape", "button", "ends"] {
        let scratch = Scratch::new("take-keep");
        let mut app = saved(&scratch);
        let take = record(&mut app, &scratch);
        transcribe(&mut app);
        assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking && !app.rec.is_active());
        assert!(unopened(&app, &take), "not under the question");
        match way {
            "escape" => drop(frame(&mut app, false, vec![key(Key::Escape)])),
            "button" => click(&mut app, "button.keep_working"),
            _ => {
                until(&mut app, |a| !a.transcript_run.running());
            }
        }
        opened(&mut app, &take);
    }
}

#[test]
fn cancel_or_a_failed_save_on_a_prompt_opens_the_take() {
    if in_child("app::quit_guard::take_tests::cancel_or_a_failed_save_on_a_prompt_opens_the_take") {
        return;
    }
    for way in ["document", "session", "save"] {
        let scratch = Scratch::new("take-cancel");
        let mut app = if way == "session" { saved(&scratch) } else { with_tone(&scratch) };
        if way == "session" {
            app.mtv.ensure_session();
            app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
        }
        let take = record(&mut app, &scratch);
        assert!(frame(&mut app, true, Vec::new()).0);
        assert!(unopened(&app, &take), "not under the prompt");
        if way == "save" {
            app.doc_path = scratch.0.join("no-such-folder").join("out.wav");
            click(&mut app, "button.save");
            until(&mut app, |a| a.saving.is_none());
        } else {
            click(&mut app, "button.cancel");
        }
        opened(&mut app, &take);
    }
}

#[test]
fn a_job_does_not_lose_the_take_and_a_closing_window_opens_nothing() {
    if in_child("app::quit_guard::take_tests::a_job_does_not_lose_the_take_and_a_closing_window_opens_nothing") {
        return;
    }
    let scratch = Scratch::new("take-job");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    let take = record(&mut app, &scratch);
    app.start_test_job(60_000, &ctx).expect("a job");
    assert!(frame(&mut app, true, Vec::new()).0);
    click(&mut app, "button.keep_working");
    assert!(app.open_queue.contains(&take), "opens once the job is done");

    let scratch = Scratch::new("take-closes");
    let mut app = saved(&scratch);
    let take = record(&mut app, &scratch);
    assert!(!frame(&mut app, true, Vec::new()).0, "nothing holds it");
    assert!(unopened(&app, &take) && app.quit.takes.is_empty() && take.is_file());
}

#[test]
fn a_timed_recording_agreed_to_runs_on_until_the_window_goes() {
    if in_child("app::quit_guard::take_tests::a_timed_recording_agreed_to_runs_on_until_the_window_goes") {
        return;
    }
    let scratch = Scratch::new("take-timed");
    let mut app = with_tone(&scratch);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let fmt = app.rec.start_format(Some(2));
    app.rec.arm(fmt, std::time::Duration::ZERO, None).expect("armed");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    let (fmt, max) = app.quit_due().expect("due");
    app.start_timed(fmt, max);
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && app.rec.is_active(), "it still records");
    click(&mut app, "button.cancel");
    assert!(app.rec.is_active() && !app.quit_keeps_take());

    assert!(frame(&mut app, true, Vec::new()).0 && !app.rec.is_active(), "a fresh close ends it");
}

#[test]
fn a_take_that_stops_under_a_prompt_opens_after_it() {
    if in_child("app::quit_guard::take_tests::a_take_that_stops_under_a_prompt_opens_after_it") {
        return;
    }
    let scratch = Scratch::new("take-under-prompt");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
    let take = record(&mut app, &scratch);
    // As the time limit of a recording stops it.
    app.finish_recording(true, &ctx);
    app.pump_open_queue(&ctx);
    assert!(app.open_queue.contains(&take) && app.opening.is_none(), "not under the prompt");
    click(&mut app, "button.cancel");
    until(&mut app, |a| a.doc_path == take);
}
