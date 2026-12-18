//! WAV container detection, `fmt ` header parsing, and Broadcast Wave Format `bext` parsing.

use soundcraft_audio_io::BwfInfo;

use super::bytes::{fixed_str, le_u16, le_u32, tag};
use crate::io::{OpenError, malformed};

pub(crate) const WAVE_FORMAT_PCM: u16 = 1;
pub(crate) const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// Return `true` if `b` begins with a RIFF, RF64, or BW64 header carrying a `WAVE` form type.
pub(crate) fn is_wav(b: &[u8]) -> bool {
    matches!(tag(b, 0), Some(t) if &t == b"RIFF" || &t == b"RF64" || &t == b"BW64") && tag(b, 8).is_some_and(|t| &t == b"WAVE")
}

pub(crate) struct Fmt {
    pub(crate) tag: u16,
    pub(crate) channels: u16,
    pub(crate) sample_rate: u32,
    pub(crate) bits: u16,
    pub(crate) valid_bits: u16,
    /// `dwChannelMask` of a `WAVE_FORMAT_EXTENSIBLE` header (0 or absent: unlabelled).
    pub(crate) channel_mask: u32,
    /// Bytes a frame takes, as the header says (checked against the format before use).
    pub(crate) block_align: u16,
}

/// Parse a WAV `fmt ` chunk body, unwrapping `WAVE_FORMAT_EXTENSIBLE` sub-format and channel mask fields.
pub(crate) fn parse_fmt(c: &[u8]) -> Result<Fmt, OpenError> {
    let short = || malformed("fmt chunk too short");
    let mut fmt = Fmt {
        tag: le_u16(c, 0).ok_or_else(short)?,
        channels: le_u16(c, 2).ok_or_else(short)?,
        sample_rate: le_u32(c, 4).ok_or_else(short)?,
        bits: le_u16(c, 14).unwrap_or(0),
        valid_bits: 0,
        channel_mask: 0,
        block_align: le_u16(c, 12).ok_or_else(short)?,
    };
    fmt.valid_bits = fmt.bits;
    if fmt.tag == WAVE_FORMAT_EXTENSIBLE {
        match (le_u16(c, 18), le_u16(c, 24)) {
            (Some(valid), Some(sub)) => {
                if valid != 0 {
                    fmt.valid_bits = valid;
                }
                fmt.tag = sub;
                fmt.channel_mask = le_u32(c, 20).unwrap_or(0);
            }
            _ => return Err(malformed("WAVE_FORMAT_EXTENSIBLE fmt chunk too short")),
        }
    }
    Ok(fmt)
}

/// Parse a Broadcast Wave Format `bext` chunk (at least 346 bytes) into `BwfInfo`.
pub(super) fn parse_bext(c: &[u8]) -> Option<BwfInfo> {
    if c.len() < 346 {
        return None;
    }
    let lo = u64::from(le_u32(c, 338)?);
    let hi = u64::from(le_u32(c, 342)?);
    Some(BwfInfo {
        description: fixed_str(c.get(0..256)?),
        originator: fixed_str(c.get(256..288)?),
        originator_reference: fixed_str(c.get(288..320)?),
        origination_date: fixed_str(c.get(320..330)?),
        origination_time: fixed_str(c.get(330..338)?),
        time_reference: (hi << 32) | lo,
    })
}
