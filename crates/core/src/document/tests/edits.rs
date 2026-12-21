//! Incremental peak overview update tests across edits and chunk boundaries.

use super::super::level::CHUNK;
use super::{Arc, AtomicBool, DocState, Document, PEAK_BLOCK, WavePeaks, spiky};
use crate::doc::edit::{self, ChannelMask, Crossfades};

const NONE: Crossfades = Crossfades::NONE;

/// After a small edit in the middle of a long file, the overview chunks wholly before the edit
/// are the same allocations as before: an edit allocates only the chunks it changes.
#[test]
fn an_edit_in_the_middle_shares_the_overview_chunks_before_it() {
    const FRAMES: usize = 4_500_000;
    let doc = Document::from_buffer(spiky(FRAMES)).unwrap();
    let at = 3_000_000u64;
    let edited = edit::delete(&doc.state, at..at + 500, ChannelMask::ALL, NONE).unwrap();
    let next = doc.after_step(edited.state).unwrap();
    // A chunk of level 0 covers CHUNK * PEAK_BLOCK frames, so the chunks before frame `at` are 0 and 1.
    let before = at as usize / (CHUNK * PEAK_BLOCK);
    assert_eq!(before, 2);
    for ch in 0..2 {
        let (old, new) = (&doc.peaks[ch].levels[0], &next.peaks[ch].levels[0]);
        assert!(new.chunks.len() > before, "channel {ch}: {} chunks", new.chunks.len());
        for k in 0..before {
            assert!(Arc::ptr_eq(&old.chunks[k], &new.chunks[k]), "channel {ch}, chunk {k} was copied");
        }
        assert_eq!(next.peaks[ch], WavePeaks::build(&next.state, ch).unwrap(), "channel {ch}");
    }
}

/// Each edited overview equals a full build of the new state: inserts, deletes and same-length
/// replaces, at the start, at the end and either side of a chunk boundary, one after another.
#[test]
fn edited_overviews_equal_full_builds_at_the_ends_and_chunk_boundaries() {
    const FRAMES: usize = 2_600_003;
    let boundary = (CHUNK * PEAK_BLOCK) as u64;
    /// Apply a 0.37 gain to every sample in `input`.
    fn gain(_: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> std::io::Result<()> {
        for (source, dest) in input.iter().zip(output.iter_mut()) {
            for (s, d) in source.iter().zip(dest.iter_mut()) {
                *d = *s * 0.37;
            }
        }
        Ok(())
    }
    type Step = (&'static str, Box<dyn Fn(&DocState) -> edit::Edit>);
    let steps: Vec<Step> = vec![
        ("delete at the start", Box::new(|s: &DocState| edit::delete(s, 10..300, ChannelMask::ALL, NONE).unwrap())),
        (
            "delete at the end",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::delete(s, n - 300..n, ChannelMask::ALL, NONE).unwrap()
            }),
        ),
        (
            "delete across a chunk boundary",
            Box::new(move |s: &DocState| edit::delete(s, boundary - 40..boundary + 60, ChannelMask::ALL, NONE).unwrap()),
        ),
        ("insert on a chunk boundary", Box::new(move |s: &DocState| edit::insert_silence(s, boundary, 777, NONE).unwrap())),
        (
            "insert at the end",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::insert_silence(s, n, 5_000, NONE).unwrap()
            }),
        ),
        (
            "replace across a chunk boundary, same length",
            Box::new(move |s: &DocState| {
                edit::replace_range(s, boundary - 500..boundary + 500, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), gain).unwrap()
            }),
        ),
        (
            "replace at the start, same length",
            Box::new(|s: &DocState| edit::replace_range(s, 0..1_000, ChannelMask::only(1), "Gain", NONE, &AtomicBool::new(false), gain).unwrap()),
        ),
        (
            "replace at the end, same length",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::replace_range(s, n - 1_000..n, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), gain).unwrap()
            }),
        ),
    ];
    let mut doc = Document::from_buffer(spiky(FRAMES)).unwrap();
    for (what, make) in &steps {
        let edited = make(&doc.state);
        doc = doc.after_step(edited.state).unwrap();
        for ch in 0..doc.channels() {
            assert_eq!(doc.peaks[ch], WavePeaks::build(&doc.state, ch).unwrap(), "{what}, channel {ch}");
        }
    }
}
