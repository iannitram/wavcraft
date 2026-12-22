//! Deterministic boundary, block-edge, empty-range, and out-of-range edit tests against [`Model`].

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::ops::Range;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::{self, Change, ChannelMask, Crossfades, EditError, PasteAt};
use wavcraft_core::doc::history::History;

use super::{Model, NONE, TempDir, bits, check, clip_content, content, data, doc_from, store};

/// The test effect: exact in f32.
pub(crate) fn effect(x: f32) -> f32 {
    x * -0.5 + 0.25
}

/// Apply [`effect`] across all input and output slices.
fn effect_producer(_at: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
    for (i, o) in input.iter().zip(output.iter_mut()) {
        for (a, b) in i.iter().zip(o.iter_mut()) {
            *b = effect(*a);
        }
    }
    Ok(())
}

/// Run `replace_range` with [`effect_producer`] over `r` and `mask`.
pub(crate) fn replace(doc: &DocState, r: Range<u64>, mask: ChannelMask, xf: Crossfades) -> edit::Edit {
    edit::replace_range(doc, r, mask, "Effect", xf, &AtomicBool::new(false), effect_producer).unwrap()
}

/// Test 1 (synthetic part): each edit at the start, middle and end, across block edges, a
/// 1-frame range and the whole file, crossfades 0, against the model.
#[test]
fn each_edit_at_every_kind_of_place_matches_the_model() {
    let dir = TempDir::new("t1");
    let s = store(&dir.0.join("s"), 1 << 20);
    let frames = 20_000usize;
    let block = 4_096u64;
    let start = data(2, frames, 3);
    let doc = doc_from(&s, &start, block as usize);
    let len = frames as u64;
    let ranges: Vec<Range<u64>> =
        vec![0..1_000, 9_000..11_000, len - 1_000..len, block - 10..block + 10, block..2 * block, block - 1..block, 7..8, len - 1..len, 0..1, 0..len];
    let masks = [ChannelMask::ALL, ChannelMask::only(0), ChannelMask::only(1)];
    let clip_src = edit::copy(&doc, 100..1_300, ChannelMask::ALL).unwrap();
    let clip_want = Model(start.clone()).copy(100..1_300, ChannelMask::ALL);
    for r in &ranges {
        let ru = r.start as usize..r.end as usize;
        for &mask in &masks {
            let mut m = Model(start.clone());
            m.delete(ru.clone(), mask);
            check(&edit::delete(&doc, r.clone(), mask, NONE).unwrap().state, &m, &format!("delete {r:?} {mask:?}"));

            let (ed, clip) = edit::cut(&doc, r.clone(), mask, NONE).unwrap();
            check(&ed.state, &m, &format!("cut {r:?}"));
            assert_eq!(bits(&clip_content(&clip)), bits(&Model(start.clone()).copy(ru.clone(), mask)));

            let mut m = Model(start.clone());
            m.silence(ru.clone(), mask);
            check(&edit::silence(&doc, r.clone(), mask, NONE).unwrap().state, &m, &format!("silence {r:?} {mask:?}"));

            let mut m = Model(start.clone());
            m.replace(ru.clone(), mask);
            check(&replace(&doc, r.clone(), mask, NONE).state, &m, &format!("replace {r:?} {mask:?}"));

            let mut m = Model(start.clone());
            m.crop(ru.clone(), mask);
            check(&edit::crop(&doc, r.clone(), mask, NONE).unwrap().state, &m, &format!("crop {r:?} {mask:?}"));

            let mut m = Model(start.clone());
            m.paste(ru.clone(), &clip_want, mask);
            let ed = edit::paste(&doc, PasteAt::Replace(r.clone()), &clip_src, mask, NONE).unwrap();
            check(&ed.state, &m, &format!("paste over {r:?} {mask:?}"));

            for at in [r.start, r.end] {
                let mut m = Model(start.clone());
                m.paste(at as usize..at as usize, &clip_want, mask);
                check(&edit::paste(&doc, PasteAt::Insert(at), &clip_src, mask, NONE).unwrap().state, &m, &format!("paste at {at} {mask:?}"));
            }
        }
        for at in [r.start, r.end] {
            let mut m = Model(start.clone());
            m.insert_silence(at as usize, 777);
            check(&edit::insert_silence(&doc, at, 777, NONE).unwrap().state, &m, &format!("insert silence at {at}"));
        }
    }
    // Empty ranges are no-ops returning the same state, and the history records nothing.
    let mut h = History::new(doc.clone(), u64::MAX);
    for ed in [
        edit::delete(&doc, 5..5, ChannelMask::ALL, NONE).unwrap(),
        edit::silence(&doc, 5..5, ChannelMask::ALL, NONE).unwrap(),
        edit::crop(&doc, 5..5, ChannelMask::ALL, NONE).unwrap(),
        edit::crop(&doc, len..len, ChannelMask::ALL, NONE).unwrap(),
        edit::crop(&doc, 0..0, ChannelMask::ALL, NONE).unwrap(),
        edit::crop(&doc, 5..5, ChannelMask::only(0), NONE).unwrap(),
        edit::crop(&doc, 0..len, ChannelMask::only(1), NONE).unwrap(),
        edit::crop(&doc, 5..50, ChannelMask::NONE, NONE).unwrap(),
        edit::paste(&doc, PasteAt::Insert(5), &clip_src, ChannelMask::NONE, NONE).unwrap(),
        edit::cut(&doc, 5..5, ChannelMask::ALL, NONE).unwrap().0,
        edit::cut(&doc, len..len, ChannelMask::only(1), NONE).unwrap().0,
        edit::delete(&doc, len..len, ChannelMask::ALL, NONE).unwrap(),
        edit::insert_silence(&doc, 5, 0, NONE).unwrap(),
        replace(&doc, 5..5, ChannelMask::ALL, NONE),
        edit::delete(&doc, 5..50, ChannelMask::NONE, NONE).unwrap(),
    ] {
        assert!(ed.is_noop());
        assert!(ed.state.channels().iter().zip(doc.channels()).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
        assert_eq!(h.push_edit(ed.clone()), 0);
        h.push(ed.label, ed.state);
    }
    assert_eq!(h.steps().len(), 1);
    // A one-channel paste at the very end is no longer a no-op (#60): the file grows by the
    // clip's length, the active channel takes the whole clip and the other is padded with silence.
    let ed = edit::paste(&doc, PasteAt::Insert(len), &clip_src, ChannelMask::only(0), NONE).unwrap();
    assert_eq!(ed.change, Change::LengthFrom { frame: len });
    assert_eq!(ed.state.len_frames(), len + clip_src.len_frames());
    let got = content(&ed.state);
    assert_eq!(bits(&[got[0][len as usize..].to_vec()]), bits(&[clip_want[0].clone()]), "the whole clip at the end");
    assert!(got[1][len as usize..].iter().all(|x| x.to_bits() == 0), "the other channel is padded with silence");
    // Out of range is an error, not a panic.
    assert!(matches!(edit::delete(&doc, 10..len + 1, ChannelMask::ALL, NONE), Err(EditError::OutOfRange { .. })));
    assert!(matches!(edit::insert_silence(&doc, len + 1, 5, NONE), Err(EditError::OutOfRange { .. })));
}
