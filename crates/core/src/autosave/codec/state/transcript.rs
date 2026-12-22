//! The transcript as a journal record, written as the change from the step before: a header
//! `<rate> <head> <tail> <shift>`, then `<start> <end> <text>` for each new word. The new list is
//! the first `head` old words, the new ones, then the last `tail` old words moved by `shift`
//! frames (what deleting audio does), so an edit of a long file costs a few lines. An empty
//! record is "no transcript".

use std::fmt::Write as _;
use std::sync::Arc;

use super::super::format::esc;
use crate::transcript::{Transcript, Word};

/// Whether `b` is `a` moved by `shift` frames (compared in place: this runs for every step).
fn is_moved(a: &Word, b: &Word, shift: i64) -> bool {
    a.start.checked_add_signed(shift) == Some(b.start) && a.end.checked_add_signed(shift) == Some(b.end) && a.text == b.text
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
    let tail = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| is_moved(a, b, shift)).count();
    let mut o = format!("{} {head} {tail} {shift}\n", now.sample_rate);
    for w in &new[head..new.len() - tail] {
        let _ = writeln!(o, "{} {} {}", w.start, w.end, esc(&w.text));
    }
    Some(o)
}

