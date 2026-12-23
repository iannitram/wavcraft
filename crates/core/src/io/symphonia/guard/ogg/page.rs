//! Ogg pages: found by their marker and believed only when their checksum is right, as symphonia
//! does.

use std::io::{self, Read, Seek};

use symphonia::core::checksum::Crc32;
use symphonia::core::io::Monitor;

use super::Bytes;

/// One page's header fields, segment table and body.
pub(super) struct Page {
    pub(super) continued: bool,
    pub(super) first: bool,
    pub(super) serial: u32,
    pub(super) sequence: u32,
    lacing: Vec<u8>,
    body: Vec<u8>,
}

/// The packets that end on a page, then what is left for the next one.
pub(super) struct Packets<'a> {
    lacing: &'a [u8],
    body: &'a [u8],
}

impl<'a> Iterator for Packets<'a> {
    type Item = &'a [u8];

    /// The next packet that ends on this page: `None` once only an unfinished one is left.
    fn next(&mut self) -> Option<&'a [u8]> {
        let end = self.lacing.iter().position(|&n| n < 255)?;
        let len = self.lacing.iter().take(end + 1).map(|&n| usize::from(n)).sum();
        let (packet, body) = self.body.split_at_checked(len)?;
        (self.lacing, self.body) = (self.lacing.get(end + 1..)?, body);
        Some(packet)
    }
}

impl<'a> Packets<'a> {
    /// The start of a packet that runs on, once every whole packet has been taken.
    pub(super) fn rest(self) -> &'a [u8] {
        self.body
    }
}

impl Page {
    /// The packets on this page.
    pub(super) fn packets(&self) -> Packets<'_> {
        Packets { lacing: &self.lacing, body: &self.body }
    }
}

/// The next good page at or after `at`, which is moved past it. A damaged one is passed over.
pub(super) fn next_page<R: Read + Seek>(b: &mut Bytes<R>, at: &mut u64) -> io::Result<Option<Page>> {
    while let Some(marker) = b.read::<4>(*at)? {
        if &marker != b"OggS" {
            *at += 1;
            continue;
        }
        let Some(mut header) = b.read::<27>(*at)? else { return Ok(None) };
        let [_, _, _, _, version, flags, _, _, _, _, _, _, _, _, s0, s1, s2, s3, q0, q1, q2, q3, c0, c1, c2, c3, segments] = header;
        if version != 0 || flags & 0xf8 != 0 {
            *at += 27;
            continue;
        }
        let mut lacing = vec![0; usize::from(segments)];
        if !b.fill(*at + 27, &mut lacing)? {
            return Ok(None);
        }
        let start = *at + 27 + u64::from(segments);
        let mut body = vec![0; lacing.iter().map(|&n| usize::from(n)).sum()];
        if !b.fill(start, &mut body)? {
            return Ok(None);
        }
        header[22..26].fill(0);
        let mut crc = Crc32::new(0);
        for part in [&header[..], &lacing, &body] {
            crc.process_buf_bytes(part);
        }
        if crc.crc() != u32::from_le_bytes([c0, c1, c2, c3]) {
            *at += 4;
            continue;
        }
        *at = start + body.len() as u64;
        let (serial, sequence) = (u32::from_le_bytes([s0, s1, s2, s3]), u32::from_le_bytes([q0, q1, q2, q3]));
        return Ok(Some(Page { continued: flags & 1 != 0, first: flags & 2 != 0, serial, sequence, lacing, body }));
    }
    Ok(None)
}
