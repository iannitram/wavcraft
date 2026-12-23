//! Shared RIFF/WAV fixture builders and readers for chunk metadata tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::io::{OpenOptions, open};

/// RAII temporary directory removed when dropped.
pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a test case.
    pub(super) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-chunks-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Encodes a single RIFF chunk with even-byte padding.
pub(super) fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if body.len() & 1 == 1 {
        v.push(0);
    }
    v
}

/// Wraps encoded chunks in a RIFF/WAVE container.
pub(super) fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(4 + body.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(&body);
    v
}

/// Builds a 16-bit 48 kHz stereo PCM `fmt ` chunk.
pub(super) fn fmt16() -> Vec<u8> {
    let mut b = Vec::new();
    for x in [1u16, 2] {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.extend_from_slice(&48_000u32.to_le_bytes());
    b.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    chunk(b"fmt ", &b)
}

/// Builds a deterministic stereo 16-bit PCM `data` chunk of `frames` frames.
pub(super) fn pcm(frames: usize) -> Vec<u8> {
    let mut b = Vec::new();
    for i in 0..frames {
        b.extend_from_slice(&(((i * 37) % 20_000) as i16 - 10_000).to_le_bytes());
        b.extend_from_slice(&(((i * 91) % 20_000) as i16 - 10_000).to_le_bytes());
    }
    chunk(b"data", &b)
}

/// Builds a Broadcast Wave `bext` chunk payload with the given coding history.
pub(super) fn bext_body(history: &str) -> Vec<u8> {
    let mut b = vec![0u8; 602];
    b[..9].copy_from_slice(b"scene one");
    b[256..260].copy_from_slice(b"mic1");
    b[288..292].copy_from_slice(b"ref7");
    b[320..330].copy_from_slice(b"2026-10-20");
    b[330..338].copy_from_slice(b"12:30:00");
    b[338..346].copy_from_slice(&5_000_000u64.to_le_bytes());
    b[346..348].copy_from_slice(&1u16.to_le_bytes());
    b[348] = 0xAB; // UMID byte the app must keep
    b.extend_from_slice(history.as_bytes());
    b
}

/// Sample `iXML` chunk payload.
pub(super) const IXML: &[u8] = b"<BWFXML><PROJECT>demo</PROJECT></BWFXML>"; // even length
/// Sample unknown `junk` chunk payload.
pub(super) const ODD: &[u8] = b"odd-sized unknown body"; // 22
/// Sample trailing `tail` chunk payload after `data`.
pub(super) const AFTER: &[u8] = b"tail chunk after the audio!"; // odd length: padded

/// Builds a WAV file containing `bext`, `iXML`, `junk`, `LIST/INFO`, `data`, and `tail` chunks.
pub(super) fn rich_file(frames: usize) -> Vec<u8> {
    let mut info = b"INFO".to_vec();
    info.extend_from_slice(&chunk(b"INAM", b"Old title\0"));
    info.extend_from_slice(&chunk(b"ISFT", b"RecorderX\0"));
    riff(&[
        fmt16(),
        chunk(b"bext", &bext_body("A=PCM,F=48000,W=16,M=stereo,T=Recorder\r\n")),
        chunk(b"iXML", IXML),
        chunk(b"junk", ODD),
        chunk(b"LIST", &info),
        pcm(frames),
        chunk(b"tail", AFTER),
    ])
}

/// A small RIFF reader: (id, offset of the body, size) for each chunk.
pub(super) fn read_chunks(bytes: &[u8]) -> Vec<([u8; 4], usize, usize)> {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "RIFF size");
    let (mut pos, mut out) = (12, Vec::new());
    while pos + 8 <= bytes.len() {
        let id: [u8; 4] = bytes[pos..pos + 4].try_into().unwrap();
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        out.push((id, pos + 8, size));
        pos += 8 + size + (size & 1);
    }
    assert_eq!(pos, bytes.len(), "chunks end exactly at the end of the file");
    out
}

/// Returns the payload slice for the first chunk matching `id`.
pub(super) fn body<'a>(bytes: &'a [u8], id: &[u8; 4]) -> &'a [u8] {
    let (_, at, size) = read_chunks(bytes).into_iter().find(|c| &c.0 == id).unwrap_or_else(|| panic!("no {} chunk", String::from_utf8_lossy(id)));
    &bytes[at..at + size]
}

/// Lists all chunk IDs in file order.
pub(super) fn ids(bytes: &[u8]) -> Vec<String> {
    read_chunks(bytes).iter().map(|c| String::from_utf8_lossy(&c.0).into_owned()).collect()
}

/// Opens a WAV file into a `DocState` using the given sessions directory.
pub(super) fn open_doc(path: &Path, sessions: &Path) -> wavcraft_core::DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}
