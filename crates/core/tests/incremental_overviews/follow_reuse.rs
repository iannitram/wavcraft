//! `Overview::follow`: audio an edit only moved is reused, compared with a full build.

use std::sync::atomic::{AtomicUsize, Ordering};

use wavcraft_core::DocState;
use wavcraft_core::doc::edit::{self, ChannelMask, PasteAt};
use wavcraft_core::doc::history::History;
use wavcraft_core::document::{Document, StoreChannel};
use wavcraft_core::spectrogram::{Columns, Overview, Samples, SpectrogramParams};

use super::{NONE, spiky};

const FFT: usize = 512;
const HOP: u64 = 256;

/// A channel reader that counts the frames asked of it.
struct Counting<'a>(StoreChannel<'a>, AtomicUsize);

impl Samples for Counting<'_> {
    /// The channel's length.
    fn len(&self) -> usize {
        self.0.len()
    }

    /// Read, adding to the count.
    fn read(&self, start: usize, out: &mut [f32]) {
        self.1.fetch_add(out.len(), Ordering::Relaxed);
        self.0.read(start, out);
    }
}

/// Follow `old` to `new` and compare with a full build at each stage: the blocks said to be exact,
/// the provisional ones (within their neighbours when the shift is whole hops), what a whole-file
/// view reads (at most `seams` seams' worth of blocks), and the refined result.
fn check(overview: &mut Overview, old: &DocState, new: &DocState, seams: usize, whole_hops: bool, what: &str) {
    let params = SpectrogramParams { fft_size: FFT, ..SpectrogramParams::default() };
    overview.follow(old.channel(0).unwrap(), new.channel(0).unwrap());
    let samples = Counting(StoreChannel::new(new, 0), AtomicUsize::new(0));
    let full = Overview::build_from(&samples.0, &params);
    let want: Vec<&[u8]> = full.blocks().map(|(_, levels)| levels).collect();
    assert_eq!(overview.blocks().count(), want.len(), "{what}");
    for (b, (fresh, got)) in overview.blocks().enumerate() {
        assert!(!fresh || got == want[b], "{what}: block {b} is said to be exact");
    }
    let view = Columns::covering(0.0, new.len_frames() as f64, 8_000.0, &params);
    overview.refresh_visible(&samples, &params, view);
    let read = samples.1.load(Ordering::Relaxed);
    assert!(read <= (3 * seams + 2) * 16 * FFT, "{what}: read {read} frames");
    if whole_hops {
        for (b, (_, got)) in overview.blocks().enumerate() {
            let around = &want[b.saturating_sub(1)..(b + 2).min(want.len())];
            for (bin, level) in got.iter().enumerate() {
                assert!(*level >= want[b][bin], "{what}: block {b} bin {bin} lost a sound");
                assert!(*level <= around.iter().map(|w| w[bin]).max().unwrap(), "{what}: block {b} bin {bin} added one");
            }
        }
    }
    while overview.refine(&samples, &params) {}
    overview.refresh_blocks(&samples, &params, 0..usize::MAX);
    assert_eq!(*overview, full, "{what}: refined");
}

#[test]
fn moved_audio_is_reused_after_delete_insert_paste_cuts_undo_and_redo() {
    let doc = Document::from_buffer(spiky(1_200_011)).unwrap();
    let params = SpectrogramParams { fft_size: FFT, ..SpectrogramParams::default() };
    let start = doc.state.clone();
    let built = Overview::build_from(&StoreChannel::new(&start, 0), &params);
    // Shifts of whole blocks, of whole hops only, and of neither.
    for len in [32 * HOP, 1_001 * HOP, 100_003] {
        let whole = len % HOP == 0;
        let delete = edit::delete(&start, 200_003..200_003 + len, ChannelMask::ALL, NONE).unwrap();
        let insert = edit::insert_silence(&start, 200_003, len, NONE).unwrap();
        // Copied from a whole number of hops past where it lands.
        let from = 200_003 + 1_200 * HOP;
        let clip = edit::copy(&start, from..from + len, ChannelMask::ALL).unwrap();
        let paste = edit::paste(&start, PasteAt::Insert(200_003), &clip, ChannelMask::ALL, NONE).unwrap();
        for (name, edited, seams) in [("delete", delete, 1), ("insert", insert, 2), ("paste", paste, 4)] {
            let what = format!("{name} of {len}");
            let mut history = History::new(start.clone(), u64::MAX);
            history.push_edit(edited);
            let next = history.current().as_ref().clone();
            let mut overview = built.clone();
            // Silence inserted is new audio: it is analysed, as well as the seams.
            let new_audio = if name == "insert" { len as usize / (16 * HOP as usize) / 3 + 2 } else { 0 };
            check(&mut overview, &start, &next, seams + new_audio, whole, &what);
            let back = history.undo().unwrap().as_ref().clone();
            check(
                &mut overview,
                &next,
                &back,
                seams + if name == "delete" { len as usize / 4_096 / 3 + 2 } else { 0 },
                whole,
                &format!("undo {what}"),
            );
            let again = history.redo().unwrap().as_ref().clone();
            check(&mut overview, &back, &again, seams + new_audio, whole, &format!("redo {what}"));
        }
        // Several cuts in one step.
        let mut cut = start.clone();
        for at in [900_000u64, 600_000, 100_000] {
            cut = edit::delete(&cut, at..at + len / 3 / HOP * HOP, ChannelMask::ALL, NONE).unwrap().state;
        }
        check(&mut built.clone(), &start, &cut, 3, whole, &format!("three cuts of {len} / 3"));
    }
}
