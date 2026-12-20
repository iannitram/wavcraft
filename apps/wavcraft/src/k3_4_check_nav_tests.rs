//! K3.4 (locked): `check.next` (F6) and `check.prev` (Shift+F6) move to the next or previous
//! Episode Check finding, select its range and play it. Each clip gives two rows with the same
//! range (Clipping, then True peak), so the step follows the current row while the selection is
//! still that row's range, and goes by the cursor (the selection start) otherwise.
//!
//! These run on the headless window with the silent output: each test re-runs itself in a child
//! process with `WAVCRAFT_NO_AUDIO=1`, as b2_1_spectral_toggle_tests.rs does, so nothing plays
//! through a real device and `playing=` is reliable.

#[path = "k3_4_check_nav_tests/cases.rs"]
mod cases;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) use super::*;

const RATE: u32 = 48_000;
/// 12 s at 48 kHz.
const FRAMES: u32 = 12 * RATE;
/// The four rows `CHECK list` gives for the test file: a Clipping and a True peak row per clip.
const ROWS: &str = "OK rows=4 0,Clipping,144000,153600;1,True peak,144000,153600;2,Clipping,432000,441600;3,True peak,432000,441600";
pub(super) const CLIP_1: &str = "144000-153600";
pub(super) const CLIP_2: &str = "432000-441600";

/// True when this is the parent run: it ran `child_mod::name` in a child with the silent output,
/// and the caller returns.
pub(super) fn ran_in_silent_child(child_mod: &str, name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return false;
    }
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("app::k3_4_check_nav_tests::{child_mod}::{name}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the test with silent output");
    assert!(status.success(), "{child_mod}::{name} failed with silent output");
    true
}

/// A 16-bit 48 kHz stereo WAV, 12 s of a quiet sawtooth, the left channel at full scale for
/// 200 ms at 3.0 s (144000) and at 9.0 s (432000): long enough that a play of either is still running
/// when the test reads `playing=` just after starting it. The sign flips every 48 samples, so the
/// stretch is clipped but has no DC offset (which would add a finding).
fn write_wav(path: &Path) {
    let data_len = FRAMES * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    for part in [&b"RIFF"[..], &(36 + data_len).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for part in [&RATE.to_le_bytes()[..], &(RATE * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &data_len.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for i in 0..FRAMES {
        let base = (5000.0 * (f64::from(i % 97) / 48.0 - 1.0)) as i16;
        let clipped = (144_000..153_600).contains(&i) || (432_000..441_600).contains(&i);
        out.extend_from_slice(&(if clipped { if (i / 48) % 2 == 0 { 32767 } else { -32767 } } else { base }).to_le_bytes());
        out.extend_from_slice(&base.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// A fresh scratch folder for one test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-k3-4-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Run frames (opening, the check's poll) until `done` or 60 s.
fn frames_until(app: &mut WaveApp, done: impl Fn(&mut WaveApp) -> bool) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.check_run.poll();
        });
        output.textures_delta.clear();
        if done(app) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Send one control request line to the headless window.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// The test file open in the silent window, not yet checked.
pub(super) fn opened(dir: &Path) -> WaveApp {
    let wav = dir.join("clips.wav");
    write_wav(&wav);
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    (app.settings_path, app.recent_path) = (None, None);
    assert!(app.player.info().test_sink, "the silent output is in use");
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    frames_until(&mut app, |a| a.opening.is_none());
    app
}

/// The test file open and checked, with the four rows of `ROWS`.
pub(super) fn checked(dir: &Path) -> WaveApp {
    let mut app = opened(dir);
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    frames_until(&mut app, |a| ask(a, "CHECK state").starts_with("OK running=0 progress=100 "));
    assert_eq!(ask(&mut app, "CHECK list"), ROWS);
    app
}

/// After `KEY key`: (the current row from `CHECK state`, `selection=` and `playing=` from STATE).
pub(super) fn press(app: &mut WaveApp, key: &str) -> (String, String, String) {
    let answer = ask(app, &format!("KEY {key}"));
    assert!(answer.starts_with("OK command=check."), "KEY {key}: {answer}");
    let field = |line: &str, name: &str| line.split(' ').find_map(|f| f.strip_prefix(name)).unwrap_or("?").to_string();
    let check = ask(app, "CHECK state");
    let state = ask(app, "STATE");
    (field(&check, "row="), field(&state, "selection="), field(&state, "playing="))
}

/// Expected `(row, selection, playing)` tuple for a finding currently playing.
pub(super) fn at(row: &str, selection: &str) -> (String, String, String) {
    (row.to_string(), selection.to_string(), "1".to_string())
}
