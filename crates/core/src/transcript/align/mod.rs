// Adopted from FaderFrame, crates/faderframe-speech/src/timing.rs at commit
// a5bb74011509c5d37f36c8aa71707300a82cf306 (https://github.com/BurningTreeC/faderframe).
// Licence of the original, kept as required:
//
// MIT License
//
// Copyright (c) 2026 BurningTreeC and the FaderFrame contributors
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Word timings, as the reference implementation finds them: the decoder
//! reads the window's text again (forced, no timestamps) and the
//! cross-attention of the checkpoint's alignment heads — which look at
//! the audio a token is heard in — gives a token × time matrix. Each head
//! is a softmax over the window's audio, standardised along the tokens
//! and median-filtered along time (7 frames); their mean, negated, is the
//! cost of a dynamic time warping through the text, and the frame where
//! the path enters a token is where it starts (20 ms frames). A word's
//! tokens run from its first token's start to the next word's.
//!
//! Punctuation joins the word next to it (opening marks the following,
//! closing marks the preceding), as the reference does.

mod grouping;
mod warp;

#[cfg(test)]
#[path = "align_tests.rs"]
mod tests;

pub use grouping::{Word, words};
pub use warp::{dtw, median_filter, token_starts};

/// Encoder frames a second (each 20 ms).
pub const FRAMES_PER_SECOND: f64 = 50.0;
