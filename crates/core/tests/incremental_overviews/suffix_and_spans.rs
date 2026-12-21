//! Edit-span diffing, aligned FFT suffix reuse, and undo reinstatement tests.

use wavcraft_core::doc::edit::{self, ChannelMask};
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::document::{Document, StoreChannel};
use wavcraft_core::spectrogram::{self, Columns, Overview, SpectrogramParams};

use super::{NONE, spiky};

#[test]
fn piece_diff_identical_insert_delete_and_one_channel() {
    let doc = Document::from_buffer(spiky(100_003)).unwrap();
    assert_eq!(EditSpan::between(&doc.state, &doc.state), EditSpan { at: 100_003, removed: 0, inserted: 0 });
    let inserted = edit::insert_silence(&doc.state, 37, 101, NONE).unwrap().state;
    assert_eq!(EditSpan::between(&doc.state, &inserted), EditSpan { at: 37, removed: 0, inserted: 101 });
    let deleted = edit::delete(&doc.state, 37..1_041, ChannelMask::ALL, NONE).unwrap().state;
    assert_eq!(EditSpan::between(&doc.state, &deleted), EditSpan { at: 37, removed: 1_004, inserted: 0 });
    let changed = edit::silence(&doc.state, 9_003..13_007, ChannelMask::only(1), NONE).unwrap().state;
    assert_eq!(EditSpan::between(&doc.state, &changed), EditSpan { at: 9_003, removed: 4_004, inserted: 4_004 });
    // Unrelated stores can reuse numeric block IDs; only shared handles prove identity.
    let other = Document::from_buffer(spiky(100_003)).unwrap();
    assert_eq!(EditSpan::between(&doc.state, &other.state), EditSpan { at: 0, removed: 100_003, inserted: 100_003 });
}

#[test]
fn aligned_fft_suffix_is_reused_and_pending_stale_blocks_survive_later_steps() {
    let doc = Document::from_buffer(spiky(310_007)).unwrap();
    let params = SpectrogramParams { fft_size: 512, ..SpectrogramParams::default() };
    let mut state = doc.state;
    let mut overview = Overview::build_from(&StoreChannel::new(&state, 0), &params);
    for length in [8 * params.fft_size as u64, 1, 8 * params.fft_size as u64] {
        let next = edit::insert_silence(&state, 50_003, length, NONE).unwrap().state;
        let span = EditSpan::between(&state, &next);
        overview.after_step(span, next.len_frames() as usize);
        let source = StoreChannel::new(&next, 0);
        let full = Overview::build_from(&source, &params);
        assert_eq!(overview.blocks().count(), full.blocks().count());
        for ((fresh, got), (_, want)) in overview.blocks().zip(full.blocks()) {
            if fresh {
                assert_eq!(got, want);
            }
        }
        if length > 1 && state.len_frames() == 310_007 {
            assert!(overview.blocks().last().unwrap().0, "an aligned shift reuses the last whole FFT block");
            assert!(overview.blocks().any(|(fresh, _)| !fresh), "the seam still needs new FFTs");
        } else {
            assert!(!overview.blocks().last().unwrap().0, "previously stale suffix stays stale across another edit");
        }
        // Render only a small view, leaving most stale blocks pending for the next edit.
        let columns = Columns::covering(45_000.0, 60_000.0, 2_000.0, &params);
        overview.refresh_visible(&source, &params, columns);
        assert_eq!(
            spectrogram::render_columns_from(&source, 48_000, columns, 32, &params, Some(&overview)),
            spectrogram::render_columns_from(&source, 48_000, columns, 32, &params, Some(&full))
        );
        state = next;
    }
}

#[test]
fn a_spectrogram_overview_reinstated_by_an_undo_equals_a_full_build() {
    let frames = 300_017usize;
    let doc = Document::from_buffer(spiky(frames)).unwrap();
    let params = SpectrogramParams { fft_size: 512, ..SpectrogramParams::default() };
    let before = doc.state.clone();
    let mut overview = Overview::build_from(&StoreChannel::new(&before, 0), &params);
    // The app keeps the overview of the step it leaves (a clone), then moves on.
    let kept = overview.clone();
    let next = edit::delete(&before, 37..50_040, ChannelMask::ALL, NONE).unwrap().state;
    let span = EditSpan::between(&before, &next);
    overview.after_step(span, next.len_frames() as usize);
    let view = Columns::covering(0.0, next.len_frames() as f64, 8_000.0, &params);
    overview.refresh_visible(&StoreChannel::new(&next, 0), &params, view);
    // Undo: the kept overview is re-installed for the earlier state and shows what a full build shows.
    let mut back = kept;
    let samples = StoreChannel::new(&before, 0);
    let full = Overview::build_from(&samples, &params);
    let view = Columns::covering(0.0, frames as f64, 8_000.0, &params);
    back.refresh_visible(&samples, &params, view);
    assert_eq!(
        spectrogram::render_columns_from(&samples, before.sample_rate(), view, 32, &params, Some(&back)),
        spectrogram::render_columns_from(&samples, before.sample_rate(), view, 32, &params, Some(&full))
    );
    back.refresh_blocks(&samples, &params, 0..usize::MAX);
    assert_eq!(back, full);
}
