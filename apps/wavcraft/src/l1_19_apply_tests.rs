//! L1.19, app half (locked, #1794): a transcription that finishes after the document was edited is
//! kept. The shifts made since the run's starting History step are folded into it and it is pushed
//! as the "Transcribe" step; when that step can no longer be reached, nothing is pushed. Driven
//! through the real window's `control_request` on eframe's headless context.
//!
//! No test here depends on thread timing. A result is taken in only by `poll_transcript`, which the
//! helpers reach through `TRANSCRIPT state` and nothing else (no whole UI frame runs). So every edit
//! made between `TRANSCRIPT run` and `take_in` comes before the result is taken in, whether or not
//! the worker has finished by then.
//!
//! Each test runs again in a child process with `WAVCRAFT_FAKE_SPEECH=1`: the fake engine hears one
//! word `w<k>` per window, from 1.0 s to 1.5 s into it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

#[path = "l1_19_apply_tests/history_ordering.rs"]
mod history_ordering;
#[path = "l1_19_apply_tests/shift_folding.rs"]
mod shift_folding;
#[path = "l1_19_apply_tests/support.rs"]
mod support;
#[path = "l1_19_apply_tests/unreachable_step.rs"]
mod unreachable_step;

use support::*;

const RATE: u32 = 48_000;
/// 65 s: three transcription windows, starting at 0 s, 29 s and 58 s.
const FRAMES: u64 = 65 * 48_000;

/// What the fake engine hears in the unedited file, in source frames.
const W0: (u64, u64) = (48_000, 72_000);
const W1: (u64, u64) = (1_440_000, 1_464_000);
const W2: (u64, u64) = (2_832_000, 2_856_000);

/// Runs the calling test again in a child process that has the fake speech engine selected before
/// its threads start, and returns true when it did, so the caller returns. `set_var` is unsafe while
/// other test threads may read the environment.
fn fake_speech_child(module: &str, name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_FAKE_SPEECH").as_deref() == Some(OsStr::new("1")) {
        return false;
    }
    let module = module.split_once("::").expect("a module path inside the crate").1;
    let path = format!("{module}::{name}");
    let out = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", path.as_str()])
        .env("WAVCRAFT_FAKE_SPEECH", "1")
        .env("WAVCRAFT_NO_AUDIO", "1")
        .output()
        .expect("run the test with the fake speech engine");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "{path} failed with the fake speech engine:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    true
}

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-l1-19-{}-{name}", std::process::id()));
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

/// A 16-bit mono WAV, `FRAMES` long, of a loud square wave (no pauses for the windows to end on).
fn write_wav(path: &Path) {
    let data_len = u32::try_from(FRAMES * 2).expect("a small file");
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
    for i in 0..FRAMES {
        let v: i16 = if i % 200 < 100 { 8_000 } else { -8_000 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// A window with no settings or recent-files file, its session folder in `scratch`.
fn window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}
