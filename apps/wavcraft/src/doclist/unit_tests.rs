use super::*;

/// A list of `n` documents named 0..n, current = the last (as after opening them in turn),
/// with the window's own slot returned alongside.
fn opened(n: u32) -> (DocList<u32>, u32) {
    let mut l = DocList::new();
    let mut cur = None;
    for k in 0..n {
        l.add(cur.take());
        cur = Some(k);
    }
    (l, cur.unwrap_or(u32::MAX))
}

#[test]
fn opening_adds_at_the_end_and_becomes_current() {
    let (l, cur) = opened(3);
    assert_eq!((l.len(true), l.current(), cur), (3, 2, 2));
    assert_eq!(l.parked(), &[0, 1]);
    assert_eq!(l.locate(2), Where::Current);
    assert_eq!(l.locate(0), Where::Parked(0));
}

#[test]
fn switching_swaps_and_keeps_the_order() {
    let (mut l, cur) = opened(3);
    assert_eq!(l.switch(0, cur), Ok(0));
    assert_eq!(l.current(), 0);
    assert_eq!(l.parked(), &[1, 2]);
    assert_eq!(l.locate(1), Where::Parked(0));
    // The window now holds document 0; switching to 1 parks it again.
    assert_eq!(l.switch(1, 0), Ok(1));
    assert_eq!((l.current(), l.parked()), (1, &[0, 2][..]));
    let cur = 1;
    // A bad index changes nothing and gives the current document back.
    assert_eq!(l.switch(3, cur), Err(1));
    assert_eq!((l.current(), l.parked()), (1, &[0, 2][..]));
}

#[test]
fn closing_picks_the_next_then_the_last() {
    let (mut l, cur) = opened(3);
    assert_eq!(l.switch(1, cur), Ok(1));
    // Close doc 1 of [0,1,2]: doc 2 takes its place.
    assert_eq!(l.close_current(), Some(2));
    assert_eq!((l.current(), l.parked()), (1, &[0][..]));
    // Close the last: the one before it.
    assert_eq!(l.close_current(), Some(0));
    assert_eq!((l.current(), l.parked().len()), (0, 0));
    assert_eq!(l.close_current(), None);
    assert_eq!(l.len(false), 0);
}

#[test]
fn adding_after_a_switch_goes_to_the_end() {
    let (mut l, cur) = opened(3);
    assert_eq!(l.switch(0, cur), Ok(0));
    l.add(Some(0));
    assert_eq!((l.current(), l.parked()), (3, &[0, 1, 2][..]));
}
