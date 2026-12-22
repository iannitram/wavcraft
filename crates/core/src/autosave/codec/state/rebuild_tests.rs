//! A journal whose transcripts do not all fit gives up the oldest, never the current one.

use std::sync::Arc;

use super::super::transcript::changed;
use super::*;
use crate::store::{Store, StoreOptions};

#[test]
fn over_budget_the_cursor_and_the_newest_transcripts_are_kept() {
    let dir = std::env::temp_dir().join(format!("wavcraft-rebuild-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::create_session(Some(&dir), StoreOptions::default()).unwrap();
    let source = crate::doc::SourceFormat::synthetic(8_000, 1);
    let empty = DocState::new(store, vec![crate::doc::Channel::new()], 8_000, source).unwrap();
    // Six steps, each changing the first word of a ten-word transcript.
    let all: Vec<Arc<Transcript>> = (0..6)
        .map(|k| {
            let word = |i: u64| Word { text: format!("w{}", if i == 0 { k } else { i }), start: i * 20, end: i * 20 + 10 };
            Arc::new(Transcript::new(48_000, (0..10).map(word).collect()))
        })
        .collect();
    let records: Vec<(usize, String)> = (0..6usize).map(|i| (i, changed(i.checked_sub(1).map(|b| &all[b]), Some(&all[i])).unwrap())).collect();
    let room = size(&all[0].words) * 3;
    for (cursor, kept) in [(5, [3, 4, 5]), (1, [1, 4, 5])] {
        let mut steps: Vec<(String, DocState)> = (0..6).map(|_| (String::new(), empty.clone())).collect();
        let lost = apply(&mut steps, &records, cursor, room);
        for (i, (_, state)) in steps.iter().enumerate() {
            assert_eq!(state.transcript(), kept.contains(&i).then_some(&all[i]), "step {i}, cursor {cursor}");
        }
        assert_eq!(lost, Some("the transcript of some undo steps"));
    }
    drop(empty);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_journal_that_would_take_too_long_is_refused() {
    let mut work = MAX_WORK;
    let mut now = None;
    assert!(step(&mut now, "48000 0 0 0\n0 10 a\n", &mut work).is_err());
    assert!(now.is_none());
}

#[test]
fn a_record_replaced_on_its_own_step_is_never_made() {
    let dir = std::env::temp_dir().join(format!("wavcraft-rebuild-replaced-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::create_session(Some(&dir), StoreOptions::default()).unwrap();
    let source = crate::doc::SourceFormat::synthetic(8_000, 1);
    let empty = DocState::new(store, vec![crate::doc::Channel::new()], 8_000, source).unwrap();
    // The first would fail its check (it ends before it starts), if it were made.
    let records = [(0, "48000 0 0 0\n10 5 a\n".to_string()), (0, "48000 0 0 0\n0 5 b\n".to_string())];
    let mut steps = vec![(String::new(), empty.clone())];
    assert_eq!(apply(&mut steps, &records, 0, MAX_REBUILT_BYTES), None);
    assert_eq!(steps[0].1.transcript().unwrap().words[0].text, "b");
    drop((empty, steps));
    let _ = std::fs::remove_dir_all(&dir);
}
