//! Document switching, recording monitor retention, and resampling tests for E6.2 preview.

use super::{Scratch, a_loaded_window, a_loaded_window_at, a_window, ask, silent_child};
use wavcraft_core::{AudioBuffer, Document};

#[test]
fn e6_effect_preview_stops_on_a_document_switch() {
    if silent_child("app::e6_effect_preview_tests::switching::e6_effect_preview_stops_on_a_document_switch") {
        return;
    }
    let scratch = Scratch::new("switch");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.1; 4_800]] }).expect("a document").state;
    app.add_document(state, &ctx);
    assert!(app.effect_preview.is_none());
    assert!(!app.player.has_monitor());
}

#[test]
fn e6_closing_a_dialog_keeps_a_recordings_monitor() {
    if silent_child("app::e6_effect_preview_tests::switching::e6_closing_a_dialog_keeps_a_recordings_monitor") {
        return;
    }
    let scratch = Scratch::new("recmon");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    // A recording's input monitor, as `attach_monitor` sets it.
    let ring = wavcraft_core::record::MonitorRing::new(4_800, 1);
    app.player.set_monitor(Some((ring, 48_000))).expect("the silent output takes a monitor");
    assert!(app.player.has_monitor());
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert!(ask(&mut app, "EFFECT_DIALOG CANCEL").starts_with("OK"));
    assert!(app.effect_preview.is_none());
    assert!(app.player.has_monitor(), "no preview ran, so the recording's monitor stays");
}

#[test]
fn e6_8_effect_preview_resamples_44100_document_to_48000_sink() {
    if silent_child("app::e6_effect_preview_tests::switching::e6_8_effect_preview_resamples_44100_document_to_48000_sink") {
        return;
    }
    let scratch = Scratch::new("resample-44100");
    let mut app = a_window(&scratch);
    assert_eq!(app.player.device_rate(), 48_000, "silent sink defaults to 48 kHz");
    a_loaded_window_at(&mut app, 44_100);
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    let preview = app.effect_preview.as_ref().expect("preview worker running");
    assert!(preview.is_running());
    assert_eq!(preview.out_rate(), 48_000, "preview worker resamples to the device rate");
    assert_eq!(preview.error(), None);
    assert!(app.player.has_monitor(), "resampled monitor ring attached");
    assert!(ask(&mut app, "EFFECT_DIALOG CANCEL").starts_with("OK"));
    assert!(app.effect_preview.is_none());
    assert!(!app.player.has_monitor(), "monitor cleared when dialog closes");
}
