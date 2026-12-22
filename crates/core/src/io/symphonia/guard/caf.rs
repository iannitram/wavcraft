//! Size checks on the CAF chunks symphonia reserves memory for: the magic cookie, the packet table
//! and the packets it lists.

use std::io::{self, Read, Seek};

use super::super::super::{OpenError, malformed};
use super::Bytes;

/// What the `desc` chunk says about packets: whether the packet table gives each one's size, and
/// its frame count.
#[derive(Clone, Copy)]
struct Lists {
    sizes: bool,
    frames: bool,
}

/// The error for a chunk that claims more than there is.
fn too_large(what: &str) -> OpenError {
    malformed(format!("the CAF {what} is larger than the file"))
}

/// Refuse the CAF at `at` if a chunk symphonia reserves room for claims more than the file holds.
/// The chunks are walked as symphonia reads them: it moves on by the bytes it parsed, not by the
/// size a chunk declares, and after a `data` chunk of unknown size it reads on into the audio.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> Result<(), OpenError> {
    let mut pos = at + 8;
    let mut lists: Option<Lists> = None;
    while let (Some(kind), Some(size)) = (b.read::<4>(pos)?, b.be_u64(pos + 4)?) {
        let body = pos + 12;
        // Sizes are signed; only a `data` chunk may have the size -1.
        let known = i64::try_from(size).ok().map(|_| size);
        let used = match (&kind, known) {
            (b"desc", Some(32)) => {
                let (Some(bytes), Some(frames)) = (b.be_u32(body + 16)?, b.be_u32(body + 20)?) else { return Ok(()) };
                lists = Some(Lists { sizes: bytes == 0, frames: frames == 0 });
                32
            }
            (b"data", None) if size == u64::MAX => 4,
            (b"chan", Some(12..)) => match b.be_u32(body + 8)? {
                Some(n) => 12 + u64::from(n) * 20,
                None => return Ok(()),
            },
            (b"pakt", Some(24..)) => match lists {
                Some(lists) => packet_table(b, body, lists)?,
                None => return Ok(()),
            },
            (b"kuki", Some(n)) if n > b.left(body) => return Err(too_large("magic cookie")),
            (b"desc" | b"chan" | b"pakt", _) | (_, None) => return Ok(()),
            (_, Some(n)) => n,
        };
        if lists.is_none() {
            return Ok(());
        }
        pos = body.saturating_add(used);
    }
    Ok(())
}

/// Check a packet table and return how many bytes it takes. Symphonia reserves room for every
/// packet before it reads one, and later reads each packet into a buffer of its size.
fn packet_table<R: Read + Seek>(b: &mut Bytes<R>, body: u64, lists: Lists) -> Result<u64, OpenError> {
    let mut at = body + 24;
    let Some(packets) = b.be_u64(body)? else { return Err(too_large("packet table")) };
    // Each packet takes at least one byte, unless the table lists nothing about it.
    if packets > b.left(at) || (packets > 0 && !lists.sizes && !lists.frames) {
        return Err(too_large("packet table"));
    }
    for _ in 0..packets {
        if lists.sizes {
            let (size, len) = varint(b, at)?.ok_or_else(|| too_large("packet table"))?;
            if size > b.len {
                return Err(too_large("packet"));
            }
            at += len;
        }
        if lists.frames {
            at += varint(b, at)?.ok_or_else(|| too_large("packet table"))?.1;
        }
    }
    Ok(at - body)
}

/// The variable-length integer at `at` and how many bytes it takes; `None` when it does not end.
fn varint<R: Read + Seek>(b: &mut Bytes<R>, at: u64) -> io::Result<Option<(u64, u64)>> {
    let mut value = 0u64;
    for i in 0..9 {
        let Some([x]) = b.read::<1>(at + i)? else { return Ok(None) };
        value = (value << 7) | u64::from(x & 0x7f);
        if x & 0x80 == 0 {
            return Ok(Some((value, i + 1)));
        }
    }
    Ok(None)
}
