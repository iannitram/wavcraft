//! Finds the metadata blocks a FLAC save keeps (RFC 9639, section 8).

use std::fs::File;
use std::io;

use super::{MAX_ENTRIES, Span, read_at};

/// The VORBIS_COMMENT block type.
pub(in crate::save) const COMMENTS: u8 = 4;
/// The PICTURE block type.
const PICTURE: u8 = 6;

/// The comment block (a file has one) and the pictures of the FLAC file `file`, in file order.
/// Nothing for a file that does not start as a FLAC stream, after any ID3v2 tag.
pub(super) fn find(file: &mut File, len: u64) -> io::Result<Vec<Span>> {
    let mut at = 0u64;
    if let Some([b'I', b'D', b'3', _, _, _, a, b, c, d]) = read_at::<10>(file, 0)? {
        at = 10 + [a, b, c, d].iter().fold(0u64, |n, x| (n << 7) | u64::from(x & 0x7f));
    }
    if read_at::<4>(file, at)? != Some(*b"fLaC") {
        return Ok(Vec::new());
    }
    at += 4;
    let mut out: Vec<Span> = Vec::new();
    for _ in 0..MAX_ENTRIES {
        let Some([flags, a, b, c]) = read_at::<4>(file, at)? else { break };
        let (kind, size) = (flags & 0x7f, u64::from(u32::from_be_bytes([0, a, b, c])));
        let body = at + 4;
        if body + size > len {
            break;
        }
        if kind == PICTURE || (kind == COMMENTS && !out.iter().any(|s| s.kind == COMMENTS)) {
            out.push(Span { kind, head: vec![kind, a, b, c], offset: body, len: size, pad: false });
        }
        at = body + size;
        if flags & 0x80 != 0 {
            break;
        }
    }
    if let Some(flags) = out.last_mut().and_then(|s| s.head.first_mut()) {
        *flags |= 0x80;
    }
    Ok(out)
}
