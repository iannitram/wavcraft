//! Scans the user started are named and stopped by quitting; what the app runs by itself is not.

use std::sync::atomic::Ordering;

use super::super::ux_close_tests::until;
use super::super::ux_probe_tests::Scratch;
use super::super::*;
use super::tests::{click, frame, saved};

#[test]
fn every_scan_the_user_started_is_named_and_stopped() {
    let scratch = Scratch::new("quit-scans");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let len = state.len_frames();
    app.diag_scan(wavcraft_core::diagnostics::Tool::DeClip(Default::default()), &ctx).expect("a scan");
    app.start_stats(&ctx);
    app.meters.start(state.clone(), 0..len, "Whole file".to_string());
    app.freq.start_scan(&state, app.editor.as_ref().map(|e| e.channels).expect("channels"), 0..len);
    app.matcher.start_scan(state, "tone".to_string());
    app.mic = Some(MicCheck { started: Instant::now(), secs: 60.0, reply: None });
    let _plugins = app.rack.pretend_scan();
    let work = app.quit_work();
    let keys = ["diagnostics", "sample_stats", "loudness_stats", "freq_scan", "match_scan", "vst3_scan", "mic_check"];
    assert_eq!(work.droppable, keys.map(|k| tr(&format!("work.{k}"))), "{:?}", app.error);
    let flags = [app.diag.scan_flag(), app.stats.scan_flag(), app.meters.scan_flag(), app.freq.scan_flag(), app.matcher.scan_flag()];
    app.drop_work();
    assert!(!app.quit_has_work() && flags.iter().flatten().count() == 5);
    assert!(flags.iter().flatten().all(|f| f.load(Ordering::Relaxed)));
}

#[test]
fn a_scan_holds_the_close_and_cancel_keeps_it() {
    let scratch = Scratch::new("quit-scan-held");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    app.mtv.ensure_session();
    app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
    app.start_stats(&ctx);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.mtv.replacing.is_some() && app.stats.running());
    click(&mut app, "button.cancel");
    assert!(app.stats.running());
}

#[test]
fn a_finished_scan_of_a_hidden_panel_is_not_named() {
    let scratch = Scratch::new("quit-scan-done");
    let mut app = saved(&scratch);
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    app.meters.show_stats = false;
    app.meters.start(state.clone(), 0..state.len_frames(), "Whole file".to_string());
    until(&mut app, |a| !a.quit_has_work());
}

#[test]
fn a_finished_frequency_scan_of_a_hidden_panel_is_not_named() {
    let scratch = Scratch::new("quit-freq-done");
    let mut app = saved(&scratch);
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let channels = app.editor.as_ref().map(|e| e.channels).expect("channels");
    app.freq.start_scan(&state, channels, 0..state.len_frames());
    assert!(app.quit_has_work());
    until(&mut app, |a| !a.quit_has_work());
}

#[test]
fn a_vst3_scan_that_answered_is_not_named() {
    let scratch = Scratch::new("quit-vst3-done");
    let mut app = saved(&scratch);
    let tx = app.rack.pretend_scan();
    assert!(app.quit_has_work());
    tx.send(Default::default()).expect("sent");
    app.poll_hidden_scans();
    assert!(!app.quit_has_work());
}

#[test]
fn closing_the_last_document_ends_its_scans() {
    let scratch = Scratch::new("quit-scan-closed");
    let mut app = saved(&scratch);
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let channels = app.editor.as_ref().map(|e| e.channels).expect("channels");
    app.freq.start_scan(&state, channels, 0..state.len_frames());
    app.meters.start(state.clone(), 0..state.len_frames(), "Whole file".to_string());
    app.remove_current();
    assert!(app.editor.is_none() && !app.quit_has_work());
}

#[test]
fn what_the_app_starts_by_itself_is_not_named() {
    let scratch = Scratch::new("quit-own-scans");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    until(&mut app, |a| !a.check_run.running());
    assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
    let current = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    app.check_run.summary_loudness(&current, &ctx);
    assert!(app.quit_work().droppable.is_empty(), "the summary's own refresh and the picture are not named");
}
