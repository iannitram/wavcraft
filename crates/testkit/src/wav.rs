//! Streaming WAV/RF64 writer, sample quantisation, and waveform helpers.

mod helpers;

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub(crate) use helpers::{invalid, sine, write_wav};

/// How samples are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Int16,
    Int24,
    Float32,
}

impl Encoding {
    /// Returns the number of bytes used to encode one sample.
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
        let mut out = BufWriter::with_capacity(1 << 20, File::create(path)?);
        helpers::write_header(&mut out, channels, sample_rate, encoding, frames, bytes, data_len)?;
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
