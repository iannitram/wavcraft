//! WAV: the entries of the INFO list, walked as symphonia's reader moves through the chunks.

use std::io::{Read, Seek};

use super::super::super::OpenError;
use super::Bytes;
use super::tags::check_claim;

/// The little-endian `u32` at `at`, if the file holds it.
fn le_u32<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> Result<Option<u32>, OpenError> {
    Ok(b.read(at)?.map(u32::from_le_bytes))
}

/// How many bytes symphonia takes for the `fmt ` chunk at `body`: what its parser reads, which for
/// ADPCM, A-law and the extensible form is not the chunk's length.
fn fmt_taken<R: Read + Seek>(b: &mut Bytes<R>, body: u64, len: u32) -> Result<u64, OpenError> {
    let format = b.read(body)?.map_or(0, u16::from_le_bytes);
    let extra = b.read(body + 16)?.map_or(0, u16::from_le_bytes);
    Ok(match format {
        0x02 | 0x06 | 0x07 | 0x11 => 18 + u64::from(extra),
        0xfffe => 40,
        _ => u64::from(len),
    })
}

/// Check the INFO entries before the audio of the WAV whose `RIFF` is at `at`.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> Result<(), OpenError> {
    let mut at = at + 12;
    loop {
        let (Some(tag), Some(len)) = (b.read::<4>(at)?, le_u32(b, at + 4)?) else { return Ok(()) };
        let body = at + 8;
        let odd = u64::from(len & 1);
        at = match &tag {
            b"data" => return Ok(()),
            b"fmt " => body + fmt_taken(b, body, len)? + odd,
            b"LIST" => {
                let Some(form) = b.read::<4>(body)? else { return Ok(()) };
                let inner = u64::from(len.saturating_sub(4));
                let used = if &form == b"INFO" { check_info(b, body + 4, inner)? } else { inner };
                // An odd list is padded twice: by the list's own reader and by the one around it.
                body + 4 + used + 2 * odd
            }
            _ => body + u64::from(len) + odd,
        };
    }
}

/// Check each entry of the INFO list of `len` bytes at `start`; returns the bytes symphonia takes.
fn check_info<R: Read + Seek>(b: &mut Bytes<R>, start: u64, len: u64) -> Result<u64, OpenError> {
    let mut used = 0u64;
    loop {
        used += used & 1;
        if used + 8 > len {
            break;
        }
        let Some(entry) = le_u32(b, start + used + 4)? else { break };
        used += 8;
        if u64::from(entry) > len - used {
            break; // symphonia refuses it here, before reserving anything
        }
        check_claim(entry)?;
        used += u64::from(entry);
    }
    Ok(used.max(len))
}
