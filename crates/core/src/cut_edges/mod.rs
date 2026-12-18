//! Cut edges for edit by transcript (L3, L4): moves each edge of a cut from the word time the
//! speech model gave to the quietest moment close by, then onto a zero crossing. Word times are
//! only good to tens of milliseconds, so a cut placed exactly on them can keep the tail of a
//! deleted word or clip the start of the next one. Pure arithmetic on a short mono window that
//! the caller reads from the store ([`window`]); never the whole file (I7).
//!
//! Ported from toaster's `src-tauri/src/managers/splice/boundaries.rs` (`snap_to_zero_crossing`,
//! `snap_to_energy_valley`, `snap_segments_energy_biased`) at commit
//! 5973af681d17e8347b504473153a48d333db01de of https://github.com/itsnotaboutthecell/toaster.
//! Changes: frames instead of microseconds, a running sum of squares so an edge costs O(reach),
//! a caller-supplied window instead of the decoded file, and this crate's zero-crossing rule
//! (`actions::zero_crossing`: frame `i` is a crossing when it is 0 or its sign differs from
//! frame `i - 1`). That code is used under the MIT licence:
//!
//! Copyright (c) 2025 CJ Pais
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

mod reach;
mod snap;
#[cfg(test)]
mod tests;

pub use reach::{ENERGY_FRAME_MS, ENERGY_REACH_MS, Reach, ZERO_REACH_MS, window};
pub use snap::{quiet_edge, quiet_ranges};
