//! Crafted MP4 and CAF headers whose sizes would make symphonia reserve more than the machine has.

use std::io::Cursor;

use super::*;

/// An atom: size, type, body.
fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat()
}

/// An MP4 whose sample table holds `table`.
fn mp4(table: &[u8]) -> Vec<u8> {
    let nested = [b"stbl", b"minf", b"mdia", b"trak", b"moov"].into_iter().fold(table.to_vec(), |body, kind| atom(kind, &body));
    [atom(b"ftyp", b"M4A \0\0\0\0"), nested].concat()
}

/// A table atom: version and flags, the entry count, the entries.
fn table(kind: &[u8; 4], count: u32, entries: &[u8]) -> Vec<u8> {
    atom(kind, &[&[0; 4][..], &count.to_be_bytes(), entries].concat())
}

/// A CAF of the given chunks after a `desc` for variable-size packets.
fn caf(chunks: &[(&[u8; 4], i64, Vec<u8>)]) -> Vec<u8> {
    let mut desc = 48_000f64.to_be_bytes().to_vec();
    desc.extend_from_slice(b"alac\0\0\0\0");
    for n in [0u32, 4096, 2, 16] {
        desc.extend_from_slice(&n.to_be_bytes());
    }
    let mut out = b"caff\0\x01\0\0".to_vec();
    for (kind, size, body) in [(b"desc", 32i64, desc)].iter().chain(chunks) {
        out.extend_from_slice(*kind);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(body);
    }
    out
}

/// A packet table's body claiming `packets`.
fn pakt(packets: u64, entries: &[u8]) -> Vec<u8> {
    [&packets.to_be_bytes()[..], &[0; 16], entries].concat()
}

/// Whether the check lets `file` through to symphonia.
fn passes(file: &[u8]) -> bool {
    check_container(Cursor::new(file), file.len() as u64).is_ok()
}

#[test]
fn every_sample_table_must_fit_in_its_atom() {
    for (kind, entry) in [(b"stts", 8), (b"stsc", 12), (b"stco", 4), (b"co64", 8)] {
        assert!(!passes(&mp4(&table(kind, u32::MAX, &[0; 64]))), "{kind:?}");
        assert!(!passes(&mp4(&table(kind, 3, &vec![0; 2 * entry]))), "{kind:?}: one entry short");
        assert!(passes(&mp4(&table(kind, 2, &vec![0; 2 * entry]))), "{kind:?}: a true count");
    }
}

#[test]
fn a_sample_may_not_be_larger_than_the_file() {
    let stsz = |all: u32, count: u32, sizes: &[u8]| mp4(&atom(b"stsz", &[&[0; 4][..], &all.to_be_bytes(), &count.to_be_bytes(), sizes].concat()));
    assert!(!passes(&stsz(0, u32::MAX, &[0; 8])));
    assert!(!passes(&stsz(0, 2, &[0, 0, 0, 9, 0xff, 0, 0, 0])));
    assert!(!passes(&stsz(0xff00_0000, 1, &[])));
    assert!(passes(&stsz(0, 2, &[0, 0, 0, 9, 0, 0, 0, 9])));
    assert!(passes(&stsz(4, u32::MAX, &[])), "nothing is reserved for samples of one size");
}

#[test]
fn an_atom_read_whole_may_not_run_past_the_file() {
    let long = [&1u32.to_be_bytes()[..], b"hdlr", &(1u64 << 40).to_be_bytes(), &[0; 32]].concat();
    let nested = [b"mdia", b"trak", b"moov"].into_iter().fold(long, |body, kind| atom(kind, &body));
    assert!(!passes(&[atom(b"ftyp", b"M4A \0\0\0\0"), nested].concat()));
}

#[test]
fn a_caf_cookie_and_packet_table_must_fit_in_the_file() {
    assert!(!passes(&caf(&[(b"kuki", 1 << 40, vec![0; 24])])));
    assert!(!passes(&caf(&[(b"pakt", 26, pakt(1 << 40, &[1, 1]))])));
    assert!(!passes(&caf(&[(b"pakt", 28, pakt(1, &[0xff, 0xff, 0xff, 0x7f]))])), "a 256 MB packet");
    assert!(passes(&caf(&[(b"kuki", 24, vec![0; 24]), (b"pakt", 26, pakt(2, &[9, 9]))])));
}

#[test]
fn the_check_follows_the_container_the_probe_picks() {
    let bad = mp4(&table(b"stts", u32::MAX, &[]));
    let id3 = [&b"ID3\x04\0\0\0\0\x01\x02"[..], &[0; 130]].concat();
    assert!(!passes(&[id3, bad.clone()].concat()), "behind an ID3v2 tag");
    assert!(!passes(&[vec![0; 999], bad.clone()].concat()), "behind junk");
    assert!(passes(&[vec![0xff, 0xfb, 0x90, 0], bad].concat()), "inside an MP3");
}

#[test]
fn a_packet_may_not_declare_more_frames_than_any_codec_uses() {
    let mut params = CodecParameters::new();
    params.for_codec(CODEC_TYPE_ALAC).with_extra_data(vec![0, 0, 0x10, 0, 0, 0].into_boxed_slice());
    assert!(check_packet_frames(&params).is_ok());
    params.with_extra_data(vec![0xff; 24].into_boxed_slice());
    assert!(check_packet_frames(&params).is_err());
    let mut pcm = CodecParameters::new();
    pcm.with_max_frames_per_packet(u64::from(u32::MAX));
    assert!(check_packet_frames(&pcm).is_err());
}
