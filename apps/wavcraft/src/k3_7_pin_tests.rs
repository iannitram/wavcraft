//! K3.7 (locked): `CHECK pin <n>` and a pointer click on a finding pin drawn on the Episode Map
//! do exactly what `CHECK click <n>` does: select that finding's range (the row of `CHECK list`),
//! set it as the checked row and start playing. `<n>` is the row index of `CHECK list`.
//!
//! These run on the headless window with the silent output: each test re-runs itself in a child
//! process with `WAVCRAFT_NO_AUDIO=1`, as k3_4_check_nav_tests.rs does, so nothing plays through a
//! real device.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) use super::*;

pub(super) const RATE: u32 = 48_000;
/// 12 s at 48 kHz.
pub(super) const FRAMES: u32 = 12 * RATE;
/// The four rows `CHECK list` gives for the test file: a Clipping and a True peak row per clip.
pub(super) const ROWS: &str = "OK rows=4 0,Clipping,144000,144480;1,True peak,144000,144480;2,Clipping,432000,432480;3,True peak,432000,432480";
/// The Episode Map as the navigator paints it in the click tests: a 1400 x 800 screen.
pub(super) const MAP_W: f32 = 1400.0;
/// Height of the Episode Map screen in the click tests.
pub(super) const MAP_H: f32 = 800.0;

#[path = "k3_7_pin_tests/control_pin.rs"]
mod control_pin;
#[path = "k3_7_pin_tests/map_click.rs"]
mod map_click;
#[path = "k3_7_pin_tests/map_helpers.rs"]
mod map_helpers;

/// True when this is the parent run: it ran `child_mod::name` in a child with the silent output,
/// and the caller returns.
pub(super) fn ran_in_silent_child(child_mod: &str, name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return false;
    }
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("app::k3_7_pin_tests::{child_mod}::{name}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the test with silent output");
    assert!(status.success(), "{name} failed with silent output");
    true
}

/// A 16-bit 48 kHz stereo WAV, 12 s of a quiet sawtooth, the left channel at full scale for
/// 480 frames at 3.0 s (144000) and at 9.0 s (432000).
pub(super) fn write_wav(path: &Path) {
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
        let clipped = (144_000..144_480).contains(&i) || (432_000..432_480).contains(&i);
        out.extend_from_slice(&(if clipped { 32767 } else { base }).to_le_bytes());
        out.extend_from_slice(&base.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Create and return a clean scratch directory for a K3.7 test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-k3-7-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Run frames (opening, the check's poll) until `done` or 60 s.
pub(super) fn frames_until(app: &mut WaveApp, done: impl Fn(&mut WaveApp) -> bool) {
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

/// Send one control line to the window and return its reply.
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

/// A `key=value` field of a control answer.
pub(super) fn field(answer: &str, key: &str) -> String {
    let prefix = format!("{key}=");
    answer.split_whitespace().find_map(|w| w.strip_prefix(&prefix)).unwrap_or("?").to_string()
}

/// The selection of the open document as `start-end`, from STATE.
pub(super) fn selection(app: &mut WaveApp) -> String {
    let state = ask(app, "STATE");
    field(&state, "selection")
}
