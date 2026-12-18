//! Sample decoding and frame de-interleaving for integer and floating-point PCM layouts.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::io) enum PcmKind {
    /// Signed (unsigned for 1-byte WAV) integers in `bytes` bytes, left-justified.
    Int {
        bytes: usize,
        big_endian: bool,
        unsigned: bool,
    },
    Float {
        bytes: usize,
        big_endian: bool,
    },
}

impl PcmKind {
    /// Return the container width in bytes for a single sample of this PCM layout.
    pub(in crate::io) fn bytes(self) -> usize {
        match self {
            PcmKind::Int { bytes, .. } | PcmKind::Float { bytes, .. } => bytes,
        }
    }
}

/// One sample from `kind.bytes()` bytes. Integers are left-justified into 32 bits and divided by
/// 2^31 in `f64`, then rounded to `f32` (exact for 8 to 24 bits); non-finite floats become 0.
pub(in crate::io) fn decode_sample(s: &[u8], kind: PcmKind) -> f32 {
    match kind {
        PcmKind::Int { bytes, big_endian, unsigned } => {
            if bytes == 0 || bytes > 4 || s.len() < bytes {
                return 0.0;
            }
            let mut acc: u32 = 0;
            for i in 0..bytes {
                let idx = if big_endian { i } else { bytes - 1 - i };
                let mut byte = s.get(idx).copied().unwrap_or(0);
                // Unsigned 8-bit WAV PCM is offset-binary (0..255); flipping the MSB converts to signed two's complement.
                if unsigned && i == 0 {
                    byte ^= 0x80;
                }
                acc = (acc << 8) | u32::from(byte);
            }
            // Left-justify into 32 bits so 8/16/24/32-bit integers share one exact division by 2^31.
            let shifted = acc << (32 - 8 * bytes as u32);
            (f64::from(shifted as i32) / 2_147_483_648.0) as f32
        }
        PcmKind::Float { bytes, big_endian } => {
            let v = match bytes {
                4 => {
                    let Some(a) = s.get(..4).and_then(|x| <[u8; 4]>::try_from(x).ok()) else { return 0.0 };
                    if big_endian { f32::from_be_bytes(a) } else { f32::from_le_bytes(a) }
                }
                8 => {
                    let Some(a) = s.get(..8).and_then(|x| <[u8; 8]>::try_from(x).ok()) else { return 0.0 };
                    (if big_endian { f64::from_be_bytes(a) } else { f64::from_le_bytes(a) }) as f32
                }
                _ => 0.0,
            };
            if v.is_finite() { v } else { 0.0 }
        }
    }
}

/// De-interleave whole frames of `data` onto the end of `planes`.
pub(in crate::io) fn deinterleave(data: &[u8], kind: PcmKind, planes: &mut [Vec<f32>]) {
    let bytes = kind.bytes();
    let block = bytes * planes.len();
    if block == 0 {
        return;
    }
    match (kind, planes) {
        // The common cases, written out for speed. Both are exact: a 16- or 24-bit integer
        // divided by a power of two fits an f32, so they equal the general path bit for bit.
        (PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }, [mono]) => {
            mono.extend(data.as_chunks::<2>().0.iter().map(|s| f32::from(i16::from_le_bytes(*s)) / 32_768.0));
        }
        (PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }, [l, r]) => {
            for f in data.as_chunks::<4>().0 {
                l.push(f32::from(i16::from_le_bytes([f[0], f[1]])) / 32_768.0);
                r.push(f32::from(i16::from_le_bytes([f[2], f[3]])) / 32_768.0);
            }
        }
        (PcmKind::Int { bytes: 3, big_endian: false, unsigned: false }, planes) => {
            for f in data.chunks_exact(block) {
                for (p, s) in planes.iter_mut().zip(f.as_chunks::<3>().0) {
                    let v = i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8;
                    p.push(v as f32 / 8_388_608.0);
                }
            }
        }
        (kind, planes) => {
            for f in data.chunks_exact(block) {
                for (p, s) in planes.iter_mut().zip(f.chunks_exact(bytes)) {
                    p.push(decode_sample(s, kind));
                }
            }
        }
    }
}
