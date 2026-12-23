//! Windows-only test helpers for invoking the `wavcraft.com` console companion binary.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Create a clean scratch directory under the system temp folder.
pub(super) fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("wavcraft-1695-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("scratch directory");
    path
}

/// The companion under test: `WAVCRAFT_COMPANION_EXE` when set, else the `wavcraft_com` bin of
/// this package, which cargo builds beside the `wavcraft` binary.
pub(super) fn companion_exe() -> PathBuf {
    let path = match (std::env::var_os("WAVCRAFT_COMPANION_EXE"), option_env!("CARGO_BIN_EXE_wavcraft_com")) {
        (Some(value), _) => PathBuf::from(value),
        (None, Some(built)) => PathBuf::from(built),
        (None, None) => PathBuf::from(env!("CARGO_BIN_EXE_wavcraft")).with_file_name("wavcraft_com.exe"),
    };
    assert!(path.is_file(), "the companion binary is not built at {}; add the `wavcraft_com` bin or set WAVCRAFT_COMPANION_EXE", path.display());
    path
}

/// Write a mono 16-bit PCM WAV with deterministic non-zero samples.
pub(super) fn write_wav(path: &Path) -> Vec<i16> {
    let samples: Vec<i16> = (0..4096).map(|i| ((i * 7919) % 20001) as i16 - 10000).collect();
    let size = (samples.len() * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&48_000u32.to_le_bytes());
    bytes.extend_from_slice(&96_000u32.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for sample in &samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).expect("source WAV");
    samples
}

/// A 16-bit PCM WAV of silence with the given rate, channel count and frame count.
pub(super) fn write_silent_wav(path: &Path, rate: u32, channels: u16, frames: u32) {
    let block = channels * 2;
    let size = frames * u32::from(block);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    bytes.extend_from_slice(&block.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.resize(bytes.len() + size as usize, 0);
    std::fs::write(path, bytes).expect("source WAV");
}

/// A 16-bit stereo WAV of 20000 frames at 48 kHz.
pub(super) fn write_stereo_tone(path: &Path) {
    const FRAMES: u32 = 20_000;
    let data_len = FRAMES * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..FRAMES {
        let v = (100 * ((i % 100) + 1)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&(-v).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the stereo tone");
}

/// `exe <args...>` with `--session-dir <sessions>` appended, like `tests/cli.rs`'s `run`.
pub(super) fn run_exe(exe: &Path, args: &[&str], sessions: &Path) -> Output {
    Command::new(exe)
        .args(args)
        .arg("--session-dir")
        .arg(sessions)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("run the companion")
}

/// Run the companion binary with `args` and `--session-dir <sessions>`.
pub(super) fn run(args: &[&str], sessions: &Path) -> Output {
    run_exe(&companion_exe(), args, sessions)
}
