//! WAV/RF64 header serialization and waveform file generation helpers.

use std::f64::consts::TAU;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{Encoding, WavWriter};

/// Writes a RIFF WAVE or RF64 (`ds64`) header followed by `fmt `, optional `fact`, and `data`.
pub(super) fn write_header(
    out: &mut impl Write,
    channels: u16,
    sample_rate: u32,
    encoding: Encoding,
    frames: u64,
    bytes: u64,
    data_len: u64,
) -> io::Result<()> {
    let float = encoding == Encoding::Float32;
    // fmt (16, or 18 with cbSize for a non-PCM tag) and, for float, a fact chunk.
    let fmt_len: u32 = if float { 18 } else { 16 };
    let fact = if float { 12 } else { 0 };
    let riff_len = 4 + (8 + u64::from(fmt_len)) + fact + 8 + data_len + (data_len & 1);
    let rf64 = u32::try_from(riff_len).is_err();
    let block_align = channels.checked_mul(bytes as u16).ok_or_else(|| invalid("too many channels"))?;
    if rf64 {
        // ds64: RIFF size, data size, sample count (frames), table length.
        out.write_all(b"RF64")?;
        out.write_all(&u32::MAX.to_le_bytes())?;
        out.write_all(b"WAVEds64")?;
        out.write_all(&28u32.to_le_bytes())?;
        out.write_all(&(riff_len + 36).to_le_bytes())?;
        out.write_all(&data_len.to_le_bytes())?;
        out.write_all(&frames.to_le_bytes())?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(b"fmt ")?;
    } else {
        out.write_all(b"RIFF")?;
        out.write_all(&(riff_len as u32).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
    }
    out.write_all(&fmt_len.to_le_bytes())?;
    out.write_all(&(if float { 3u16 } else { 1u16 }).to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or_else(|| invalid("sample rate too high"))?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
    if float {
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(b"fact")?;
        out.write_all(&4u32.to_le_bytes())?;
        out.write_all(&u32::try_from(frames).unwrap_or(u32::MAX).to_le_bytes())?;
    }
    out.write_all(b"data")?;
    out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
    Ok(())
}

/// Builds an [`io::ErrorKind::InvalidData`] error with `what` as its message.
pub(crate) fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Write a whole file from a generator of one interleaved second (or less) at a time.
pub(crate) fn write_wav(
    path: &Path,
    channels: u16,
    rate: u32,
    encoding: Encoding,
    frames: u64,
    mut chunk: impl FnMut(u64, &mut Vec<f64>),
) -> io::Result<PathBuf> {
    let mut wav = WavWriter::create(path, channels, rate, encoding, frames)?;
    let mut buf = Vec::new();
    let mut at = 0u64;
    while at < frames {
        let n = (frames - at).min(u64::from(rate));
        buf.clear();
        for frame in at..at + n {
            chunk(frame, &mut buf);
        }
        wav.write(&buf)?;
        at += n;
    }
    wav.finish()?;
    Ok(path.to_path_buf())
}

/// A sine of `hz` at frame `n` of a file at `rate`, with the phase taken modulo one second so
/// that long files lose no precision (every frequency here is a whole number of Hz).
pub(crate) fn sine(hz: u32, n: u64, rate: u32) -> f64 {
    let rate64 = u64::from(rate);
    let cycle = (u64::from(hz) * (n % rate64)) % rate64;
    (TAU * cycle as f64 / rate64 as f64).sin()
}
