//! Ogg: every comment or picture packet of every stream, wherever it is in the file, since
//! symphonia reads one as tags wherever it meets it. Pages are taken as symphonia takes them.

mod page;

use std::collections::HashMap;
use std::io::{Read, Seek};

use super::super::super::{OpenError, malformed};
use super::Bytes;
use super::tags::{check_comment, check_picture};
use page::{Page, next_page};

/// The most streams side by side, and the most bytes of unfinished tag packets kept at once.
const MAX_STREAMS: usize = 64;
const MAX_KEPT: usize = 2 << 24;

/// What a stream's first packet says it holds.
#[derive(Clone, Copy, Default)]
enum Codec {
    Vorbis,
    Opus,
    Flac,
    #[default]
    Other,
}

/// A stream: its codec, its last page number and its unfinished packet. The packet's bytes are
/// kept only when it starts as a tag packet does.
#[derive(Default)]
struct Stream {
    codec: Codec,
    sequence: Option<u32>,
    part: Option<Vec<u8>>,
}

impl Codec {
    /// The codec of the identification packet `first`.
    fn of(first: &[u8]) -> Codec {
        match first {
            [1, rest @ ..] if rest.starts_with(b"vorbis") => Codec::Vorbis,
            [0x7f, rest @ ..] if rest.starts_with(b"FLAC") => Codec::Flac,
            _ if first.starts_with(b"OpusHead") => Codec::Opus,
            _ => Codec::Other,
        }
    }

    /// Whether a packet starting with `head` is read as tags.
    fn is_tags(self, head: &[u8]) -> bool {
        match self {
            Codec::Vorbis => head.starts_with(b"\x03vorbis"),
            Codec::Opus => head.starts_with(b"OpusTags"),
            Codec::Flac => head.first().is_some_and(|&t| t != 0xff && matches!(t & 0x7f, 4 | 6)),
            Codec::Other => false,
        }
    }

    /// Check the lengths of the whole packet `data`.
    fn check(self, data: &[u8]) -> Result<(), OpenError> {
        match (self, data) {
            _ if !self.is_tags(data) => Ok(()),
            (Codec::Vorbis, d) => check_comment(d.get(7..).unwrap_or_default()),
            (Codec::Opus, d) => check_comment(d.get(8..).unwrap_or_default()),
            (Codec::Flac, [t, _, _, _, body @ ..]) if t & 0x7f == 4 => check_comment(body),
            (Codec::Flac, [t, _, _, _, body @ ..]) if t & 0x7f == 6 => check_picture(body),
            _ => Ok(()),
        }
    }

    /// Whether `data` is audio, which ends symphonia's reading of the headers.
    fn is_audio(self, data: &[u8]) -> bool {
        match self {
            Codec::Vorbis => data.first().is_some_and(|b| b & 1 == 0),
            Codec::Opus => !data.starts_with(b"Opus"),
            Codec::Flac => data.first() == Some(&0xff),
            Codec::Other => true,
        }
    }
}

impl Stream {
    /// Take one page: finish the packet carried over, check each packet that ends here, and keep
    /// what runs on. Returns whether audio was among them.
    fn read(&mut self, page: &Page) -> Result<bool, OpenError> {
        if self.sequence.is_some_and(|last| page.sequence < last || page.sequence - last > 1) || !page.continued {
            self.part = None;
        }
        self.sequence = Some(page.sequence);
        let mut packets = page.packets();
        if page.continued && self.part.is_none() && packets.next().is_none() {
            return Ok(false);
        }
        let mut audio = false;
        for packet in packets.by_ref() {
            let data = match self.part.take() {
                Some(mut kept) if !kept.is_empty() => {
                    kept.extend_from_slice(packet);
                    kept
                }
                Some(_) => continue, // the end of a long packet that is not tags
                None => packet.to_vec(),
            };
            self.codec.check(&data)?;
            audio |= self.codec.is_audio(&data);
        }
        let rest = packets.rest();
        if !rest.is_empty() {
            let is_new = self.part.is_none();
            let kept = self.part.get_or_insert_with(Vec::new);
            // Past symphonia's cap it gives the packet up, so no more of it is kept.
            if (is_new && self.codec.is_tags(rest)) || (!kept.is_empty() && kept.len() + rest.len() <= MAX_KEPT / 2) {
                kept.extend_from_slice(rest);
            }
        }
        Ok(audio)
    }
}

/// Check the tag packets of the Ogg file whose first page is at `at`.
pub(super) fn check<R: Read + Seek>(b: &mut Bytes<R>, mut at: u64) -> Result<(), OpenError> {
    let mut streams = HashMap::<u32, Stream>::new();
    // Symphonia sets streams up from their first pages until it meets audio; after that a first
    // page starts a new set.
    let (mut starting, mut audio) = (false, true);
    while let Some(page) = next_page(b, &mut at)? {
        if page.first && (starting || audio) {
            if !starting {
                streams.clear();
                (starting, audio) = (true, false);
            }
            let codec = Codec::of(page.packets().next().unwrap_or_default());
            streams.insert(page.serial, Stream { codec, ..Stream::default() });
        } else if let Some(stream) = streams.get_mut(&page.serial) {
            starting = false;
            audio |= stream.read(&page)?;
        } else {
            starting = false;
        }
        if streams.len() > MAX_STREAMS || streams.values().filter_map(|s| s.part.as_ref()).map(Vec::len).sum::<usize>() > MAX_KEPT {
            return Err(malformed("the file holds more unfinished Ogg streams than any real one"));
        }
    }
    Ok(())
}
