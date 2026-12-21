//! L2.6 transcript lane test cases.

use super::*;

#[test]
fn the_lane_reply_has_width_boxes_and_first() {
    let scratch = Scratch::new("first");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &one_word()).expect("write the sidecar");
    let mut app = window(&scratch);
    open(&mut app, &wav);
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");

    let (width, boxes, first) = lane(&mut app);
    assert!(width > 0, "the lane width is a positive number of pixels");
    assert_eq!(boxes, 1, "one word overlaps the view; width={width}, first={first:?}");
    let (x0, x1) = first.expect("boxes=1 carries first=<x0>-<x1>");
    // The word 48000..72000 covers half to three quarters of the view 0..96000.
    assert!((i64::from(x0) - i64::from(width / 2)).abs() <= 1, "x0 {x0} is half the width {width}");
    assert!((i64::from(x1) - i64::from(width * 3 / 4)).abs() <= 1, "x1 {x1} is three quarters of the width {width}");
}

#[test]
fn no_transcript_means_no_boxes() {
    let scratch = Scratch::new("none");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    let mut app = window(&scratch);
    open(&mut app, &wav);
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");

    let reply = ask(&mut app, "TRANSCRIPT lane");
    let (width, boxes, first) =
        lane_reply(&reply).unwrap_or_else(|| panic!("TRANSCRIPT lane answered {reply:?}, not an `OK width=<px> boxes=<n>` line"));
    assert!(width > 0, "the lane width is a positive number of pixels: {reply}");
    assert_eq!(boxes, 0, "a document with no transcript has no boxes: {reply}");
    assert!(first.is_none(), "boxes=0 leaves first= out: {reply}");
    assert!(!reply.contains("first="), "boxes=0 leaves first= out: {reply}");
}

#[test]
fn the_lane_ignores_words_outside_the_view() {
    let scratch = Scratch::new("outside");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &one_word()).expect("write the sidecar");
    let mut app = window(&scratch);
    open(&mut app, &wav);
    // The word is 48000..72000. A view of 0..96000 shows it, so the box below really comes and goes
    // with the view and not with a lane that always answers boxes=0.
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");
    let (_, shown, _) = lane(&mut app);
    assert_eq!(shown, 1, "the word is inside the view 0..96000");
    // A view of 0..40000 shows none of it.
    assert!(ask(&mut app, "NAV 0 40000").starts_with("OK"), "the view is set to frames 0..40000");

    let (width, boxes, first) = lane(&mut app);
    assert!(width > 0, "the lane width is a positive number of pixels");
    assert_eq!(boxes, 0, "a word outside the view gives no box; width={width}");
    assert!(first.is_none(), "boxes=0 leaves first= out; width={width}");
}
