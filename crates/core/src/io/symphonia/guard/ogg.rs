//! Ogg: every comment or picture packet of every stream, wherever it is in the file, since
//! symphonia reads one as tags wherever it meets it. Pages are taken as symphonia takes them.
//!
//! So the whole file is read and checksummed, on purpose. Its Vorbis and FLAC mappers parse a
//! comment on any audio page, not only among the headers. A body cannot be skipped on its lacing
//! values either: only the checksum says the page is real, and symphonia looks for the next page
//! inside a damaged one.

mod page;

use std::collections::HashMap;
use std::io::{Read, Seek};

use super::super::super::{OpenError, malformed};
use super::Bytes;
use super::tags::{check_comment, check_picture};
use page::{Page, next_page};

/// The most stream numbers in one file (a chain has one or more per link), and the most bytes of
/// unfinished tag packets kept at once.
const MAX_STREAMS: usize = 1 << 16;
const MAX_KEPT: usize = 2 << 24;

/// A stream number: whether any first page has said it holds FLAC, its last page number and its
/// unfinished packet. The packet's bytes are kept only when it starts as a tag packet does.
#[derive(Default)]
struct Stream {
    flac: bool,
    sequence: Option<u32>,
    part: Option<Vec<u8>>,
}

impl Stream {
    /// Whether a packet starting with `head` can be read as tags. A Vorbis or Opus one names
    /// itself; a FLAC block is only one in a FLAC stream.
    fn is_tags(&self, head: &[u8]) -> bool {
        head.starts_with(b"\x03vorbis")
            || head.starts_with(b"OpusTags")
            || (self.flac && head.first().is_some_and(|&t| t != 0xff && matches!(t & 0x7f, 4 | 6)))
    }

    /// Check the lengths of the whole packet `data`, if it is tags.
    fn check(&self, data: &[u8]) -> Result<(), OpenError> {
        match data {
            _ if !self.is_tags(data) => Ok(()),
            [3, body @ ..] if body.starts_with(b"vorbis") => check_comment(body.get(6..).unwrap_or_default()),
            _ if data.starts_with(b"OpusTags") => check_comment(data.get(8..).unwrap_or_default()),
            [t, _, _, _, body @ ..] if t & 0x7f == 4 => check_comment(body),
            [t, _, _, _, body @ ..] if t & 0x7f == 6 => check_picture(body),
            _ => Ok(()),
        }
    }

    /// Take one page: finish the packet carried over, check each packet that ends here, and keep
    /// what runs on.
    fn read(&mut self, page: &Page) -> Result<(), OpenError> {
        if self.sequence.is_some_and(|last| page.sequence < last || page.sequence - last > 1) || !page.continued {
            self.part = None;
        }
        self.sequence = Some(page.sequence);
        let mut packets = page.packets();
        if page.continued && self.part.is_none() && packets.next().is_none() {
            return Ok(());
        }
        for packet in packets.by_ref() {
            match self.part.take() {
                Some(mut kept) if !kept.is_empty() => {
                    kept.extend_from_slice(packet);
                    self.check(&kept)?;
                }
                Some(_) => {} // the end of a long packet that is not tags
                None => self.check(packet)?,
            }
        }
        let rest = packets.rest();
        if !rest.is_empty() {
            let is_new = self.part.is_none();
            let is_tags = is_new && self.is_tags(rest);
            let kept = self.part.get_or_insert_with(Vec::new);
            // Past symphonia's cap it gives the packet up, so no more of it is kept.
            if is_tags || (!kept.is_empty() && kept.len() + rest.len() <= MAX_KEPT / 2) {
                kept.extend_from_slice(rest);
            }
        }
        Ok(())
    }

    /// The bytes of the unfinished packet that are held.
    fn kept(&self) -> usize {
        self.part.as_ref().map_or(0, Vec::len)
    }
}

/// Check the tag packets of the Ogg file whose first page is at `at`. No stream is ever
/// forgotten: where symphonia starts afresh depends on what it has decoded, and checking a
/// comment it would not read costs nothing.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, mut at: u64) -> Result<(), OpenError> {
    let mut streams = HashMap::<u32, Stream>::new();
    let mut held = 0usize;
    while let Some(page) = next_page(b, &mut at)? {
        if page.first {
            let flac = page.packets().next().is_some_and(|p| p.starts_with(b"\x7fFLAC"));
            streams.entry(page.serial).or_default().flac |= flac;
        }
        if let Some(stream) = streams.get_mut(&page.serial) {
            let before = stream.kept();
            stream.read(&page)?;
            held = held - before + stream.kept();
        }
        if streams.len() > MAX_STREAMS || held > MAX_KEPT {
            return Err(malformed("the file holds more unfinished Ogg streams than any real one"));
        }
    }
    Ok(())
}
