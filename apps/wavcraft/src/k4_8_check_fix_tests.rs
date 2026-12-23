//! K4.8: `CHECK fix <row>` runs the row's suggested fix as one History step and the list becomes
//! `after_fix` of the old one; any other move of history marks the list stale (`stale=1`).
//!
//! Headless, with the silent output, each test re-running itself in a child process as
//! k3_4_check_nav_tests.rs does.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::check_fix;
use super::*;

#[path = "k4_8_check_fix_tests/before_after.rs"]
mod before_after;
#[path = "k4_8_check_fix_tests/bounded_swap.rs"]
mod bounded_swap;
#[path = "k4_8_check_fix_tests/core_fixes.rs"]
mod core_fixes;
#[path = "k4_8_check_fix_tests/guards_and_cancel.rs"]
mod guards_and_cancel;
#[path = "k4_8_check_fix_tests/new_play.rs"]
mod new_play;
#[path = "k4_8_check_fix_tests/staleness_and_limits.rs"]
mod staleness_and_limits;
#[path = "k4_8_check_fix_tests/support.rs"]
mod support;

use support::*;

const RATE: u32 = 8_000;
/// 20 s at 8 kHz.
const FRAMES: u32 = 20 * RATE;
/// Dead air on both channels, 1.0 s to 4.5 s.
const DEAD: std::ops::Range<u32> = RATE..(RATE * 9 / 2);
/// Clipped stretch on the left channel, 6.0 s to 6.2 s.
const CLIP: std::ops::Range<u32> = 6 * RATE..(6 * RATE + RATE / 5);
/// DC offset on the left channel, 12 s to 14 s.
const DC: std::ops::Range<u32> = 12 * RATE..14 * RATE;

/// Re-run the calling test inside a child process with silent audio output enabled.
fn ran_in_silent_child(module: &str, name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return false;
    }
    let mod_path = module.split_once("::").map_or(module, |(_, rest)| rest);
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("{mod_path}::{name}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the test with silent output");
    assert!(status.success(), "{name} failed with silent output");
    true
}

/// A 16-bit 8 kHz stereo WAV of a quiet sawtooth with the three faults above planted.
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
        let (mut left, mut right) = (base, base);
        if DEAD.contains(&i) {
            (left, right) = (0, 0);
        } else if CLIP.contains(&i) {
            left = if (i / 8) % 2 == 0 { 32767 } else { -32767 };
        } else if DC.contains(&i) {
            left = base.saturating_add(4000);
        }
        out.extend_from_slice(&left.to_le_bytes());
        out.extend_from_slice(&right.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Create and return an empty scratch directory scoped to one test name.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-k4-8-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}
