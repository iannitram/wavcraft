//! L2.4 tests for clicking words, empty-space clicks, line wrapping, and word highlighting.

use super::*;

#[test]
fn clicking_a_word_returns_its_index() {
    // The issue's Verify: a pointer click inside the second word's rectangle returns Some(1); a
    // click on empty space returns None. Here that is `current=1` and `current=-` in
    // `TRANSCRIPT state`, the L2.3 observable of the same click.
    let dir = scratch("word");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);

    // Catches: a click on empty space being taken for a word (current would stop being None).
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=-"), "the current word starts out None");
    let empty = empty_point(&app, &output, &names);
    click(&mut app, empty);
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=-"), "a click on empty space returned a word");

    // Catches: the panel drawing the words but not hit-testing them, so a click inside the second
    // word's rectangle leaves the current word as None.
    let bravo = word_rect(&output, right_zone(&app), "Bravo");
    click(&mut app, bravo.center());
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=1"), "a click inside the second word's rectangle did not make it current");

    // Catches: the click storing the word without running the L2.3 logic (the cursor staying put).
    let start = 48_000 + 12_000;
    let state = ask(&mut app, "STATE");
    assert!(state.contains(&format!(" selection={start}-{start} ")), "the click did not put the cursor at the word's start: {state}");
}

#[test]
fn clicking_empty_space_changes_nothing() {
    // Catches: empty space clearing the current word or moving the cursor. The word is made
    // current first through the L2.3 verb, so the panel has something to leave alone.
    let dir = scratch("empty");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    assert_eq!(ask(&mut app, "TRANSCRIPT click 1"), "OK word=1 start=60000 end=66000");
    let output = frame(&mut app, vec![]);
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=1"));
    let empty = empty_point(&app, &output, &names);
    click(&mut app, empty);
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.ends_with(" current=1"), "a click on empty space changed the current word: {state}");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=60000-60000 "), "a click on empty space moved the cursor: {state}");
}

#[test]
fn words_wrap_in_order() {
    // Catches: words drawn out of order, words dropped, or a single line that never wraps. The
    // reading order (top to bottom, then left to right) must be the transcript order, and a
    // sixteen-word transcript is too long for one line of the right dock.
    let dir = scratch("wrap");
    let names = [
        "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima", "Mike", "November", "Oscar",
        "Papa",
    ];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);

    let mut drawn: Vec<(String, Rect)> = names.iter().map(|name| ((*name).to_string(), word_rect(&output, zone, name))).collect();
    drawn.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y).then(a.1.min.x.total_cmp(&b.1.min.x)));
    let order: Vec<&str> = drawn.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(order, names, "the Transcript panel drew the words out of order");

    let mut lines = 1;
    for pair in drawn.windows(2) {
        if (pair[1].1.min.y - pair[0].1.min.y).abs() > 1.0 {
            lines += 1;
        }
    }
    assert!(lines >= 2, "the words did not wrap onto a second line");

    // Catches: hit-testing that only works for the first line. The last word sits on a wrapped
    // line; a click inside it makes it current and puts the cursor at its start (frame 15 * 12 000).
    let last = drawn.last().expect("sixteen words").1;
    click(&mut app, last.center());
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.ends_with(" current=15"), "a click on the last, wrapped word did not make it current: {state}");
    let start = 48_000 + 15 * 12_000;
    let state = ask(&mut app, "STATE");
    assert!(state.contains(&format!(" selection={start}-{start} ")), "a click on the last word did not put the cursor at its start: {state}");
}

#[test]
fn the_current_word_is_highlighted() {
    // Catches: no highlight at all, or every word highlighted. The current word is made current
    // through the L2.3 verb, then exactly it must look different from the other words.
    let dir = scratch("highlight");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    assert_eq!(ask(&mut app, "TRANSCRIPT click 1"), "OK word=1 start=60000 end=66000");
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    // How the current word looks, and how every other word looks: the current one must differ from
    // all the others, and the others must look alike (a rectangle behind it, a colour, a
    // background or a font: the panel chooses).
    let current = word_drawn(&output, zone, "Bravo").look;
    let others: Vec<String> = ["Alfa", "Charlie"].iter().map(|name| word_drawn(&output, zone, name).look).collect();
    assert_ne!(current, others[0], "the current word is not highlighted: it looks like the word before it");
    assert_ne!(current, others[1], "the current word is not highlighted: it looks like the word after it");
    assert_eq!(others[0], others[1], "a word other than the current one is highlighted too");
}
