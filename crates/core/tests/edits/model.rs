//! Plain-vector reference model for synthetic document edit verification.

use std::ops::Range;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::ChannelMask;

use super::{bits, content, effect};

/// The reference model: plain vectors, the same operations written the obvious way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Model(pub(crate) Vec<Vec<f32>>);

impl Model {
    /// Frame length of the first channel in the model.
    pub(crate) fn len(&self) -> usize {
        self.0[0].len()
    }

    /// Delete `r` across all channels, or silence `r` when `mask` covers only some channels.
    pub(crate) fn delete(&mut self, r: Range<usize>, mask: ChannelMask) {
        if mask.covers_all(self.0.len()) {
            for c in &mut self.0 {
                c.drain(r.clone());
            }
        } else {
            self.silence(r, mask);
        }
    }

    /// Copy `r` from every channel in `mask`.
    pub(crate) fn copy(&self, r: Range<usize>, mask: ChannelMask) -> Vec<Vec<f32>> {
        self.0.iter().enumerate().filter(|(c, _)| mask.contains(*c)).map(|(_, v)| v[r.clone()].to_vec()).collect()
    }

    /// Every channel in `mask`: insert (or replace `r`). Only some: overwrite those channels from
    /// `r.start` for the clip's length; when that runs past the end the file grows to
    /// `r.start + clip_len` and the other channels are padded with exact silence (#60).
    pub(crate) fn paste(&mut self, r: Range<usize>, clip: &[Vec<f32>], mask: ChannelMask) {
        if clip.is_empty() || clip[0].is_empty() {
            return;
        }
        let n = self.0.len();
        if !mask.covers_all(n) {
            let len = self.len();
            let clip_len = clip[0].len();
            if r.start + clip_len > len {
                // #60: the file grows; the active channels take the whole clip from `r.start`
                // and the other channels keep their audio, padded with silence to the new end.
                let new_len = r.start + clip_len;
                for (c, ch) in self.0.iter_mut().enumerate() {
                    if mask.contains(c) {
                        let src = if clip.len() == n { &clip[c] } else { &clip[0] };
                        ch.resize(r.start, 0.0);
                        ch.extend_from_slice(src);
                    } else {
                        ch.resize(new_len, 0.0);
                    }
                }
                return;
            }
            for (c, ch) in self.0.iter_mut().enumerate() {
                if !mask.contains(c) {
                    continue;
                }
                let src = if clip.len() == n { &clip[c] } else { &clip[0] };
                ch[r.start..r.start + clip_len].copy_from_slice(src);
            }
            return;
        }
        let src: Vec<Vec<f32>> = if clip.len() == n {
            clip.to_vec()
        } else if clip.len() == 1 {
            vec![clip[0].clone(); n]
        } else {
            let scale = 1.0 / clip.len() as f32;
            let mut acc = clip[0].clone();
            for c in &clip[1..] {
                for (a, b) in acc.iter_mut().zip(c) {
                    *a += *b;
                }
            }
            vec![acc.iter().map(|a| a * scale).collect()]
        };
        for (c, s) in self.0.iter_mut().zip(src) {
            c.splice(r.clone(), s);
        }
    }

    /// Fill `r` with zeros on every channel included in `mask`.
    pub(crate) fn silence(&mut self, r: Range<usize>, mask: ChannelMask) {
        for (i, c) in self.0.iter_mut().enumerate() {
            if mask.contains(i) {
                c[r.clone()].fill(0.0);
            }
        }
    }

    /// Splice `frames` zero samples at `at` across every channel.
    pub(crate) fn insert_silence(&mut self, at: usize, frames: usize) {
        for c in &mut self.0 {
            c.splice(at..at, std::iter::repeat_n(0.0, frames));
        }
    }

    /// Crop of an empty range is no edit: Audition greys Crop out with nothing selected and Ctrl+T
    /// leaves the file as it is (`plan/tasks/audition-check.md`, 2026-10-16 Result, item 6).
    /// Every channel in `mask`: keep only `r`. Only some (Audition's one-channel Crop, the same
    /// Result, item 4a): silence everything outside `r` in those channels, same length.
    pub(crate) fn crop(&mut self, r: Range<usize>, mask: ChannelMask) {
        if r.is_empty() {
            return;
        }
        if !mask.covers_all(self.0.len()) {
            for (i, c) in self.0.iter_mut().enumerate() {
                if mask.contains(i) {
                    c[..r.start].fill(0.0);
                    c[r.end..].fill(0.0);
                }
            }
            return;
        }
        for c in &mut self.0 {
            *c = c[r.clone()].to_vec();
        }
    }

    /// Apply the synthetic test effect over `r` on every channel in `mask`.
    pub(crate) fn replace(&mut self, r: Range<usize>, mask: ChannelMask) {
        for (i, c) in self.0.iter_mut().enumerate() {
            if mask.contains(i) {
                for x in &mut c[r.clone()] {
                    *x = effect(*x);
                }
            }
        }
    }
}

/// Assert that `doc` matches `model` in frame length and bit-exact sample values.
pub(crate) fn check(doc: &DocState, model: &Model, what: &str) {
    assert_eq!(doc.len_frames(), model.len() as u64, "{what}: length");
    assert!(bits(&content(doc)) == bits(&model.0), "{what}: content differs from the model");
}
