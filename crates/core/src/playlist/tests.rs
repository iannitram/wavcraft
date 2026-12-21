//! Unit tests for playlist ordering, loop clamping, and marker range resolution.

use super::*;

/// Builds a fixture marker set containing three ranges and one point marker.
fn markers() -> (Markers, Vec<u64>) {
    let mut m = Markers::new();
    for (name, r) in [("a", 100..200), ("b", 300..450), ("p", 500..500), ("c", 600..700)] {
        m = m.with_added(r, Some(name)).expect("added");
    }
    let ids = m.iter().map(|x| x.id).collect();
    (m, ids)
}

#[test]
fn plays_each_range_in_order_with_its_loops() {
    let (m, id) = markers();
    let mut p = Playlist::new();
    p.add(id[1], 2);
    p.add(id[0], 1);
    p.add(id[3], 3);
    assert_eq!(p.sequence(&m, 10_000), vec![300..450, 300..450, 100..200, 600..700, 600..700, 600..700]);
}

#[test]
fn reordering_changes_the_sequence() {
    let (m, id) = markers();
    let mut p = Playlist::new();
    for i in [0, 1, 3] {
        p.add(id[i], 1);
    }
    assert!(p.move_item(2, 0));
    assert_eq!(p.sequence(&m, 10_000), vec![600..700, 100..200, 300..450]);
    assert!(p.move_item(0, 1));
    assert_eq!(p.sequence(&m, 10_000), vec![100..200, 600..700, 300..450]);
    assert!(!p.move_item(0, 3));
    assert!(!p.move_item(3, 0));
}

#[test]
fn loop_counts_are_clamped_and_settable() {
    let (_, id) = markers();
    let mut p = Playlist::new();
    p.add(id[0], 0);
    assert_eq!(p.items()[0].loops, 1);
    assert!(p.set_loops(0, 5000));
    assert_eq!(p.items()[0].loops, MAX_LOOPS);
    assert!(p.set_loops(0, 4));
    assert_eq!(p.items()[0].loops, 4);
    assert!(!p.set_loops(1, 2));
}

#[test]
fn points_missing_markers_and_empty_clips_play_nothing() {
    let (m, id) = markers();
    let mut p = Playlist::new();
    p.add(id[2], 2); // a point
    p.add(9999, 1); // no such marker
    p.add(id[3], 1);
    assert_eq!(p.sequence(&m, 10_000), vec![600..700]);
    // Past the end of a shortened file the range is clipped, then dropped.
    assert_eq!(p.sequence(&m, 650), vec![600..650]);
    assert!(p.sequence(&m, 600).is_empty());
}

#[test]
fn the_same_marker_may_appear_twice_and_items_can_be_removed() {
    let (m, id) = markers();
    let mut p = Playlist::new();
    p.add(id[0], 1);
    p.add(id[1], 1);
    p.add(id[0], 1);
    assert_eq!(p.sequence(&m, 10_000), vec![100..200, 300..450, 100..200]);
    assert!(p.remove(1));
    assert!(!p.remove(5));
    assert_eq!(p.sequence(&m, 10_000), vec![100..200, 100..200]);
}
