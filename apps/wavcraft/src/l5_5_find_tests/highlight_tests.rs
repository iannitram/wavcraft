//! Match highlighting and Ctrl+F search-box focus tests for the Transcript panel.

use super::panel_queries::{Drawn, drawn_as, frame, right_zone};
use super::*;

#[test]
fn matches_are_highlighted_in_the_panel() {
    // The issue's What: matches highlighted. Ctrl+F opens the search, `TRANSCRIPT find the`
    // runs the search, and in the panel every drawn "the" must look different from the words
    // that do not match, which must look alike.
    //
    // Catches: no highlight at all, only some matches highlighted, and every word highlighted.
    let dir = scratch("highlight");
    let mut app = opened(&dir);
    let open = ask(&mut app, "KEY Ctrl+F");
    assert!(open.starts_with("OK command=transcript.find "), "KEY Ctrl+F refused: {open}");
    let found = ask(&mut app, "TRANSCRIPT find the");
    assert!(has_token(&found, "matches=3"), "TRANSCRIPT find the did not report the three matches: {found}");

    let _ = frame(&mut app, vec![]);
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    let thes = drawn_as(&output, zone, "the");
    let cat = drawn_as(&output, zone, "cat");
    let dog = drawn_as(&output, zone, "dog");
    assert_eq!(cat.len(), 1, "the panel should draw the word \"cat\" once, found {}", cat.len());
    assert_eq!(dog.len(), 1, "the panel should draw the word \"dog\" once, found {}", dog.len());
    assert_eq!(cat[0].look, dog[0].look, "a word that does not match is highlighted too");

    // The query is also drawn in the search box, which has the keyboard focus (see
    // `ctrl_f_opens_the_search_box`): leave out what is drawn inside the focused widget. The
    // three match words remain, and every one must look unlike the words that do not match.
    let focused = app.ctx.memory(|m| m.focused()).and_then(|id| app.ctx.read_response(id)).map(|r| r.rect);
    let words: Vec<&Drawn> = thes.iter().filter(|w| !focused.is_some_and(|f| f.intersects(w.rect))).collect();
    assert_eq!(words.len(), 3, "the panel should draw the three matching words once each, found {}", words.len());
    let plain = words.iter().filter(|w| w.look == cat[0].look).count();
    assert_eq!(plain, 0, "{plain} of the three matches look like the words that do not match: not highlighted");
}

#[test]
fn ctrl_f_opens_the_search_box() {
    // The issue's What: a search box opened by Ctrl+F. The control channel's key press runs the
    // chord's command as the key would: `KEY Ctrl+F` runs `transcript.find` (today it answers
    // `ERR Find in Transcript is not available now`), and the next frames draw a search box that
    // has the keyboard focus, so the query can be typed at once.
    //
    // Catches: Ctrl+F not wired (the action refused), and an action that opens nothing.
    let dir = scratch("open");
    let mut app = opened(&dir);
    let _ = frame(&mut app, vec![]);
    assert!(!app.ctx.text_edit_focused(), "no text box has the focus before Ctrl+F");
    let answer = ask(&mut app, "KEY Ctrl+F");
    assert!(answer.starts_with("OK command=transcript.find "), "KEY Ctrl+F refused: {answer}");
    let _ = frame(&mut app, vec![]);
    let _ = frame(&mut app, vec![]);
    assert!(app.ctx.text_edit_focused(), "after Ctrl+F no search box has the keyboard focus");
}
