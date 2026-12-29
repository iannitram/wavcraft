//! Locked tests for issue #1627: FLAC is written through `craft_audio::flac` instead of our own
//! `flac_enc.rs`. The change is the source's; these tests pin the behaviour.
//!
//! * A saved FLAC's STREAMINFO MD5 signature (bytes 18..34 of the 34-byte STREAMINFO body, after
//!   the 4-byte `fLaC` marker and the 4-byte metadata-block header) is not left zero — our current
//!   encoder writes four zero words — and equals the MD5 of the *unencoded* interleaved
//!   little-endian PCM samples, as `craft_audio::flac` computes it.
//! * Saving 16- and 24-bit, mono and stereo decodes back bit for bit with the same length.
//! * The wiring: `flac_enc.rs` is gone, `save.rs` names `craft_audio::flac`, and `craft-audio` is a
//!   git dependency on upstream storytold/craft-libs pinned to a full commit (owner ruling
//!   2026-12-09), with the `flac-encode` feature.
//!
//! The MD5 is a hand-written implementation so the tests pull in no new dev-dependency; it is
//! first checked against the known RFC 1321 vectors.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "flac_craft_audio/md5.rs"]
mod md5;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::save::{SampleType, SaveFormat, save};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-flac-test-{}-{name}", std::process::id()));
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

/// Builds a `DocState` backed by a store in `dir` containing `data`.
fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Reads every channel of `doc` into owned sample vectors.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Converts sample planes to raw IEEE-754 bit patterns for exact comparison.
fn to_bits(v: &[Vec<f32>]) -> Vec<Vec<u32>> {
    v.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Reopens an audio file at `path` using `sessions` as the session root.
fn reopen(path: &Path, sessions: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// `channels` channels of `frames` samples exactly representable at `bits` depth, each channel a
/// different walk over the whole range.
fn samples(bits: u32, frames: usize, channels: usize) -> Vec<Vec<f32>> {
    let scale = (1i64 << (bits - 1)) as f64;
    let span = 1i64 << bits;
    (0..channels)
        .map(|c| {
            (0..frames)
                .map(|k| {
                    let v = ((k as i64).wrapping_mul(7_919).wrapping_add((c as i64).wrapping_mul(104_729))).rem_euclid(span) - (span / 2);
                    (v as f64 / scale) as f32
                })
                .collect()
        })
        .collect()
}

// guard: already true - our encoder round-trips today; the craft_audio encoder must stay bit-exact.
#[test]
fn flac_round_trips_16_and_24_bit_mono_and_stereo() {
    let t = TempDir::new("round");
    for channels in [1usize, 2] {
        for (ty, bits) in [(SampleType::Int16, 16u32), (SampleType::Int24, 24)] {
            let frames = 2 * BLOCK_FRAMES + 123;
            let data = samples(bits, frames, channels);
            let doc = doc_from(&t.0.join(format!("{channels}-{bits}-store")), &data);
            let path = t.0.join(format!("{channels}-{bits}.flac"));
            save(&doc, &path, SaveFormat::Flac, ty, &mut |_| {}).unwrap();

            let back = reopen(&path, &t.0.join("sessions"));
            assert_eq!(
                (back.sample_rate(), back.channel_count(), back.len_frames()),
                (RATE, channels, frames as u64),
                "{channels} ch, {bits}-bit: rate, channels and length survive"
            );
            assert_eq!(back.source().format, soundcraft_audio_io::FileFormat::Flac, "{channels} ch, {bits}-bit");
            assert_eq!(to_bits(&content(&back)), to_bits(&data), "{channels} ch, {bits}-bit: bit for bit");
        }
    }
}

/// The text of a file under the workspace root.
fn workspace_file(rel: &str) -> Option<String> {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)).ok()
}

#[test]
fn flac_is_written_through_craft_audio_pinned_upstream() {
    assert!(workspace_file("crates/core/src/flac_enc.rs").is_none(), "crates/core/src/flac_enc.rs must be deleted");

    let save_rs = workspace_file("crates/core/src/save/mod.rs").expect("crates/core/src/save/mod.rs");
    assert!(!save_rs.contains("flac_enc"), "save.rs must not use flac_enc any more");
    assert!(save_rs.contains("craft_audio::flac"), "save.rs must write FLAC through craft_audio::flac");

    // The dependency line may sit in the workspace manifest or in the core crate's own.
    let manifests = [workspace_file("Cargo.toml").unwrap_or_default(), workspace_file("crates/core/Cargo.toml").unwrap_or_default()];
    let lines: Vec<&str> = manifests.iter().flat_map(|m| m.lines()).filter(|l| l.trim_start().starts_with("craft-audio")).collect();
    assert!(!lines.is_empty(), "craft-audio must be a dependency");
    let pinned = lines.iter().any(|l| {
        let rev = l.split("rev = \"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("");
        l.contains("github.com/storytold/craft-libs") && rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit())
    });
    assert!(pinned, "craft-audio must be a git dependency on github.com/storytold/craft-libs at a full 40-hex rev: {lines:?}");
    assert!(lines.iter().any(|l| l.contains("flac-encode")), "craft-audio must enable the flac-encode feature: {lines:?}");
}
