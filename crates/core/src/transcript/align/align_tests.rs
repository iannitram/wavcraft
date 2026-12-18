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

use super::*;

#[test]
fn the_median_filter_reflects_at_the_ends() {
    let x = [5.0, 1.0, 9.0, 2.0, 2.0, 8.0, 0.0];
    assert_eq!(median_filter(&x, 3), [1.0, 5.0, 2.0, 2.0, 2.0, 2.0, 8.0]);
    // Too short to filter.
    assert_eq!(median_filter(&[1.0, 3.0], 7), [1.0, 3.0]);
}

#[test]
fn the_warping_path_follows_the_cheap_cells() {
    // Three tokens over eight frames: cheap where each is heard.
    let rows = 3;
    let cols = 8;
    let heard = [0..2, 2..5, 5..8];
    let mut cost = vec![1.0f32; rows * cols];
    for (r, span) in heard.iter().enumerate() {
        for c in span.clone() {
            cost[r * cols + c] = 0.0;
        }
    }
    let path = dtw(&cost, rows, cols);
    assert_eq!(path.first(), Some(&(0, 0)));
    assert_eq!(path.last(), Some(&(2, 7)));
    let enters: Vec<usize> = (0..rows).map(|r| path.iter().find(|p| p.0 == r).unwrap().1).collect();
    assert_eq!(enters, [0, 2, 5]);
    assert!(path.windows(2).all(|w| w[1].0 >= w[0].0 && w[1].1 >= w[0].1));
}

/// The heads attend where each token is heard: the starts come out
/// there (the prompt rows skipped, the last row not timed).
#[test]
fn token_starts_come_from_the_attention() {
    let frames = 40;
    // Rows: one prompt token, four text tokens, the end.
    let rows = 6;
    let heard = [(0, 40), (2, 10), (10, 22), (22, 30), (30, 40), (35, 40)];
    let mut s = vec![-5.0f32; rows * frames];
    for (r, &(a, b)) in heard.iter().enumerate() {
        for c in a..b {
            s[r * frames + c] = 5.0;
        }
    }
    let starts = token_starts(&[s.clone(), s], rows, frames, 1);
    assert_eq!(starts.len(), 4);
    for (got, want) in starts.iter().zip([2, 10, 22, 30]) {
        assert!(got.abs_diff(want) <= 3, "{starts:?}");
    }
}

#[test]
fn tokens_make_words_and_marks_join_them() {
    let pieces: Vec<Vec<u8>> = [" And", " so", ",", " my", " fel", "low", " Americans"].iter().map(|p| p.as_bytes().to_vec()).collect();
    let starts = [0, 25, 40, 45, 60, 70, 80, 120];
    let probs = [0.9; 7];
    let w = words(&pieces, &starts, &probs, true, 1.0);
    let texts: Vec<&str> = w.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(texts, [" And", " so,", " my", " fellow", " Americans"]);
    assert!((w[0].start - 1.0).abs() < 1e-9);
    assert!((w[3].start - (1.0 + 60.0 / 50.0)).abs() < 1e-9);
    assert!((w[3].end - (1.0 + 80.0 / 50.0)).abs() < 1e-9);
    assert!((w[4].end - (1.0 + 120.0 / 50.0)).abs() < 1e-9);
    // An opening quote joins the next word.
    let pieces: Vec<Vec<u8>> = [" \"", "Hi", "\""].iter().map(|p| p.as_bytes().to_vec()).collect();
    let w = words(&pieces, &[0, 5, 10, 12], &[0.5; 3], true, 0.0);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].text, " \"Hi\"");
}

/// A character split over tokens stays whole; unspaced languages make
/// a word of every character.
#[test]
fn characters_over_tokens_stay_whole() {
    let ka = "か".as_bytes();
    let pieces = vec![ka[..1].to_vec(), ka[1..].to_vec(), "な".as_bytes().to_vec()];
    let w = words(&pieces, &[0, 3, 6, 9], &[1.0; 3], false, 0.0);
    let texts: Vec<&str> = w.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(texts, ["か", "な"]);
}
