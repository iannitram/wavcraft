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

//! Grouping aligned token pieces into timed words and merging punctuation.

use super::FRAMES_PER_SECOND;

/// Marks that join the word after them.
const PREPENDED: &str = "\"'“¿([{-";
/// Marks that join the word before them.
const APPENDED: &str = "\"'.。,，!！?？:：”)]}、";

/// A word heard: seconds from the start of the audio.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    /// As the model wrote it (with its leading space, if any).
    pub text: String,
    /// How sure the model was of its tokens (their mean probability).
    pub probability: f32,
}

/// Words from the text tokens' pieces (`pieces[i]`: the bytes of token
/// `i`), their start frames (`starts`, one more than tokens: the last is
/// where the last token ends) and probabilities, `spaced`: words are
/// split at spaces (else at every character, for languages without
/// them). Times are seconds from `offset`.
pub fn words(pieces: &[Vec<u8>], starts: &[usize], probabilities: &[f32], spaced: bool, offset: f64) -> Vec<Word> {
    let n = pieces.len();
    if n == 0 || starts.len() < n + 1 {
        return Vec::new();
    }
    // Pieces into whole characters (a character may span tokens).
    let mut subwords: Vec<(String, std::ops::Range<usize>)> = Vec::new();
    let mut bytes: Vec<u8> = Vec::new();
    let mut from = 0;
    for (i, p) in pieces.iter().enumerate() {
        bytes.extend_from_slice(p);
        let done = match std::str::from_utf8(&bytes) {
            Ok(_) => true,
            // Never more than a character's worth waiting.
            Err(e) => e.error_len().is_some() || bytes.len() > 8,
        };
        if done || i + 1 == n {
            subwords.push((String::from_utf8_lossy(&bytes).into_owned(), from..i + 1));
            bytes.clear();
            from = i + 1;
        }
    }
    // Into words: a space, a punctuation mark or (unspaced) any character
    // starts one.
    let mut grouped: Vec<(String, std::ops::Range<usize>)> = Vec::new();
    for (text, range) in subwords {
        let punctuation = !text.trim().is_empty() && text.trim().chars().all(|c| c.is_ascii_punctuation());
        let starts_word = !spaced || text.starts_with(' ') || punctuation || grouped.is_empty();
        match grouped.last_mut() {
            Some((t, r)) if !starts_word => {
                t.push_str(&text);
                r.end = range.end;
            }
            _ => grouped.push((text, range)),
        }
    }
    let secs = |f: usize| offset + f as f64 / FRAMES_PER_SECOND;
    let mut out: Vec<Word> = grouped
        .into_iter()
        .map(|(text, r)| {
            let p = &probabilities[r.start.min(probabilities.len())..r.end.min(probabilities.len())];
            Word {
                start: secs(starts[r.start]),
                end: secs(starts[r.end]),
                text,
                probability: if p.is_empty() { 0.0 } else { p.iter().sum::<f32>() / p.len() as f32 },
            }
        })
        .collect();
    merge_punctuation(&mut out);
    out.retain(|w| !w.text.trim().is_empty());
    out
}

/// Opening marks join the word after them, closing marks the one before
/// (the reference's `merge_punctuations`).
fn merge_punctuation(words: &mut [Word]) {
    if words.len() < 2 {
        return;
    }
    // Opening marks, from the back.
    let mut j = words.len() - 1;
    for i in (0..words.len() - 1).rev() {
        let w = &words[i];
        if w.text.starts_with(' ') && is_one_of(w.text.trim(), PREPENDED) {
            let (head, tail) = words.split_at_mut(j);
            let (prev, next) = (&mut head[i], &mut tail[0]);
            next.text = format!("{}{}", prev.text, next.text);
            next.start = next.start.min(prev.start);
            prev.text.clear();
        } else {
            j = i;
        }
    }
    // Closing marks, from the front.
    let mut i = 0;
    for j in 1..words.len() {
        let (head, tail) = words.split_at_mut(j);
        let (prev, next) = (&mut head[i], &mut tail[0]);
        if !prev.text.ends_with(' ') && is_one_of(&next.text, APPENDED) {
            prev.text.push_str(&next.text);
            prev.end = prev.end.max(next.end);
            next.text.clear();
        } else {
            i = j;
        }
    }
}

/// Is `text` one of the marks in `set` (each a single character)?
fn is_one_of(text: &str, set: &str) -> bool {
    let mut chars = text.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if set.contains(c))
}
