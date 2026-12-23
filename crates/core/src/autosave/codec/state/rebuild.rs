//! The transcripts of a journal's steps, rebuilt from its change records within a memory budget.
//! A first pass measures the transcript each record makes; a second keeps the one at the cursor,
//! then the newest others that fit, so the oldest are the ones given up.

use std::sync::Arc;

use super::super::format::unesc;
use crate::doc::DocState;
use crate::transcript::{Transcript, Word};

/// The most memory the transcripts kept from one journal may take: copying is cheap to write
/// down, so the journal's own size does not bound it.
pub(super) const MAX_REBUILT_BYTES: usize = 1 << 30;
/// The most words one pass may move or add, against a journal made to stall the recovery
/// (a real history that long would not fit in memory while it was being edited).
const MAX_WORK: usize = 1 << 31;

/// The transcript after the records so far, changed in place from one record to the next.
struct Rolling {
    rate: u32,
    words: Vec<Word>,
    bytes: usize,
}

/// The memory `words` take: the structs and their text.
fn size(words: &[Word]) -> usize {
    words.iter().map(|w| size_of::<Word>() + w.text.len()).sum()
}

/// The next word of a `split(' ')` as a number.
fn num<T: std::str::FromStr>(t: &mut std::str::Split<'_, char>) -> Result<T, String> {
    t.next().and_then(|x| x.parse().ok()).ok_or_else(|| "a number is wrong".to_string())
}

/// Apply one record. On an error `now` is left with none, until a record that copies nothing.
fn step(now: &mut Option<Rolling>, data: &str, work: &mut usize) -> Result<(), String> {
    let before = now.take();
    if data.is_empty() {
        return Ok(());
    }
    let mut old = before.unwrap_or(Rolling { rate: 0, words: Vec::new(), bytes: 0 });
    let mut lines = data.lines();
    let mut t = lines.next().unwrap_or("").split(' ');
    let (rate, head, tail, shift): (u32, usize, usize, i64) = (num(&mut t)?, num(&mut t)?, num(&mut t)?, num(&mut t)?);
    if head.checked_add(tail).is_none_or(|n| n > old.words.len()) {
        return Err("it copies words that are not there".to_string());
    }
    let mut new = Vec::new();
    for line in lines {
        let mut t = line.split(' ');
        let (start, end) = (num(&mut t)?, num(&mut t)?);
        new.push(Word { text: unesc(t.next().ok_or("a line is too short")?)?, start, end });
    }
    let (added, after) = (new.len(), head + new.len());
    *work = work.saturating_add(added + tail);
    if *work > MAX_WORK {
        return Err("the journal's transcripts take too long to rebuild".to_string());
    }
    old.bytes += size(&new);
    let end = old.words.len() - tail;
    old.bytes -= old.words.splice(head..end, new).map(|w| size_of::<Word>() + w.text.len()).sum::<usize>();
    if shift != 0 {
        for w in &mut old.words[after..] {
            let moved = w.start.checked_add_signed(shift).zip(w.end.checked_add_signed(shift));
            (w.start, w.end) = moved.ok_or("a word moves out of range")?;
        }
    }
    old.rate = rate;
    *now = Some(old);
    Ok(())
}

/// The transcript `now` as a state holds it, checked.
fn made(now: &Rolling) -> Result<Arc<Transcript>, String> {
    let t = Transcript::new(now.rate, now.words.clone());
    t.check().map_err(|e| e.to_string())?;
    Ok(Arc::new(t))
}

/// Which records' transcripts to keep, by their sizes: the one at `at` whatever its size, then
/// the newest others while they fit `budget`.
fn choose(sizes: &[usize], at: Option<usize>, budget: usize) -> Vec<bool> {
    let mut keep = vec![false; sizes.len()];
    let mut used = 0usize;
    if let Some(i) = at {
        keep[i] = true;
        used = sizes[i];
    }
    for i in (0..sizes.len()).rev().filter(|i| Some(*i) != at) {
        used = used.saturating_add(sizes[i]);
        keep[i] = used <= budget;
    }
    keep
}

/// Give each of `steps` its transcript from `records` (step index and data, in step order).
/// Returns what was lost, if anything.
pub(super) fn apply(steps: &mut [(String, DocState)], records: &[(usize, String)], cursor: usize, budget: usize) -> Option<&'static str> {
    let at = records.iter().rposition(|(i, _)| *i <= cursor);
    let (mut now, mut work, mut bad) = (None, 0, Vec::new());
    let mut sizes = Vec::with_capacity(records.len());
    for (k, (i, data)) in records.iter().enumerate() {
        let read = step(&mut now, data, &mut work);
        if let Err(why) = &read {
            log::warn!(target: "wavcraft", "recovery: a transcript record was skipped: {why}");
        }
        bad.push(read.is_err());
        // A record that another replaces on the same step is never held.
        let replaced = records.get(k + 1).is_some_and(|r| r.0 == *i);
        sizes.push(now.as_ref().filter(|_| !replaced).map_or(0, |r: &Rolling| r.bytes));
    }
    let keep = choose(&sizes, at, budget);
    let (mut now, mut work, mut next, mut current) = (None, 0, 0, None);
    for (i, (_, state)) in steps.iter_mut().enumerate() {
        while let Some((_, data)) = records.get(next).filter(|r| r.0 == i) {
            // Errors were noted by the first pass.
            let _ = step(&mut now, data, &mut work);
            current = None;
            // Not one that another replaces on the same step: making it would only cost time.
            let replaced = records.get(next + 1).is_some_and(|r| r.0 == i);
            if let Some(r) = now.as_ref().filter(|_| keep[next] && !replaced) {
                match made(r) {
                    Ok(t) => current = Some(t),
                    Err(why) => {
                        log::warn!(target: "wavcraft", "recovery: a transcript was skipped: {why}");
                        bad[next] = true;
                    }
                }
            }
            next += 1;
        }
        if current.is_some() {
            *state = state.with_transcript(current.clone());
        }
    }
    let missing = |i: usize| bad[i] || (sizes[i] > 0 && !keep[i]);
    if at.is_some_and(missing) { Some("the transcript") } else { (0..records.len()).any(missing).then_some("the transcript of some undo steps") }
}

#[cfg(test)]
#[path = "rebuild_tests.rs"]
mod tests;
