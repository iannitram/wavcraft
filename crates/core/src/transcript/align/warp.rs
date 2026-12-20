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

//! Cross-attention filtering and dynamic time warping for token start frames.

/// The median filter's width (frames).
const MEDIAN_WIDTH: usize = 7;

/// The median of each run of `width` values along `x` (reflected at the
/// ends; shorter rows than half the width stay as they are).
pub fn median_filter(x: &[f32], width: usize) -> Vec<f32> {
    let pad = width / 2;
    let n = x.len();
    if n <= pad || width < 2 {
        return x.to_vec();
    }
    let at = |i: isize| -> f32 {
        let last = n as isize - 1;
        let j = if i < 0 {
            -i
        } else if i > last {
            2 * last - i
        } else {
            i
        };
        x[j.clamp(0, last) as usize]
    };
    let mut window = vec![0.0f32; width];
    (0..n)
        .map(|i| {
            for (k, w) in window.iter_mut().enumerate() {
                *w = at(i as isize + k as isize - pad as isize);
            }
            window.sort_by(f32::total_cmp);
            window[width / 2]
        })
        .collect()
}

/// The cheapest monotonic path through `cost` (`rows × cols`, row-major)
/// from its first cell to its last, moving down, right or diagonally:
/// the (row, column) pairs along it.
pub fn dtw(cost: &[f32], rows: usize, cols: usize) -> Vec<(usize, usize)> {
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let w = cols + 1;
    let mut acc = vec![f32::INFINITY; (rows + 1) * w];
    // 0: diagonal, 1: from above, 2: from the left.
    let mut trace = vec![0u8; (rows + 1) * w];
    acc[0] = 0.0;
    for j in 1..=cols {
        for i in 1..=rows {
            let c0 = acc[(i - 1) * w + j - 1];
            let c1 = acc[(i - 1) * w + j];
            let c2 = acc[i * w + j - 1];
            let (c, t) = if c0 < c1 && c0 < c2 {
                (c0, 0)
            } else if c1 < c0 && c1 < c2 {
                (c1, 1)
            } else {
                (c2, 2)
            };
            acc[i * w + j] = cost[(i - 1) * cols + j - 1] + c;
            trace[i * w + j] = t;
        }
    }
    let (mut i, mut j) = (rows, cols);
    let mut path = Vec::with_capacity(rows + cols);
    while i > 0 && j > 0 {
        path.push((i - 1, j - 1));
        match trace[i * w + j] {
            0 => {
                i -= 1;
                j -= 1;
            }
            1 => i -= 1,
            _ => j -= 1,
        }
    }
    // Off the edge (never with a finite cost): straight to the origin.
    while i > 0 {
        i -= 1;
        path.push((i, 0));
    }
    while j > 0 {
        j -= 1;
        path.push((0, j));
    }
    path.dedup();
    path.reverse();
    path
}

/// Where each row of the token × time matrix starts: from the heads'
/// scores (per head `rows × frames`, before the softmax), the frame at
/// which the warping path enters each of `rows[skip..rows - 1]`. A row's
/// query predicts the next token, so with the sequence `prompt (skip
/// tokens), no-timestamps, text…, end`, entry `i` is where text token `i`
/// starts and the last entry where the last one ends.
pub fn token_starts(scores: &[Vec<f32>], rows: usize, frames: usize, skip: usize) -> Vec<usize> {
    if rows <= skip + 1 || frames == 0 {
        return Vec::new();
    }
    let mut matrix = vec![0.0f32; rows * frames];
    let mut heads = 0;
    for s in scores.iter().filter(|s| s.len() == rows * frames) {
        heads += 1;
        // The softmax over the window's audio.
        let mut w = s.clone();
        for row in w.chunks_mut(frames) {
            let top = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let mut sum = 0.0;
            for v in row.iter_mut() {
                *v = (*v - top).exp();
                sum += *v;
            }
            for v in row.iter_mut() {
                *v /= sum.max(f32::MIN_POSITIVE);
            }
        }
        // Standardised along the tokens.
        for c in 0..frames {
            let mean = (0..rows).map(|r| w[r * frames + c]).sum::<f32>() / rows as f32;
            let var = (0..rows).map(|r| (w[r * frames + c] - mean).powi(2)).sum::<f32>() / rows as f32;
            let sd = var.sqrt().max(1e-10);
            for r in 0..rows {
                w[r * frames + c] = (w[r * frames + c] - mean) / sd;
            }
        }
        // Median-filtered along time, summed.
        for (r, row) in w.chunks(frames).enumerate() {
            for (c, v) in median_filter(row, MEDIAN_WIDTH).into_iter().enumerate() {
                matrix[r * frames + c] += v;
            }
        }
    }
    if heads == 0 {
        return Vec::new();
    }
    // The rows timed (without the prompt and the last token), negated.
    let n = rows - 1 - skip;
    let cost: Vec<f32> = matrix[skip * frames..(rows - 1) * frames].iter().map(|v| -v / heads as f32).collect();
    let path = dtw(&cost, n, frames);
    let mut starts = vec![frames; n];
    let mut seen = vec![false; n];
    for (r, c) in path {
        if !seen[r] {
            seen[r] = true;
            starts[r] = c;
        }
    }
    starts
}
