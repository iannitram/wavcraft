//! XMP in the `_PMX` chunk: read, edit, save, read again (roadmap A268).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::history::History;
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::save::{SampleType, save_wav};

#[path = "xmp/creation_and_errors.rs"]
mod creation_and_errors;
#[path = "xmp/roundtrip.rs"]
mod roundtrip;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-xmp-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Encode a single RIFF chunk with even-byte padding.
fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if body.len() & 1 == 1 {
        v.push(0);
    }
    v
}

/// Wrap chunks in a `RIFF`/`WAVE` container.
fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(4 + body.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(&body);
    v
}

/// Build a 16-bit stereo 48 kHz `fmt ` chunk.
fn fmt16() -> Vec<u8> {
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

/// Build a synthetic stereo 16-bit `data` chunk.
fn pcm(frames: usize) -> Vec<u8> {
    let mut b = Vec::new();
    for i in 0..frames {
        b.extend_from_slice(&(((i * 37) % 20_000) as i16 - 10_000).to_le_bytes());
        b.extend_from_slice(&(((i * 91) % 20_000) as i16 - 10_000).to_le_bytes());
    }
    chunk(b"data", &b)
}

const NS_DC: &str = "http://purl.org/dc/elements/1.1/";
const ACME: &str = "http://example.com/acme/1.0/";
const PACKET: &str = concat!(
    "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n",
    "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n",
    " <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n",
    "  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:acme=\"http://example.com/acme/1.0/\" acme:take=\"7\">\n",
    "   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Old title</rdf:li></rdf:Alt></dc:title>\n",
    "   <acme:mood>calm</acme:mood>\n",
    "   <acme:shape rdf:parseType=\"Resource\"><acme:w>3</acme:w></acme:shape>\n",
    "  </rdf:Description>\n",
    " </rdf:RDF>\n",
    "</x:xmpmeta>\n",
    "<?xpacket end=\"w\"?>"
); // odd length: padded in the file
const AFTER: &[u8] = b"after the packet";

/// Build a test WAV containing the given `_PMX` packet.
fn with_packet(packet: &[u8]) -> Vec<u8> {
    riff(&[fmt16(), chunk(b"_PMX", packet), pcm(5_000), chunk(b"tail", AFTER)])
}

/// Parse RIFF chunk `(id, offset, size)` entries from `bytes`.
fn read_chunks(bytes: &[u8]) -> Vec<([u8; 4], usize, usize)> {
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

/// Return the body slice of chunk `id` from `bytes`.
fn body<'a>(bytes: &'a [u8], id: &[u8; 4]) -> &'a [u8] {
    let (_, at, size) = read_chunks(bytes).into_iter().find(|c| &c.0 == id).unwrap_or_else(|| panic!("no {} chunk", String::from_utf8_lossy(id)));
    &bytes[at..at + size]
}

/// Return all chunk IDs in order from `bytes`.
fn ids(bytes: &[u8]) -> Vec<String> {
    read_chunks(bytes).iter().map(|c| String::from_utf8_lossy(&c.0).into_owned()).collect()
}

/// Open `path` with sessions stored under `sessions`.
fn open_doc(path: &Path, sessions: &Path) -> wavcraft_core::DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// Apply metadata key/value changes to `doc`.
fn edited(doc: &wavcraft_core::DocState, changes: &[(&str, &str)]) -> wavcraft_core::DocState {
    let mut meta = doc.source().meta.clone();
    for (k, v) in changes {
        meta.set(k, v).unwrap();
    }
    doc.with_metadata(meta)
}
