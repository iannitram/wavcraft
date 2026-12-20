//! Streaming WAV/RF64 writer, sample quantisation, and waveform helpers.

use std::f64::consts::TAU;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// How samples are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Int16,
    Int24,
    Float32,
}

impl Encoding {
    fn bytes(self) -> usize {
        match self {
            Encoding::Int16 => 2,
            Encoding::Int24 => 3,
            Encoding::Float32 => 4,
        }
    }
}

/// A WAV file written front to back: the header first (the length is known in advance), then
/// interleaved samples in as many calls as suit the caller. Integer samples are
/// `round(x * 2^(bits-1))`, clamped: the exact inverse of how `soundcraft-audio-io` reads them.
pub struct WavWriter {
    out: BufWriter<File>,
    encoding: Encoding,
    /// Samples (not frames) still owed.
    remaining: u64,
    data_len: u64,
    bytes: Vec<u8>,
}

impl WavWriter {
    /// Create `path` for `frames` frames of `channels` channels. Above 4 GiB the file is RF64
    /// (`RF64` with a `ds64` chunk holding the 64-bit sizes, EBU Tech 3306).
    pub fn create(path: &Path, channels: u16, sample_rate: u32, encoding: Encoding, frames: u64) -> io::Result<WavWriter> {
        let bytes = encoding.bytes() as u64;
        let data_len = frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(bytes)).ok_or_else(|| invalid("WAV too long"))?;
        let float = encoding == Encoding::Float32;
        // fmt (16, or 18 with cbSize for a non-PCM tag) and, for float, a fact chunk.
        let fmt_len: u32 = if float { 18 } else { 16 };
        let fact = if float { 12 } else { 0 };
        let riff_len = 4 + (8 + u64::from(fmt_len)) + fact + 8 + data_len + (data_len & 1);
        let rf64 = u32::try_from(riff_len).is_err();
        let block_align = channels.checked_mul(bytes as u16).ok_or_else(|| invalid("too many channels"))?;
        let mut out = BufWriter::with_capacity(1 << 20, File::create(path)?);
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
        Ok(WavWriter { out, encoding, remaining: frames * u64::from(channels), data_len, bytes: Vec::new() })
    }

    /// Append interleaved samples (full scale is ±1.0).
    pub fn write(&mut self, interleaved: &[f64]) -> io::Result<()> {
        let n = interleaved.len() as u64;
        if n > self.remaining {
            return Err(invalid("more samples than the header promised"));
        }
        self.remaining -= n;
        self.bytes.clear();
        for &x in interleaved {
            match self.encoding {
                Encoding::Int16 => self.bytes.extend_from_slice(&(quantize(x, 16) as i16).to_le_bytes()),
                Encoding::Int24 => self.bytes.extend_from_slice(&quantize(x, 24).to_le_bytes()[..3]),
                Encoding::Float32 => self.bytes.extend_from_slice(&(x as f32).to_le_bytes()),
            }
        }
        self.out.write_all(&self.bytes)
    }

    /// Check every promised sample was written, pad, and flush.
    pub fn finish(mut self) -> io::Result<()> {
        if self.remaining != 0 {
            return Err(invalid("fewer samples than the header promised"));
        }
        if self.data_len & 1 == 1 {
            self.out.write_all(&[0])?;
        }
        self.out.flush()
    }
}

/// `x` (full scale ±1) as a `bits`-bit integer, rounded and clamped; NaN is 0.
/// Returns `0` when `bits` is outside `1..=32`.
pub fn quantize(x: f64, bits: u32) -> i32 {
    if !(1..=32).contains(&bits) {
        return 0;
    }
    let scale = f64::from(1u32 << (bits - 1));
    let x = if x.is_nan() { 0.0 } else { x };
    (x * scale).round().clamp(-scale, scale - 1.0) as i32
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantize_guards_out_of_range_bits_and_non_finite_samples() {
        assert_eq!(quantize(0.5, 0), 0);
        assert_eq!(quantize(0.5, 33), 0);
        assert_eq!(quantize(0.5, 65), 0);
        assert_eq!(quantize(f64::NAN, 16), 0);
        assert_eq!(quantize(f64::INFINITY, 16), 32_767);
        assert_eq!(quantize(f64::NEG_INFINITY, 16), -32_768);
        assert_eq!(quantize(1.0, 32), i32::MAX);
        assert_eq!(quantize(-1.0, 32), i32::MIN);
    }
}
