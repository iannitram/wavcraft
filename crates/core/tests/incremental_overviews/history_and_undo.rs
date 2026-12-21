//! Edit history, undo/redo, and whole-file rebuild tests for incremental overviews.

use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask, PasteAt};
use wavcraft_core::doc::history::History;
use wavcraft_core::document::{Document, StoreChannel, WavePeaks};
use wavcraft_core::spectrogram::{Overview, SpectrogramParams};

use super::{NONE, gain_state, spiky, step_and_check, verify_step};

#[test]
fn real_edits_undo_and_redo_equal_full_overviews() {
    let mut doc = Document::from_buffer(spiky(2_100_013)).unwrap();
    let mut history = History::new(doc.state.clone(), u64::MAX);
    let params = SpectrogramParams { fft_size: 512, ..SpectrogramParams::default() };
    let mut overviews: Vec<_> = (0..2).map(|ch| Overview::build_from(&StoreChannel::new(&doc.state, ch), &params)).collect();
    for step in 0..5 {
        let state = history.current();
        let len = state.len_frames();
        let edit = match step {
            0 => edit::delete(state, 37..1_000_040, ChannelMask::ALL, NONE).unwrap(),
            1 => {
                let clip = edit::copy(state, 97..8_102, ChannelMask::ALL).unwrap();
                edit::paste(state, PasteAt::Insert(len / 2 + 3), &clip, ChannelMask::ALL, NONE).unwrap()
            }
            2 => edit::replace_range(
                state,
                len - 19_007..len - 1_019,
                ChannelMask::only(1),
                "Gain",
                NONE,
                &AtomicBool::new(false),
                |_, input, output| {
                    for (source, dest) in input.iter().zip(output) {
                        for (s, d) in source.iter().zip(dest.iter_mut()) {
                            *d = *s * 0.37;
                        }
                    }
                    Ok(())
                },
            )
            .unwrap(),
            3 => edit::crop(state, 313..len - 727, ChannelMask::ALL, NONE).unwrap(),
            _ => edit::insert_silence(state, 41, 1, NONE).unwrap(),
        };
        history.push_edit(edit);
        verify_step(&mut doc, &mut overviews, history.current().as_ref().clone(), &params);
    }
    for _ in 0..5 {
        let state = history.undo().unwrap();
        verify_step(&mut doc, &mut overviews, state.as_ref().clone(), &params);
    }
    for _ in 0..5 {
        let state = history.redo().unwrap();
        verify_step(&mut doc, &mut overviews, state.as_ref().clone(), &params);
    }
}

#[test]
fn whole_file_step_then_undo_reuses_cached_blocks() {
    let frames = 2_100_013usize;
    let len = frames as u64;
    let mut doc = Document::from_buffer(spiky(frames)).unwrap();
    let original = doc.state.clone();
    let mut history = History::new(doc.state.clone(), u64::MAX);
    // Whole-file gain: every block is new, so the step reads the file once.
    history.push_edit(
        edit::replace_range(&doc.state, 0..len, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), |_, input, output| {
            for (source, dest) in input.iter().zip(output) {
                for (s, d) in source.iter().zip(dest.iter_mut()) {
                    *d = *s * 0.37;
                }
            }
            Ok(())
        })
        .unwrap(),
    );
    let (next, _) = step_and_check(&doc, history.current().as_ref().clone());
    assert!(next.peak_report.full_rebuild, "a whole-file gain takes the full build");
    doc = next;
    let cur = history.current();
    history.push_edit(edit::delete(cur, 37..38, ChannelMask::ALL, NONE).unwrap());
    let (next, _) = step_and_check(&doc, history.current().as_ref().clone());
    assert!(!next.peak_report.full_rebuild);
    doc = next;
    let undone_small = history.undo().unwrap().as_ref().clone();
    let (next, _) = step_and_check(&doc, undone_small);
    doc = next;
    // Undo the whole-file gain: its pieces are the original blocks, all summarised at open.
    let (next, loads) = step_and_check(&doc, history.undo().unwrap().as_ref().clone());
    assert!(loads <= 4, "undo of the whole-file gain loaded {loads} store blocks");
    assert_eq!(next.state.len_frames(), len);
    doc = next;
    // Redo: the gained blocks were summarised when the gain was made.
    let (next, loads) = step_and_check(&doc, history.redo().unwrap().as_ref().clone());
    assert!(loads <= 4, "redo of the whole-file gain loaded {loads} store blocks");
    doc = next;
    let (next, _) = step_and_check(&doc, history.redo().unwrap().as_ref().clone());
    doc = next;
    // Jump straight back to the original, two steps at once.
    let (next, loads) = step_and_check(&doc, original.clone());
    assert!(loads <= 4, "jump back two steps loaded {loads} store blocks");
    assert_eq!(next.state.len_frames(), len);
}

#[test]
fn a_mostly_whole_file_change_uses_the_full_build() {
    let frames = 2_100_013usize;
    let len = frames as u64;
    let doc = Document::from_buffer(spiky(frames)).unwrap();
    for (range, full) in [(0..len * 3 / 4, true), (0..len / 4, false)] {
        let next = doc.after_step(gain_state(&doc.state, range.clone())).unwrap();
        assert_eq!(next.peak_report.full_rebuild, full, "change {range:?} of {len} frames");
        for ch in 0..next.channels() {
            assert_eq!(next.peaks[ch], WavePeaks::build(&next.state, ch).unwrap(), "channel {ch}, change {range:?}");
        }
    }
}
