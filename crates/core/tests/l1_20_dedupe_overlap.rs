use wavcraft_core::transcript::Word;
use wavcraft_core::transcript::windows::dedupe;

fn w(text: &str, start: u64, end: u64) -> Word {
    Word { text: text.to_string(), start, end }
}

#[test]
fn a_word_repeated_at_the_seam_is_kept_once() {
    let first = vec![w("hello", 0, 100)];
    let second = vec![w("hello", 50, 150)];
    assert_eq!(dedupe(&first, &second), vec![w("hello", 0, 100)]);
}

#[test]
fn different_words_at_the_seam_are_both_kept() {
    let first = vec![w("hello", 0, 100)];
    let second = vec![w("world", 50, 150)];
    assert_eq!(dedupe(&first, &second), vec![w("hello", 0, 100), w("world", 50, 150)]);
}

#[test]
fn the_same_word_far_apart_is_not_a_duplicate() {
    let first = vec![w("the", 0, 10)];
    let second = vec![w("the", 200, 210)];
    assert_eq!(dedupe(&first, &second), vec![w("the", 0, 10), w("the", 200, 210)]);
}

#[test]
fn an_empty_first_keeps_the_second() {
    let second = vec![w("a", 0, 10), w("b", 20, 30)];
    assert_eq!(dedupe(&[], &second), second);
}

#[test]
fn an_empty_second_keeps_the_first() {
    let first = vec![w("a", 0, 10), w("b", 20, 30)];
    assert_eq!(dedupe(&first, &[]), first);
}
