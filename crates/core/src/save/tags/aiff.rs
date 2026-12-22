//! Finds the chunks an AIFF save keeps.

use std::fs::File;
use std::io;

use super::{MAX_ENTRIES, Span, read_at};

/// The text chunks (name, author, copyright, annotation, comments) and the ID3 tag.
const KEPT: [&[u8; 4]; 6] = [b"NAME", b"AUTH", b"(c) ", b"ANNO", b"COMT", b"ID3 "];

/// The chunks of the AIFF or AIFF-C file `file` that say what it is, not how its audio is stored,
/// in file order. An `APPL` chunk is kept only when it holds an XMP packet: others belong to
/// programs whose data may describe the old audio. Nothing for a file that is not an AIFF.
pub(super) fn find(file: &mut File, len: u64) -> io::Result<Vec<Span>> {
    let mut out = Vec::new();
    if !matches!(read_at::<12>(file, 0)?, Some([b'F', b'O', b'R', b'M', _, _, _, _, b'A', b'I', b'F', b'F' | b'C'])) {
        return Ok(out);
    }
    let mut at = 12u64;
    for _ in 0..MAX_ENTRIES {
        let Some(head) = read_at::<8>(file, at)? else { break };
        let [a, b, c, d, s0, s1, s2, s3] = head;
        let (id, size) = ([a, b, c, d], u64::from(u32::from_be_bytes([s0, s1, s2, s3])));
        let body = at + 8;
        if body + size > len {
            break;
        }
        let xmp = id == *b"APPL" && size >= 4 && read_at::<4>(file, body)? == Some(*b"XMP ");
        if xmp || KEPT.contains(&&id) {
            out.push(Span { kind: 0, head: head.to_vec(), offset: body, len: size, pad: size & 1 == 1 });
        }
        at = body + size + (size & 1);
    }
    Ok(out)
}
