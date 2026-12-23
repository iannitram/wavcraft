//! Property tests comparing random edit sequences and undo/redo walks against [`Model`].

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use wavcraft_core::doc::edit::{self, ChannelMask, Clip, PasteAt};
use wavcraft_core::doc::history::History;

use super::{Model, NONE, TempDir, bits, check, clip_content, data, doc_from, replace, store};

/// One random edit, its numbers scaled to the document when applied.
#[derive(Debug, Clone)]
pub(crate) struct Op {
    pub(crate) kind: u8,
    pub(crate) a: u32,
    pub(crate) b: u32,
    pub(crate) mask: u8,
}

/// Proptest strategy drawing random edit operations and channel masks.
fn op() -> impl Strategy<Value = Op> {
    (0u8..8, any::<u32>(), any::<u32>(), 1u8..4).prop_map(|(kind, a, b, mask)| Op { kind, a, b, mask })
}

/// Apply `op` to the document (pushing it on the history) and to the model.
pub(crate) fn apply(op: &Op, h: &mut History, model: &mut Model, clipboard: &mut Option<(Clip, Vec<Vec<f32>>)>) {
    let doc = h.current().clone();
    let len = doc.len_frames();
    let s = u64::from(op.a) % (len + 1);
    let e = s + u64::from(op.b) % (len - s + 1);
    let r = s..e;
    let ru = s as usize..e as usize;
    let mask = ChannelMask::from_bits(u64::from(op.mask));
    let ed = match op.kind {
        0 => {
            model.delete(ru, mask);
            edit::delete(&doc, r, mask, NONE).unwrap()
        }
        1 => {
            let want = model.copy(ru.clone(), mask);
            let (ed, clip) = edit::cut(&doc, r, mask, NONE).unwrap();
            assert_eq!(bits(&clip_content(&clip)), bits(&want), "cut clip");
            model.delete(ru, mask);
            *clipboard = Some((clip, want));
            ed
        }
        2 => {
            let clip = edit::copy(&doc, r, mask).unwrap();
            let want = model.copy(ru, mask);
            assert_eq!(bits(&clip_content(&clip)), bits(&want), "copy");
            *clipboard = Some((clip, want));
            return;
        }
        3 => {
            let Some((clip, want)) = clipboard.as_ref() else { return };
            // The top bit of `b` picks the op's own mask (one channel or both) over all channels;
            // `op.mask` still picks insert (1) or replace (2, 3).
            let pmask = if op.b & 0x8000_0000 != 0 { mask } else { ChannelMask::ALL };
            if op.mask == 1 {
                model.paste(s as usize..s as usize, want, pmask);
                edit::paste(&doc, PasteAt::Insert(s), clip, pmask, NONE).unwrap()
            } else {
                model.paste(ru, want, pmask);
                edit::paste(&doc, PasteAt::Replace(r), clip, pmask, NONE).unwrap()
            }
        }
        4 => {
            model.silence(ru, mask);
            edit::silence(&doc, r, mask, NONE).unwrap()
        }
        5 => {
            let frames = u64::from(op.b % 5_000);
            model.insert_silence(s as usize, frames as usize);
            edit::insert_silence(&doc, s, frames, NONE).unwrap()
        }
        6 => {
            // Keep crops from emptying the document too often: at least half of it.
            let e = (s + len / 2 + u64::from(op.b) % (len / 2 + 1)).min(len);
            // Mask 3 is both channels (the length changes); 1 or 2 one channel (silences, same length).
            model.crop(s as usize..e as usize, mask);
            edit::crop(&doc, s..e, mask, NONE).unwrap()
        }
        _ => {
            model.replace(ru, mask);
            replace(&doc, r, mask, NONE)
        }
    };
    h.push_edit(ed);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Tests 2, 3 and 4: random sequences of 1-50 edits of every kind with random channel masks
    /// (crossfades 0) equal the model after every step; undo all is bit-identical to the start
    /// (pieces and length too); undo half then redo all is the state before the undos.
    #[test]
    fn random_edits_match_the_model_and_undo_redo(ops in prop::collection::vec(op(), 1..50), block in 700usize..9_000, frames in 1usize..40_000) {
        let dir = TempDir::new(&format!("prop-{block}-{frames}-{}", ops.len()));
        let s = store(&dir.0.join("s"), 1 << 20);
        let start = data(2, frames, block);
        let doc = doc_from(&s, &start, block);
        let pieces = (doc.piece_count(0), doc.piece_count(1));
        let mut h = History::new(doc, u64::MAX);
        let mut model = Model(start.clone());
        let mut clipboard = None;
        let mut models = vec![model.clone()];
        for (i, o) in ops.iter().enumerate() {
            if model.len() == 0 {
                break;
            }
            apply(o, &mut h, &mut model, &mut clipboard);
            check(h.current(), &model, &format!("step {i} {o:?}"));
            if h.steps().len() > models.len() {
                models.push(model.clone());
            }
        }
        prop_assert_eq!(h.steps().len(), models.len());
        let last = h.current().clone();
        // Test 4: undo half, redo all.
        let n = h.cursor();
        for _ in 0..n / 2 {
            h.undo().unwrap();
        }
        check(h.current(), &models[h.cursor()], "after undoing half");
        while h.redo().is_some() {}
        prop_assert!(std::sync::Arc::ptr_eq(h.current(), &last));
        check(h.current(), &model, "after redo all");
        // Test 3: undo all.
        while h.undo().is_some() {}
        let first = h.current();
        check(first, &Model(start.clone()), "after undo all");
        prop_assert_eq!((first.piece_count(0), first.piece_count(1)), pieces);
        prop_assert_eq!(first.len_frames(), frames as u64);
    }
}
