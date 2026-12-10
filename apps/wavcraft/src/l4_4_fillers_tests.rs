//! L4.4 (locked): the `FILLERS` control verb lists the fillers and pauses of the open
//! transcript, removes fillers as one History step ("Remove Fillers"), and shortens pauses to a
//! kept length as one History step ("Shorten Pauses").
//!
//! Driven through the real window's `control_request` on eframe's headless context, the way
//! l1_12_sidecar_tests.rs does it: a 30 s 48 kHz file is written with a transcript sidecar of
//! three fillers and one 2.0 s pause, then opened with `OPEN` (not through the verb under test).

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

use wavcraft_core::transcript::{self, Transcript, Word};

const RATE: u32 = 48_000;
/// 30 s at 48 kHz.
const FRAMES: u32 = 1_440_000;
/// The one long gap between words: 2.0 s at 48 kHz.
const PAUSE: u64 = 96_000;

/// Near-silence reaches this far either side of a filler word: word times are only good to tens
/// of milliseconds, so a real pause around a filler is a little wider than its timestamps.
const SILENCE_PAD: u64 = 480;

/// A 16-bit, 48000 Hz, mono WAV, `FRAMES` long: a quiet ramp for speech, and near-silence (zeros)
/// around each filler word and through the long pause. Every filler is bounded by louder speech,
/// like a real filler pause, so `delete_fillers`' quiet-edge snapping leaves its edges on the word
/// times and removes the word whole (on a plain ramp the snapped cuts miss the words).
fn write_wav(path: &Path) {
    let data_len = FRAMES * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    let t = words();
    let mut quiet: Vec<std::ops::Range<u64>> = transcript::filler::fillers(&t, &transcript::filler::DEFAULT_FILLERS)
        .into_iter()
        .map(|w| t.words[w].start.saturating_sub(SILENCE_PAD)..t.words[w].end + SILENCE_PAD)
        .collect();
    quiet.push(132_000..132_000 + PAUSE);
    for i in 0..FRAMES {
        let silent = quiet.iter().any(|r| r.contains(&u64::from(i)));
        let v = if silent { 0 } else { (100 * ((i % 100) + 1)) as i16 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Seven words with three fillers ("um", "uh", "umm") and one 2.0 s gap before "end".
fn words() -> Transcript {
    let word = |text: &str, start: u64, end: u64| Word { text: text.to_string(), start, end };
    Transcript::new(
        RATE,
        vec![
            word("hello", 48_000, 72_000),
            word("um", 72_000, 84_000),
            word("world", 84_000, 96_000),
            word("uh", 96_000, 108_000),
            word("again", 108_000, 120_000),
            word("umm", 120_000, 132_000),
            word("end", 132_000 + PAUSE, 144_000 + PAUSE),
        ],
    )
}

/// A fresh scratch folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-l4-4-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window with no settings or recent-files file, its session folder under `dir`.
fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Run frames until nothing is opening, saving, queued or rebuilding.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
            app.finish_rebuild();
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save && app.rebuilding.is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One control line, then frames until the window settles.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

fn steps(app: &mut WaveApp) -> usize {
    let state = ask(app, "STATE");
    field(&state, "steps").parse().expect("STATE steps")
}

fn frames(app: &mut WaveApp) -> u64 {
    let state = ask(app, "STATE");
    field(&state, "frames").parse().expect("STATE frames")
}

/// Open `wav` (with its sidecar) through the app.
fn open(app: &mut WaveApp, wav: &Path) {
    assert_eq!(ask(app, &format!("OPEN {}", wav.display())), "OK", "OPEN {}", wav.display());
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", wav.display());
}

/// Write the 30 s file and its sidecar, return the window with the file open.
fn opened(name: &str) -> (PathBuf, WaveApp) {
    let dir = scratch(name);
    let wav = dir.join("episode.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &words()).expect("write the sidecar");
    let mut app = window(&dir);
    open(&mut app, &wav);
    assert_eq!(frames(&mut app), u64::from(FRAMES), "the 30 s file is open");
    (dir, app)
}

#[test]
fn l4_4_list_counts_three_fillers_and_one_pause() {
    // Catches: FILLERS not wired (ERR unknown request), a constant answer, or the default pause
    // length miscounted (0 instead of 1).
    let (_dir, mut app) = opened("list");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=3 pauses=1");
}

#[test]
fn l4_4_remove_all_is_one_step_and_leaves_no_fillers() {
    // Catches: remove all doing nothing (steps unchanged, fillers still 3), one step per filler,
    // or removing more than the three fillers.
    let (_dir, mut app) = opened("remove");
    let before = steps(&mut app);
    let answer = ask(&mut app, "FILLERS remove all");
    assert_eq!(answer, "OK removed=3", "FILLERS remove all: {answer}");
    assert_eq!(steps(&mut app), before + 1, "remove all is one History step");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=0 pauses=1", "the 2.0 s pause is still there");
}

#[test]
fn l4_4_shorten_500_removes_72000_frames_in_one_step() {
    // Catches: shorten not wired, a fixed removal, or a step per pause. A 2.0 s pause kept to
    // 0.5 s gives up 96,000 - 24,000 = 72,000 frames.
    let (_dir, mut app) = opened("shorten-500");
    let before_frames = frames(&mut app);
    let before_steps = steps(&mut app);
    let answer = ask(&mut app, "FILLERS shorten 500");
    assert_eq!(answer, "OK removed_frames=72000", "FILLERS shorten 500: {answer}");
    assert_eq!(before_frames - frames(&mut app), 72_000, "shorten 500 removes 72,000 frames");
    assert_eq!(steps(&mut app), before_steps + 1, "shorten is one History step");
}

#[test]
fn l4_4_shorten_250_removes_84000_frames() {
    // Catches: a hard-coded 72,000/fixed answer: another keep length must remove another number.
    // 96,000 - 12,000 = 84,000 frames go.
    let (_dir, mut app) = opened("shorten-250");
    let before_frames = frames(&mut app);
    let answer = ask(&mut app, "FILLERS shorten 250");
    assert_eq!(answer, "OK removed_frames=84000", "FILLERS shorten 250: {answer}");
    assert_eq!(before_frames - frames(&mut app), 84_000, "shorten 250 removes 84,000 frames");
}

#[test]
fn l4_4_bad_arguments_answer_err_and_change_nothing() {
    // Catches: a verb that accepts or silently ignores what it cannot do: every bad line must be
    // an ERR and leave frames, steps and the list exactly as they were.
    let (_dir, mut app) = opened("bad");
    let before_frames = frames(&mut app);
    let before_steps = steps(&mut app);
    for line in ["FILLERS banana", "FILLERS shorten -3", "FILLERS remove 99"] {
        let answer = ask(&mut app, line);
        assert!(answer.starts_with("ERR "), "{line} answers ERR: {answer}");
        assert_eq!(frames(&mut app), before_frames, "{line} changed the length");
        assert_eq!(steps(&mut app), before_steps, "{line} added a step");
    }
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=3 pauses=1", "the bad lines changed nothing");
}
