use super::detect::collapse;
use super::*;
use crate::transcript::{Transcript, Word};

fn word(text: &str, start: u64, end: u64) -> Word {
    Word { text: text.to_string(), start, end }
}

fn transcript(texts: &[&str]) -> Transcript {
    let words = texts.iter().enumerate().map(|(i, t)| Word { text: (*t).to_string(), start: i as u64 * 10, end: i as u64 * 10 + 5 }).collect();
    Transcript::new(48_000, words)
}

#[test]
fn finds_fillers_through_case_and_punctuation() {
    let t = transcript(&["Um,", "the", "UH.", "umbrella", "uh"]);
    assert_eq!(fillers(&t, &DEFAULT_FILLERS), vec![0, 2, 4]);
}

#[test]
fn stretched_fillers_match_their_short_form() {
    let t = transcript(&["Umm,", "the", "UHHH.", "umbrella", "hmmm"]);
    assert_eq!(fillers(&t, &DEFAULT_FILLERS), vec![0, 2, 4]);
}

#[test]
fn immediate_repeats_are_found_at_the_second_word() {
    let t = transcript(&["the", "the", "best", "best", "part"]);
    assert_eq!(repeats(&t), vec![1, 3]);
}

#[test]
fn repeats_do_not_collapse_stretched_words() {
    let t = transcript(&["well", "wel"]);
    assert!(repeats(&t).is_empty());
}

#[test]
fn collapsing_leaves_um_and_a_one_letter_word_alone() {
    assert_eq!(collapse("um"), "um");
    assert_eq!(collapse("a"), "a");
    assert_eq!(collapse("uhhh"), "uh");
}

#[test]
fn default_list_is_the_eight_fillers() {
    let t = transcript(&["um", "uh", "er", "erm", "ah", "hm", "hmm", "mm", "hum", "ok"]);
    assert_eq!(fillers(&t, &DEFAULT_FILLERS), vec![0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn a_custom_list_is_used_as_given() {
    let t = transcript(&["like", "um", "Like."]);
    assert_eq!(fillers(&t, &["LIKE"]), vec![0, 2]);
}

#[test]
fn punctuation_only_words_are_not_fillers() {
    let t = transcript(&["...", "--", ""]);
    assert!(fillers(&t, &DEFAULT_FILLERS).is_empty());
}

#[test]
fn a_1_6_s_gap_is_a_pause_a_1_4_s_gap_is_not() {
    // 48 kHz: 1.6 s is 76,800 frames, 1.4 s is 67,200 frames; the default is 72,000.
    let min = default_pause_frames(48_000);
    assert_eq!(min, 72_000);
    let long = Transcript::new(48_000, vec![word("a", 0, 48_000), word("b", 48_000 + 76_800, 120_000 + 76_800)]);
    assert_eq!(pauses(&long, min), vec![48_000..124_800]);
    let short = Transcript::new(48_000, vec![word("a", 0, 48_000), word("b", 48_000 + 67_200, 120_000 + 67_200)]);
    assert!(pauses(&short, min).is_empty());
}

#[test]
fn pauses_are_found_between_words_only() {
    let t =
        Transcript::new(48_000, vec![word("a", 0, 10_000), word("b", 100_000, 110_000), word("c", 110_000, 120_000), word("d", 200_000, 210_000)]);
    assert_eq!(pauses(&t, 1), vec![10_000..100_000, 120_000..200_000]);
    assert_eq!(pauses(&t, 90_000), vec![10_000..100_000]);
    assert!(pauses(&Transcript::new(48_000, Vec::new()), 1).is_empty());
}

#[test]
fn a_zero_gap_is_never_a_pause() {
    let t = Transcript::new(48_000, vec![word("a", 0, 10_000), word("b", 10_000, 20_000)]);
    assert!(pauses(&t, 0).is_empty());
}

#[test]
fn shortening_a_2_s_pause_to_half_a_second() {
    // 2 s is 96,000 frames; keeping 0.5 s (24,000) leaves 12,000 at each end.
    assert_eq!(shorten_cut(100_000..196_000, 24_000), 112_000..184_000);
}

#[test]
fn shortening_keeps_the_given_frames_even_when_odd() {
    let cut = shorten_cut(100..110, 3);
    assert_eq!(cut, 101..108);
    assert_eq!(10 - (cut.end - cut.start), 3);
}

#[test]
fn a_pause_no_longer_than_the_keep_is_not_cut() {
    assert_eq!(shorten_cut(100..110, 10), 100..100);
    assert_eq!(shorten_cut(100..110, 50), 100..100);
}
