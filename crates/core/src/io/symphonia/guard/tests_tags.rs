//! Crafted FLAC, Ogg and WAV tags whose lengths would make symphonia reserve gigabytes.

use std::io::Cursor;

use symphonia::core::checksum::Crc32;
use symphonia::core::io::Monitor;

use super::*;

const HUGE: u32 = 0xffff_fff0;

/// Whether the check lets `file` through to symphonia.
fn passes(file: &[u8]) -> bool {
    check_container(Cursor::new(file), file.len() as u64).is_ok()
}

/// A comment body with no vendor and one comment of `text`, its length claimed as `len`.
fn comment(len: u32, text: &[u8]) -> Vec<u8> {
    [&0u32.to_le_bytes()[..], &1u32.to_le_bytes(), &len.to_le_bytes(), text].concat()
}

/// A picture block claiming these media type, description and data lengths, all of them empty.
fn picture(mime: u32, desc: u32, data: u32) -> Vec<u8> {
    [&[0; 4][..], &mime.to_be_bytes(), &desc.to_be_bytes(), &[0; 16], &data.to_be_bytes()].concat()
}

/// A FLAC whose one metadata block is of `kind`.
fn flac(kind: u8, body: &[u8]) -> Vec<u8> {
    let len = (body.len() as u32).to_be_bytes();
    [&b"fLaC"[..], &[0x80 | kind], &len[1..], body].concat()
}

#[test]
fn flac_comment_and_picture_lengths_are_checked() {
    assert!(!passes(&flac(4, &comment(HUGE, b""))));
    for bad in [picture(HUGE, 0, 0), picture(0, HUGE, 0), picture(0, 0, HUGE)] {
        assert!(!passes(&flac(6, &bad)));
    }
    // The picture inside a comment, in base64: a 4 GiB media type.
    let inside = b"Metadata_Block_Picture=AAAAA/////A=";
    assert!(!passes(&flac(4, &comment(inside.len() as u32, inside))));
    assert!(passes(&flac(4, &comment(3, b"A=b"))));
    assert!(passes(&flac(4, &comment(100, b"A=b"))), "a short block is symphonia's to report");
    assert!(passes(&flac(6, &picture(0, 0, 0))));
}

/// An Ogg page of stream 7: `flags`, page number `seq`, lacing values and body.
fn page(flags: u8, seq: u32, lacing: &[u8], body: &[u8]) -> Vec<u8> {
    page_of(7, flags, seq, lacing, body)
}

/// An Ogg page of stream `serial` with its checksum.
fn page_of(serial: u32, flags: u8, seq: u32, lacing: &[u8], body: &[u8]) -> Vec<u8> {
    let head = [&b"OggS\0"[..], &[flags], &[0; 8], &serial.to_le_bytes(), &seq.to_le_bytes(), &[0; 4], &[lacing.len() as u8]].concat();
    let mut out = [&head[..], lacing, body].concat();
    let mut crc = Crc32::new(0);
    crc.process_buf_bytes(&out);
    out[22..26].copy_from_slice(&crc.crc().to_le_bytes());
    out
}

/// A page of one whole packet.
fn one(flags: u8, seq: u32, packet: &[u8]) -> Vec<u8> {
    assert!(packet.len() < 255);
    page(flags, seq, &[packet.len() as u8], packet)
}

#[test]
fn ogg_comment_packets_are_checked_for_every_codec() {
    let bad = comment(HUGE, b"");
    let cases: [(&[u8], Vec<u8>); 3] = [
        (b"\x01vorbis", [&b"\x03vorbis"[..], &bad].concat()),
        (b"OpusHead", [&b"OpusTags"[..], &bad].concat()),
        (b"\x7fFLAC", [&[0x84, 0, 0, 12][..], &bad].concat()),
    ];
    for (ident, tags) in &cases {
        assert!(!passes(&[one(2, 0, ident), one(0, 1, tags)].concat()), "{ident:?}");
        let late = [one(2, 0, ident), one(0, 1, b"\0audio"), one(0, 1, b"\xffaudio"), one(0, 2, tags)].concat();
        assert!(!passes(&late), "{ident:?}: after the audio began");
    }
    let good = [one(2, 0, b"\x01vorbis"), one(0, 1, &[&b"\x03vorbis"[..], &comment(3, b"A=b")].concat())].concat();
    assert!(passes(&good));
}

#[test]
fn an_ogg_comment_split_over_pages_is_put_together_as_symphonia_does() {
    // The second length starts on the next page.
    let tags = [&b"\x03vorbis"[..], &0u32.to_le_bytes(), &2u32.to_le_bytes(), &236u32.to_le_bytes(), &[b'x'; 236], &HUGE.to_le_bytes()].concat();
    let (head, tail) = tags.split_at(255);
    let split = [one(2, 0, b"\x01vorbis"), page(0, 1, &[255], head), one(1, 2, tail)].concat();
    assert!(!passes(&split));
    // A damaged page in between is skipped, by symphonia and here.
    let mut damaged = one(1, 2, b"noise");
    damaged[22] ^= 1;
    let around = [one(2, 0, b"\x01vorbis"), page(0, 1, &[255], head), damaged, one(1, 2, tail)].concat();
    assert!(!passes(&around));
}

#[test]
fn a_first_page_among_the_headers_hides_no_later_comment() {
    let tags = [&b"\x03vorbis"[..], &comment(HUGE, b"")].concat();
    // Symphonia still reads headers after data of an unknown or Opus stream, so another
    // stream's first page there starts nothing anew.
    for other in [&b"unknown!"[..], b"OpusHead"] {
        let file = [
            one(2, 0, b"\x01vorbis"),
            page_of(8, 2, 0, &[8], other),
            page_of(8, 0, 1, &[5], b"noise"),
            page_of(9, 2, 0, &[8], b"unknown!"),
            one(0, 1, &tags),
        ]
        .concat();
        assert!(!passes(&file), "{other:?}");
    }
}

#[test]
fn a_long_chain_of_ogg_streams_is_not_refused() {
    let chain: Vec<u8> = (0..500).flat_map(|n| [page_of(n, 2, 0, &[8], b"unknown!"), page_of(n, 4, 1, &[5], b"noise")].concat()).collect();
    assert!(passes(&chain));
}

/// A WAV of the given chunks.
fn wav(chunks: &[u8]) -> Vec<u8> {
    [&b"RIFF"[..], &u32::MAX.to_le_bytes(), b"WAVE", chunks].concat()
}

/// A chunk: its tag, the length it claims and its bytes.
fn chunk(tag: &[u8; 4], len: u32, body: &[u8]) -> Vec<u8> {
    [&tag[..], &len.to_le_bytes(), body].concat()
}

#[test]
fn riff_info_entry_lengths_are_checked() {
    let entry = chunk(b"INAM", HUGE, b"");
    let info = chunk(b"LIST", HUGE + 12, &[&b"INFO"[..], &entry].concat());
    assert!(!passes(&wav(&info)));
    // Behind an odd list, which symphonia pads twice.
    let odd = [chunk(b"LIST", 5, b"adtl\0"), vec![0; 2]].concat();
    assert!(!passes(&wav(&[odd, info.clone()].concat())));
    // Behind an ADPCM format chunk whose parser reads more than its length says.
    let mut fmt = vec![0; 20];
    fmt[0] = 2;
    fmt[16] = 4;
    let fmt = [chunk(b"fmt ", 20, &fmt), vec![0; 2]].concat();
    assert!(!passes(&wav(&[fmt, info].concat())));
    let fine = chunk(b"LIST", 14, &[&b"INFO"[..], &chunk(b"INAM", 2, b"a\0")].concat());
    assert!(passes(&wav(&[fine, chunk(b"data", 0, b"")].concat())));
}
