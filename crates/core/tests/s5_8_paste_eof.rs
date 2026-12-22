//! S5.8 / #60: one-channel Paste at the end of the file, as Audition 26.5 does it (owner-recorded
//! result, 2026-10-23). With only the left channel active in a 480000-frame stereo file and a
//! 240000-frame mono clip on the clipboard:
//!
//! - Case A, a cursor at 384000 (`PasteAt::Insert`): the file grows to 624000 frames, the left
//!   channel holds the clip from 384000, the right channel is unchanged up to 480000 and exact
//!   0.0 (silence) from there to the new end. One "Paste Audio" step on the History.
//! - Case B, a selection 192000..240000 (`PasteAt::Replace`): the length stays 480000, the whole
//!   clip is written from 192000 to 432000 on the left, the right channel is untouched, and the
//!   step reports 192000..432000 on channel 0 (the range selected after the paste). One step.
//!
//! A second cursor (460000) in case A makes a stub that returns one fixed length or one fixed
//! channel fail. Crossfades are off so every kept and pasted sample is exact.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::doc::edit::{self, Change, ChannelMask, Clip, Crossfades, PasteAt};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;
const NONE: Crossfades = Crossfades::NONE;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-s58-test-{}-{name}", std::process::id()));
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

fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes: 1 << 20, cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// A document holding `data` (one `Vec` per channel), written in blocks of `block` frames.
fn doc_from(s: &Store, data: &[Vec<f32>], block: usize) -> DocState {
    let chans = data
        .iter()
        .map(|c| Channel::from_pieces(c.chunks(block.clamp(1, BLOCK_FRAMES)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap())))
        .collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

fn bits(v: &[Vec<f32>]) -> Vec<Vec<u32>> {
    v.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Distinct test values (65,536 in a row), each a 16-bit step, so exact in f32.
fn data(channels: usize, frames: usize, seed: usize) -> Vec<Vec<f32>> {
    (0..channels).map(|c| (0..frames).map(|i| (((i * 31 + c * 7_919 + seed * 104_729) % 65_536) as f32 - 32_768.0) / 32_768.0).collect()).collect()
}

/// The 480000-frame stereo file and the 240000-frame mono clip the two cases share.
struct Fixture {
    _dir: TempDir,
    doc: DocState,
    file: Vec<Vec<f32>>,
    clip: Clip,
    clip_samples: Vec<Vec<f32>>,
}

fn fixture(name: &str) -> Fixture {
    let dir = TempDir::new(name);
    let s = store(&dir.0.join("s"));
    let file = data(2, 480_000, 1);
    let doc = doc_from(&s, &file, 100_000);
    let clip_samples = data(1, 240_000, 2);
    let clip_doc = doc_from(&s, &clip_samples, 60_000);
    let clip = edit::copy(&clip_doc, 0..240_000, ChannelMask::ALL).unwrap();
    assert_eq!(clip.channel_count(), 1);
    assert_eq!(clip.len_frames(), 240_000);
    Fixture { _dir: dir, doc, file, clip, clip_samples }
}

/// Case A: a one-channel Insert whose clip runs past the end grows the file; the other channel
/// keeps its audio and gets exact silence past the old end.
#[test]
fn one_channel_insert_past_the_end_grows_the_file_and_pads_the_other_channel() {
    let f = fixture("case-a");
    let old = 480_000usize;
    // Two different lengths: 384000 + 240000 = 624000, and 460000 + 240000 = 700000.
    for (cursor, new_len) in [(384_000usize, 624_000usize), (460_000usize, 700_000usize)] {
        let mut h = History::new(f.doc.clone(), u64::MAX);
        let ed = edit::paste(h.current(), PasteAt::Insert(cursor as u64), &f.clip, ChannelMask::only(0), NONE).unwrap();
        let what = format!("insert at {cursor}");
        assert_eq!(ed.label, edit::PASTE_AUDIO, "{what}");
        assert_eq!(ed.state.len_frames(), new_len as u64, "{what}: the file grows by the clip's length");
        assert_eq!(ed.change, Change::LengthFrom { frame: cursor as u64 }, "{what}");
        let got = content(&ed.state);
        assert_eq!(bits(&[got[0][..cursor].to_vec()]), bits(&[f.file[0][..cursor].to_vec()]), "{what}: left before the cursor is unchanged");
        assert_eq!(bits(&[got[0][cursor..].to_vec()]), bits(&[f.clip_samples[0].clone()]), "{what}: the left channel is the whole clip");
        assert_eq!(bits(&[got[1][..old].to_vec()]), bits(&[f.file[1].clone()]), "{what}: right is unchanged to the old end");
        assert!(got[1][old..].iter().all(|x| x.to_bits() == 0), "{what}: right is exact 0.0 past the old end");
        h.push_edit(ed);
        assert_eq!(h.steps().len(), 2, "{what}: one Paste step on the history");
        assert_eq!(h.steps()[1].label(), edit::PASTE_AUDIO, "{what}");
    }
}

/// Case B: a one-channel Replace over a selection keeps the length and writes the whole clip from
/// the selection's start; the step's range is the stretch selected after the paste.
#[test]
fn one_channel_replace_over_a_selection_keeps_the_length_and_writes_the_whole_clip() {
    let f = fixture("case-b");
    let mut h = History::new(f.doc.clone(), u64::MAX);
    let ed = edit::paste(h.current(), PasteAt::Replace(192_000..240_000), &f.clip, ChannelMask::only(0), NONE).unwrap();
    assert_eq!(ed.label, edit::PASTE_AUDIO);
    assert_eq!(ed.change, Change::SameLength { range: 192_000..432_000, channels: ChannelMask::only(0) });
    assert_eq!(ed.state.len_frames(), 480_000, "the length stays");
    let got = content(&ed.state);
    assert_eq!(bits(&[got[0][..192_000].to_vec()]), bits(&[f.file[0][..192_000].to_vec()]), "left before the selection is unchanged");
    assert_eq!(bits(&[got[0][192_000..432_000].to_vec()]), bits(&[f.clip_samples[0].clone()]), "the whole clip is written from 192000");
    assert_eq!(bits(&[got[0][432_000..].to_vec()]), bits(&[f.file[0][432_000..].to_vec()]), "left after the clip is unchanged");
    assert_eq!(bits(&[got[1].clone()]), bits(&[f.file[1].clone()]), "right is unchanged");
    assert!(std::sync::Arc::ptr_eq(&ed.state.channels()[1], &f.doc.channels()[1]), "right is the same channel");
    h.push_edit(ed);
    assert_eq!(h.steps().len(), 2, "one Paste step on the history");
    assert_eq!(h.steps()[1].label(), edit::PASTE_AUDIO);
}
