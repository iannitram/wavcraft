//! A tag length of gigabytes is refused before symphonia reserves room for it. Run under a memory
//! cap (`ulimit -v`), a build without the check aborts here instead.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::AtomicBool;

use symphonia::core::checksum::Crc32;
use symphonia::core::io::Monitor;

use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::probe::probe;

/// A FLAC with a true stream description and a picture block claiming a 4 GiB picture.
fn flac() -> Vec<u8> {
    // Blocks of 4096, 48 kHz, mono, 16 bit, no length and no checksum.
    let mut info = vec![0x10, 0, 0x10, 0, 0, 0, 0, 0, 0, 0, 0x0b, 0xb8, 0, 0xf0, 0, 0, 0, 0];
    info.resize(34, 0);
    let picture = [&[0; 28][..], &0xffff_fff0u32.to_be_bytes()].concat();
    [&b"fLaC\0\0\0\x22"[..], &info, &[0x86, 0, 0, picture.len() as u8], &picture].concat()
}

/// An IMA ADPCM WAV, which symphonia reads, with an INFO entry claiming 4 GiB.
fn wav() -> Vec<u8> {
    let fmt = [&[0x11, 0, 1, 0][..], &8000u32.to_le_bytes(), &4055u32.to_le_bytes(), &[0, 1, 4, 0, 2, 0, 0xf9, 1]].concat();
    let entry = [&b"INFOINAM"[..], &0xffff_ff00u32.to_le_bytes()].concat();
    let chunks = [&b"fmt "[..], &20u32.to_le_bytes(), &fmt, b"LIST", &0xffff_ff20u32.to_le_bytes(), &entry, b"data", &[0; 4]].concat();
    [&b"RIFF"[..], &u32::MAX.to_le_bytes(), b"WAVE", &chunks].concat()
}

/// One Ogg page of stream `serial` holding one whole packet.
fn page(serial: u32, flags: u8, seq: u32, packet: &[u8]) -> Vec<u8> {
    let start = [&b"OggS\0"[..], &[flags], &[0; 8], &serial.to_le_bytes(), &seq.to_le_bytes(), &[0; 4], &[1, packet.len() as u8]].concat();
    let mut out = [&start[..], packet].concat();
    let mut crc = Crc32::new(0);
    crc.process_buf_bytes(&out);
    out[22..26].copy_from_slice(&crc.crc().to_le_bytes());
    out
}

/// An Ogg Opus whose comment claims 4 GiB; symphonia reads it though nothing decodes Opus.
/// With `others`, streams of an unknown codec start before the comment.
fn ogg(others: bool) -> Vec<u8> {
    let head = [&b"OpusHead"[..], &[1, 1, 0, 0, 0x80, 0xbb, 0, 0, 0, 0, 0]].concat();
    let tags = [&b"OpusTags"[..], &[0; 4], &1u32.to_le_bytes(), &0xffff_fff0u32.to_le_bytes()].concat();
    let extra = [page(8, 2, 0, b"unknown!"), page(8, 0, 1, b"noise"), page(9, 2, 0, b"unknown!")].concat();
    [page(7, 2, 0, &head), if others { extra } else { Vec::new() }, page(7, 0, 1, &tags)].concat()
}

#[test]
fn open_and_probe_refuse_a_tag_longer_than_any_file() {
    let dir = std::env::temp_dir().join(format!("wavcraft-hostile-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let opts = OpenOptions { sessions_root: Some(dir.join("sessions")), ..OpenOptions::default() };
    for (name, bytes) in [("tags.flac", flac()), ("tags.opus", ogg(false)), ("mixed.opus", ogg(true)), ("tags.wav", wav())] {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        let err = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).map(|_| ()).unwrap_err().to_string();
        assert!(err.contains("declares a tag"), "{name}: {err}");
        if name.ends_with("flac") {
            let err = probe(&path).map(|_| ()).unwrap_err().to_string();
            assert!(err.contains("declares a tag"), "{name}: {err}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
