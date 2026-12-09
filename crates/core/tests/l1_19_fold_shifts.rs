use wavcraft_core::markers::Shift;
use wavcraft_core::transcript::{Transcript, Word, fold_shifts};

fn w(text: &str, start: u64, end: u64) -> Word {
    Word { text: text.to_string(), start, end }
}

fn t(words: Vec<Word>) -> Transcript {
    Transcript::new(48_000, words)
}

#[test]
fn no_shifts_leave_the_transcript_unchanged() {
    let transcript = t(vec![w("a", 0, 10), w("b", 20, 30)]);
    assert_eq!(fold_shifts(&transcript, &[]), transcript);
}

#[test]
fn a_none_shift_changes_nothing() {
    let transcript = t(vec![w("a", 0, 10)]);
    assert_eq!(fold_shifts(&transcript, &[Shift::None]), transcript);
}

#[test]
fn an_insert_then_a_delete_folds_in_order() {
    let transcript = t(vec![w("a", 0, 10), w("b", 20, 30)]);
    let out = fold_shifts(&transcript, &[Shift::Insert { at: 0, len: 5 }, Shift::Delete(5..15)]);
    assert_eq!(out, t(vec![w("b", 15, 25)]));
}

#[test]
fn the_order_of_shifts_matters() {
    let transcript = t(vec![w("a", 0, 10), w("b", 20, 30)]);
    let out = fold_shifts(&transcript, &[Shift::Delete(0..10), Shift::Insert { at: 0, len: 5 }]);
    assert_eq!(out, t(vec![w("b", 15, 25)]));
}
