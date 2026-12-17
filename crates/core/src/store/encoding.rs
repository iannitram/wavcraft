//! On-disk sample encodings, exact conversions, and positioned file I/O.

use std::fs::File;
use std::io::{self, BufWriter, Write};

/// How a block's samples are stored in its pack. The bytes it takes are `frames × width`.
///
/// Every value of the two integer encodings is exact in `f32`, and reads convert with the same
/// arithmetic open uses for a 16- or 24-bit source (`soundcraft-audio-io`'s), so a block reads
/// back bit-identical whatever its encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Encoding {
    /// Little-endian `f32` (4 bytes). New audio (effects, crossfades, mixes) is always this.
    #[default]
    F32,
    /// Little-endian `i16` (2 bytes); reads as `v / 32768`.
    I16,
    /// 24-bit two's complement, 3 bytes little-endian (sign-extended on read); reads as
    /// `v / 8388608`.
    I24,
}

impl Encoding {
    /// Bytes per sample on disk.
    pub const fn width(self) -> u64 {
        match self {
            Encoding::F32 => 4,
            Encoding::I16 => 2,
            Encoding::I24 => 3,
        }
    }
}

/// The range of a 24-bit sample.
pub const I24_MIN: i32 = -(1 << 23);
pub const I24_MAX: i32 = (1 << 23) - 1;

/// An `i16` sample as `f32`: exactly what open does for 16-bit PCM.
#[inline]
pub fn i16_to_f32(v: i16) -> f32 {
    f32::from(v) / 32_768.0
}

/// A 24-bit sample (in an `i32`) as `f32`: exactly what open does for 24-bit PCM.
#[inline]
pub fn i24_to_f32(v: i32) -> f32 {
    v as f32 / 8_388_608.0
}

/// The `i16` that reads back as exactly `x` (same bits), if there is one.
#[inline]
pub fn f32_to_i16_exact(x: f32) -> Option<i16> {
    let v = i16::try_from((x * 32_768.0) as i32).ok()?;
    (i16_to_f32(v).to_bits() == x.to_bits()).then_some(v)
}

/// The 24-bit integer that reads back as exactly `x` (same bits), if there is one.
#[inline]
pub fn f32_to_i24_exact(x: f32) -> Option<i32> {
    let v = (x * 8_388_608.0) as i32;
    if !(I24_MIN..=I24_MAX).contains(&v) {
        return None;
    }
    (i24_to_f32(v).to_bits() == x.to_bits()).then_some(v)
}

/// Convert the little-endian samples of `encoding` in `raw` to `f32` in `out`.
pub(super) fn decode_ints(encoding: Encoding, raw: &[u8], out: &mut [f32]) {
    match encoding {
        Encoding::I16 => {
            for (o, s) in out.iter_mut().zip(raw.as_chunks::<2>().0) {
                *o = i16_to_f32(i16::from_le_bytes(*s));
            }
        }
        Encoding::I24 => {
            for (o, s) in out.iter_mut().zip(raw.as_chunks::<3>().0) {
                *o = i24_to_f32(i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8);
            }
        }
        Encoding::F32 => {
            for (o, s) in out.iter_mut().zip(raw.as_chunks::<4>().0) {
                *o = f32::from_le_bytes(*s);
            }
        }
    }
}

/// Integer samples are packed into a small stack buffer this many at a time before writing.
const PACK_SAMPLES: usize = 4_096;

pub(super) fn write_i16(out: &mut BufWriter<File>, samples: &[i16]) -> io::Result<()> {
    let mut buf = [0u8; PACK_SAMPLES * 2];
    for chunk in samples.chunks(PACK_SAMPLES) {
        for (b, v) in buf.as_chunks_mut::<2>().0.iter_mut().zip(chunk) {
            *b = v.to_le_bytes();
        }
        out.write_all(&buf[..chunk.len() * 2])?;
    }
    Ok(())
}

pub(super) fn write_i24(out: &mut BufWriter<File>, samples: &[i32]) -> io::Result<()> {
    let mut buf = [0u8; PACK_SAMPLES * 3];
    for chunk in samples.chunks(PACK_SAMPLES) {
        for (b, v) in buf.as_chunks_mut::<3>().0.iter_mut().zip(chunk) {
            let le = v.to_le_bytes();
            b.copy_from_slice(&le[..3]);
        }
        out.write_all(&buf[..chunk.len() * 3])?;
    }
    Ok(())
}

pub(super) fn write_f32(out: &mut BufWriter<File>, samples: &[f32]) -> io::Result<()> {
    #[cfg(target_endian = "little")]
    {
        out.write_all(bytemuck::cast_slice(samples))
    }
    #[cfg(target_endian = "big")]
    {
        let bytes: Vec<u8> = samples.iter().flat_map(|x| x.to_le_bytes()).collect();
        out.write_all(&bytes)
    }
}

#[cfg(unix)]
pub(super) fn read_exact_at(file: &File, buf: &mut [u8], offset: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
}

#[cfg(windows)]
pub(super) fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        match file.seek_read(buf, offset) {
            Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "pack file shorter than the block")),
            Ok(n) => {
                buf = &mut buf[n..];
                offset += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
