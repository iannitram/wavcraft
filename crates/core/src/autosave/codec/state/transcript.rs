//! The transcript as a journal record, written as the change from the step before: a header
//! `<rate> <head> <tail> <shift>`, then `<start> <end> <text>` for each new word. The new list is
//! the first `head` old words, the new ones, then the last `tail` old words moved by `shift`
//! frames (what deleting audio does), so an edit of a long file costs a few lines. An empty
//! record is "no transcript".

use std::fmt::Write as _;
use std::sync::Arc;

use super::super::format::{esc, unesc};
use crate::doc::DocState;
use crate::transcript::{Transcript, Word};

/// The most memory the words rebuilt from one journal may take: copying is cheap to write down,
/// so the journal's own size does not bound it.
const MAX_REBUILT_BYTES: usize = 1 << 30;

fn moved(w: &Word, shift: i64) -> Option<Word> {
    Some(Word { text: w.text.clone(), start: w.start.checked_add_signed(shift)?, end: w.end.checked_add_signed(shift)? })
}

/// The record for `now`, unless it is the transcript of the step before.
pub(super) fn changed(before: Option<&Arc<Transcript>>, now: Option<&Arc<Transcript>>) -> Option<String> {
    let same = match (before, now) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
        (a, b) => a.is_none() && b.is_none(),
    };
    if same {
        return None;
    }
    let Some(now) = now else { return Some(String::new()) };
    let (old, new) = (before.map_or(&[][..], |t| &t.words), &now.words[..]);
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let shift = old.last().zip(new.last()).and_then(|(a, b)| i64::try_from(i128::from(b.start) - i128::from(a.start)).ok()).unwrap_or(0);
    let room = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| moved(a, shift).as_ref() == Some(*b)).count();
    let mut o = format!("{} {head} {tail} {shift}\n", now.sample_rate);
    for w in &new[head..new.len() - tail] {
        let _ = writeln!(o, "{} {} {}", w.start, w.end, esc(&w.text));
    }
    Some(o)
}

/// The next word of a `split(' ')` as a number.
fn num<T: std::str::FromStr>(t: &mut std::str::Split<'_, char>) -> Result<T, String> {
    t.next().and_then(|x| x.parse().ok()).ok_or_else(|| "a number is wrong".to_string())
}

/// The transcript in force while the steps are walked.
#[derive(Default)]
pub(super) struct Restore {
    now: Option<Arc<Transcript>>,
    rebuilt: usize,
}

impl Restore {
    /// Apply a record to the transcript before it. On an error there is none from here on, until
    /// a record that copies nothing.
    pub(super) fn read(&mut self, data: &str) -> Result<(), String> {
        let before = self.now.take();
        if data.is_empty() {
            return Ok(());
        }
        let old = before.as_ref().map_or(&[][..], |t| &t.words);
        let mut lines = data.lines();
        let mut t = lines.next().unwrap_or("").split(' ');
        let (rate, head, tail, shift): (u32, usize, usize, i64) = (num(&mut t)?, num(&mut t)?, num(&mut t)?, num(&mut t)?);
        if head.checked_add(tail).is_none_or(|n| n > old.len()) {
            return Err("it copies words that are not there".to_string());
        }
        let copied = old[..head].iter().chain(&old[old.len() - tail..]);
        self.rebuilt += copied.map(|w| size_of::<Word>() + w.text.len()).sum::<usize>();
        if self.rebuilt > MAX_REBUILT_BYTES {
            return Err("the journal's transcripts are too large".to_string());
        }
        let mut words = old[..head].to_vec();
        for line in lines {
            let mut t = line.split(' ');
            let (start, end) = (num(&mut t)?, num(&mut t)?);
            words.push(Word { text: unesc(t.next().ok_or("a line is too short")?)?, start, end });
        }
        for w in &old[old.len() - tail..] {
            words.push(moved(w, shift).ok_or("a word moves out of range")?);
        }
        let next = Transcript::new(rate, words);
        next.check().map_err(|e| e.to_string())?;
        self.now = Some(Arc::new(next));
        Ok(())
    }

    /// Give `state` the transcript in force.
    pub(super) fn put(&self, state: &mut DocState) {
        if self.now.is_some() {
            *state = state.with_transcript(self.now.clone());
        }
    }
}
