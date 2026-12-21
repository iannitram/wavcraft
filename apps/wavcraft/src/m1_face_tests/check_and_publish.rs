//! M1.10–M1.11 tests: Podcast Check and Publish steps.

use super::{Scratch, a_window, ask, field, finish, settle_all};
use wavcraft_core::{AudioBuffer, Document};

/// M1.10 (#1687): Podcast Check step runs Episode Check and lists a Dead air finding.
#[test]
fn the_check_step_lists_findings() {
    let scratch = Scratch::new("m1-10-check");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let rate = 48_000usize;
    let mut samples = Vec::with_capacity(9 * rate);
    for i in 0..2 * rate {
        samples.push(0.2 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin());
    }
    samples.resize(7 * rate, 0.0);
    for i in 0..2 * rate {
        samples.push(0.2 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin());
    }
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![samples] }).expect("9 s doc").state;
    app.add_document(state, &ctx);
    finish(&mut app);

    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    assert!(ask(&mut app, "STEP check").starts_with("OK"));
    let run = ask(&mut app, "STEPTOOL check.run");
    assert!(run.starts_with("OK"), "STEPTOOL check.run: {run}");
    settle_all(&mut app);

    let list = ask(&mut app, "CHECK list");
    assert!(list.starts_with("OK "), "CHECK list: {list}");
    assert!(list.contains("Dead air"), "CHECK list contains Dead air row: {list}");
}

/// M1.11 (#1688): Podcast Publish step matches loudness to -16 LUFS and saves an MP3.
#[test]
fn the_publish_step_matches_and_saves_mp3() {
    let scratch = Scratch::new("m1-11-publish");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    let rate = 48_000usize;
    let frames = 3 * rate;
    let amp = 10f32.powf(-24.0 / 20.0);
    let tone: Vec<f32> = (0..frames).map(|i| amp * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / rate as f32).sin()).collect();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![tone.clone(), tone] }).expect("3 s stereo").state;
    app.add_document(state, &ctx);
    finish(&mut app);

    assert!(ask(&mut app, "FACE podcast").starts_with("OK"));
    assert!(ask(&mut app, "STEP publish").starts_with("OK"));
    let matched = ask(&mut app, "STEPTOOL match.run");
    assert!(matched.starts_with("OK"), "STEPTOOL match.run: {matched}");
    settle_all(&mut app);

    let mp3 = scratch.0.join("out.mp3");
    let saved = ask(&mut app, &format!("SAVE {}", mp3.display()));
    assert!(saved.starts_with("OK"), "SAVE out.mp3: {saved}");
    settle_all(&mut app);
    assert!(mp3.is_file(), "out.mp3 exists at {}", mp3.display());

    let opened = ask(&mut app, &format!("OPEN {}", mp3.display()));
    assert!(opened.starts_with("OK"), "OPEN out.mp3: {opened}");
    settle_all(&mut app);
    let loud = ask(&mut app, "LOUDNESS");
    assert!(loud.starts_with("OK "), "LOUDNESS: {loud}");
    let lufs: f64 = field(&loud, "integrated").parse().expect("integrated LUFS");
    assert!((lufs - (-16.0)).abs() <= 0.5, "expected -16 LUFS within 0.5 LU, got {lufs} ({loud})");
}
