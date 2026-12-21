//! Deterministic PCM WAV generation and headless read-back helpers for `headless_window_parity`.

use std::path::Path;

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;

/// Two channels of distinct, deterministic 16-bit samples (never -32768, so inverting is exact).
/// The same samples as `apps/wavcraft/src/n1_parity_tests.rs`.
pub(super) fn source_samples() -> Vec<Vec<i32>> {
    let l = (0..super::SOURCE_FRAMES).map(|i| ((i * 7919) % 20_001) as i32 - 10_000).collect();
    let r = (0..super::SOURCE_FRAMES).map(|i| ((i * 104_729) % 20_011) as i32 - 10_005).collect();
    vec![l, r]
}

/// A plain PCM WAV, 16-bit, 48 kHz, interleaved.
pub(super) fn write_wav(path: &Path, channels: &[Vec<i32>]) -> std::io::Result<()> {
    let ch = channels.len() as u16;
    let frames = channels.first().map_or(0, Vec::len);
    let data_len = (frames * usize::from(ch) * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000 * u32::from(ch) * 2).to_le_bytes());
    out.extend_from_slice(&(ch * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for f in 0..frames {
        for c in channels {
            let v = c.get(f).copied().unwrap_or(0) as i16;
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    std::fs::write(path, out)
}

/// Every channel of the saved file at `file`, as 16-bit sample values, read by a fresh `Headless`.
pub(super) fn read_saved(sessions: &Path, file: &Path) -> Result<Vec<Vec<i32>>, String> {
    let mut reader = Headless::new(sessions);
    let reply = reader.answer_line(&format!("OPEN {}", file.display()));
    if reply != "OK" {
        return Err(format!("reading {}: {reply}", file.display()));
    }
    let doc = reader.document().ok_or_else(|| "no document after OPEN".to_string())?;
    let frames = doc.len_frames() as usize;
    let mut channels = Vec::new();
    for ch in 0..doc.channel_count() {
        let mut buf = vec![0f32; frames];
        let n = doc.read(ch, 0, &mut buf).map_err(|e| format!("{e:?}"))?;
        if n != buf.len() {
            return Err(format!("reading {}: channel {ch} gave {n} of {frames} frames", file.display()));
        }
        channels.push(buf.iter().map(|v| (v * 32_768.0).round() as i32).collect());
    }
    Ok(channels)
}
