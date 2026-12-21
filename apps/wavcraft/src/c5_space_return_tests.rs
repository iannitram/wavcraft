//! Tests for C5.5: Space, then Space, with Return on Stop on and then off. Both presses are control
//! lines (`KEY Space`) through `control_request`, so the key table is in the path, on the headless
//! window with `WAVCRAFT_NO_AUDIO=1` (the silent sink moves the playhead in real time).
use std::ffi::OsStr;
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;
use crate::player::{OutputChoice, Player};
use wavcraft_core::{AudioBuffer, Document};

#[path = "c5_space_return_tests/return_on_off.rs"]
mod return_on_off;

/// Where the cursor is when each play starts.
pub(super) const START: usize = 1_000;
/// Ten seconds at 48 kHz: a play is still running when the second Space comes.
pub(super) const FRAMES: usize = 480_000;

/// Runs the test at `path` (its full path) again in a child process that has `WAVCRAFT_NO_AUDIO=1`
/// before its threads start, and returns true when it did, so the caller returns. Nothing sets the
/// variable in this process: `set_var` is unsafe while other test threads may read the environment.
pub(super) fn silent_child(path: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(OsStr::new("1")) {
        return false;
    }
    let out = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", path])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .output()
        .expect("run the test with silent output");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "{path} failed with silent output:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    true
}

/// A player on the silent sink (no test needs a device). A test that calls this, directly or through
/// `a_window`, starts with `silent_child`.
fn silent_player() -> Player {
    let p = Player::new(OutputChoice::default(), ChannelMap::default(), Quality::default());
    assert!(p.has_output() && p.info().test_sink, "the silent sink is the output");
    p
}

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Creates a unique scratch directory for a single test run.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-c5-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The window as the program builds it, with its session folder in `scratch`. Its settings file and
/// recent-files list are cut loose at once, so nothing a test does is written to the user's own.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let _ = silent_player();
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    assert!(app.sessions.path.starts_with(&scratch.0), "the window's sessions are in the scratch folder, not {}", app.sessions.path.display());
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Builds a mono ramp document state of `n` frames at 48 kHz.
fn ramp(n: usize) -> DocState {
    Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![(0..n).map(|i| i as f32).collect()] }).expect("a ramp document").state
}

/// One control line, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a STATE answer.
pub(super) fn field(state: &str, key: &str) -> String {
    state.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// The playhead frame in a STATE answer (`pos=`).
pub(super) fn pos(app: &mut WaveApp) -> usize {
    field(&ask(app, "STATE"), "pos").parse().unwrap_or(usize::MAX)
}

/// Load a ten-second file, let its rebuild finish, and put the cursor at `START` with nothing selected.
pub(super) fn a_long_file_with_the_cursor_at_start(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    app.add_document(ramp(FRAMES), &ctx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.rebuilding.is_some() && Instant::now() < deadline {
        app.finish_rebuild();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(app.rebuilding.is_none(), "the file finished rebuilding");
    assert_eq!(app.doc.as_ref().map(Document::frames), Some(FRAMES));
    app.selection = Selection::at(START);
}

/// Wait (up to five seconds) until the silent sink has moved the playhead past `START`.
pub(super) fn wait_until_the_playhead_moves(app: &mut WaveApp) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let at = pos(app);
        if at > START || Instant::now() >= deadline {
            return at;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
