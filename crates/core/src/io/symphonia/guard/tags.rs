//! The lengths inside Vorbis comments and FLAC picture blocks, which symphonia reserves before it
//! reads: the same walk, over bytes already in hand.

use super::super::super::{OpenError, malformed};

/// The longest length a tag may claim. A FLAC metadata block holds less than this and symphonia
/// caps an Ogg packet at it, so no file that is true about itself claims more.
pub(super) const MAX_CLAIM: u32 = 1 << 24;

/// Refuse a claimed length no file can honour.
pub(super) fn check_claim(claim: u32) -> Result<(), OpenError> {
    if claim > MAX_CLAIM {
        return Err(malformed("the file declares a tag far longer than any file can hold"));
    }
    Ok(())
}

/// The next `n` bytes of `data`, or `None` (nothing taken) when it holds fewer.
fn take<'a>(data: &mut &'a [u8], n: u32) -> Option<&'a [u8]> {
    let (head, rest) = data.split_at_checked(usize::try_from(n).ok()?)?;
    *data = rest;
    Some(head)
}

/// The next four bytes of `data` as a number, read by `from`.
fn number(data: &mut &[u8], from: fn([u8; 4]) -> u32) -> Option<u32> {
    take(data, 4)?.first_chunk::<4>().map(|b| from(*b))
}

/// Check a Vorbis comment body: the vendor string, then each comment's length.
pub(super) fn check_comment(mut data: &[u8]) -> Result<(), OpenError> {
    let Some(vendor) = number(&mut data, u32::from_le_bytes) else { return Ok(()) };
    if take(&mut data, vendor).is_none() {
        return Ok(()); // symphonia skips the vendor string, reserving nothing, and stops here
    }
    let Some(count) = number(&mut data, u32::from_le_bytes) else { return Ok(()) };
    for _ in 0..count {
        let Some(len) = number(&mut data, u32::from_le_bytes) else { break };
        check_claim(len)?;
        let Some(comment) = take(&mut data, len) else { break };
        // A picture block in base64, which symphonia reads as it reads a FLAC one.
        let text = String::from_utf8_lossy(comment);
        if let Some((key, value)) = text.split_once('=')
            && key.to_lowercase() == "metadata_block_picture"
        {
            check_picture(&base64(value))?;
        }
    }
    Ok(())
}

/// Check a FLAC picture block: the media type, the description and the picture.
pub(super) fn check_picture(mut data: &[u8]) -> Result<(), OpenError> {
    let _kind = number(&mut data, u32::from_be_bytes);
    // Width, height, depth and colours lie between the description and the picture.
    for skip in [0, 0, 16] {
        if take(&mut data, skip).is_none() {
            break;
        }
        let Some(len) = number(&mut data, u32::from_be_bytes) else { break };
        check_claim(len)?;
        if take(&mut data, len).is_none() {
            break;
        }
    }
    Ok(())
}

/// The bytes of `text` in base64, up to its padding or first other character.
fn base64(text: &str) -> Vec<u8> {
    let (mut bits, mut have) = (0u32, 0);
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };
        bits = ((bits << 6) | u32::from(value)) & 0xffff;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    out
}
