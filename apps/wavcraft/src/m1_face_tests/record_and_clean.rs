//! M1.7–M1.9 tests: Podcast Record and Clean steps (including Transcript word delete).

use super::super::*;
use super::draw::drawn_text;
use super::{Scratch, a_window, ask, field, finish, settle_all};
use wavcraft_core::{AudioBuffer, Document};

/// M1.7 (#1684): Record step starts and stops a take with fake input.
#[test]
fn the_record_step_starts_and_stops_a_take() {
    if std::env::var_os("WAVCRAFT_FAKE_INPUT").as_deref() != Some(std::ffi::OsStr::new("sine:440"))
        || std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1"))
    {
        let status = std::process::Command::new(std::env::current_exe().expect("test exe"))
            .args(["--exact", "app::m1_face_tests::record_and_clean::the_record_step_starts_and_stops_a_take", "--nocapture"])
            .env("WAVCRAFT_FAKE_INPUT", "sine:440")
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("spawn isolated fake-input test");
        assert!(status.success());
        return;
    }
    let scratch = Scratch::new("m1-7-record");
    let mut app = a_window(&scratch);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    assert!(ask(&mut app, "STEP record").starts_with("OK"));
    let started = ask(&mut app, "STEPTOOL record.start");
    assert!(started.starts_with("OK"), "STEPTOOL record.start: {started}");

    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let until = std::time::Instant::now() + std::time::Duration::from_millis(500);
    while std::time::Instant::now() < until {
        <WaveApp as eframe::App>::logic(&mut app, &ctx, &mut frame);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let stopped = ask(&mut app, "STEPTOOL record.stop");
    assert!(stopped.starts_with("OK"), "STEPTOOL record.stop: {stopped}");
    settle_all(&mut app);

    let state = ask(&mut app, "STATE");
    let frames: u64 = field(&state, "frames").parse().unwrap_or(0);
    assert!(frames > 0, "recorded take has frames > 0: {state}");
    assert_eq!(field(&state, "face"), "podcast");
    assert_eq!(field(&state, "step"), "record");
}

/// M1.8 (#1685): Clean step runs Delete, Silence, and opens Noise Reduction dialog.
#[test]
fn the_clean_step_runs_delete_silence_and_noise_reduction() {
    let scratch = Scratch::new("m1-8-clean");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 48_000]] }).expect("48000 frames").state;
    app.add_document(state, &ctx);
    finish(&mut app);

    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    assert!(ask(&mut app, "STEP clean").starts_with("OK"));
    let steps0: usize = field(&ask(&mut app, "STATE"), "steps").parse().unwrap_or(0);

    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"));
    let del = ask(&mut app, "STEPTOOL edit.delete");
    assert!(del.starts_with("OK"), "STEPTOOL edit.delete: {del}");
    finish(&mut app);
    let st1 = ask(&mut app, "STATE");
    assert_eq!(field(&st1, "frames"), "47900", "{st1}");
    assert_eq!(field(&st1, "steps").parse::<usize>().unwrap_or(0), steps0 + 1, "{st1}");

    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"));
    let sil = ask(&mut app, "STEPTOOL edit.silence");
    assert!(sil.starts_with("OK"), "STEPTOOL edit.silence: {sil}");
    finish(&mut app);
    let st2 = ask(&mut app, "STATE");
    assert_eq!(field(&st2, "frames"), "47900", "{st2}");
    assert_eq!(field(&st2, "steps").parse::<usize>().unwrap_or(0), steps0 + 2, "{st2}");

    let nr = ask(&mut app, "STEPTOOL effect.noise_reduction");
    assert!(nr.starts_with("OK"), "STEPTOOL effect.noise_reduction: {nr}");
    let dlg = ask(&mut app, "EFFECT_DIALOG");
    assert!(dlg.contains("open=noise_reduction"), "EFFECT_DIALOG after noise_reduction: {dlg}");
}

/// M1.9 (#1686): Podcast Clean step shows the Transcript panel and deleting a word shortens the file.
#[test]
fn the_clean_step_shows_the_transcript_and_word_delete_shortens_audio() {
    use wavcraft_core::transcript::{Transcript, Word};
    let scratch = Scratch::new("m1-9-transcript");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let doc = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.1; 48_000]] }).expect("1 s doc");
    let transcript = Transcript::new(
        48_000,
        vec![Word { text: "hello".to_string(), start: 4_800, end: 14_400 }, Word { text: "world".to_string(), start: 20_000, end: 30_000 }],
    );
    let state = doc.state.with_transcript(Some(std::sync::Arc::new(transcript)));
    app.add_document(state, &ctx);
    finish(&mut app);

    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    assert!(ask(&mut app, "STEP clean").starts_with("OK"));
    let texts = drawn_text(&mut app);
    assert!(texts.iter().any(|(t, _)| t == "Transcript"), "Podcast Clean draws Transcript panel: {texts:?}");

    assert!(ask(&mut app, "TRANSCRIPT select 0 0").starts_with("OK"));
    assert!(ask(&mut app, "STEPTOOL edit.delete").starts_with("OK"));
    finish(&mut app);
    let after = ask(&mut app, "STATE");
    assert_eq!(field(&after, "frames"), "38400", "deleting 9600-frame word shortens 48000 -> 38400: {after}");
}
