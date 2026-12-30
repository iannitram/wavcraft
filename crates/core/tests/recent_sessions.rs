//! Roadmap C080: the recent sessions list (newest first, capped, deduped, prunable, JSON).

#[path = "recent_sessions/prune_and_json.rs"]
mod prune_and_json;

use wavcraft_core::recent_sessions::{DEFAULT_MAX_RECENT_SESSIONS, RecentSessions, normalise_path};

/// Builds a `RecentSessions` list capped at `max` with entries promoted in order.
fn list(max: usize, newest_last: &[&str]) -> RecentSessions {
    let mut r = RecentSessions::with_max(max);
    for p in newest_last {
        assert!(r.promote(p));
    }
    r
}

/// Returns the stored paths as borrowed string slices for assertions.
fn strs(r: &RecentSessions) -> Vec<&str> {
    r.paths().iter().map(String::as_str).collect()
}

#[test]
fn normalise_turns_backslashes_into_slashes_and_drops_trailing_ones() {
    assert_eq!(normalise_path("C:\\m\\a.wcsession"), "C:/m/a.wcsession");
    assert_eq!(normalise_path("C:/m/a/"), "C:/m/a");
    assert_eq!(normalise_path("a//"), "a");
    assert_eq!(normalise_path("C:\\m\\a\\"), "C:/m/a");
}

#[test]
fn normalise_keeps_a_lone_root_trims_and_keeps_case() {
    assert_eq!(normalise_path("/"), "/");
    assert_eq!(normalise_path("//"), "/");
    assert_eq!(normalise_path("  /x/Y  "), "/x/Y");
    assert_eq!(normalise_path(""), "");
}

#[test]
fn a_new_list_is_empty_with_the_default_maximum_of_ten() {
    let r = RecentSessions::new();
    assert!(r.paths().is_empty());
    assert_eq!(r.max(), 10);
    assert_eq!(DEFAULT_MAX_RECENT_SESSIONS, 10);
    assert_eq!(RecentSessions::default(), r);
    assert_eq!(RecentSessions::with_max(4).max(), 4);
}

#[test]
fn promote_puts_the_newest_first() {
    let mut r = RecentSessions::new();
    assert!(r.promote("a.wcsession"));
    assert!(r.promote("b.wcsession"));
    assert_eq!(strs(&r), ["b.wcsession", "a.wcsession"]);
}

#[test]
fn promoting_a_listed_session_moves_it_to_the_front_once() {
    let mut r = list(10, &["a", "b", "c"]);
    assert_eq!(strs(&r), ["c", "b", "a"]);
    assert!(r.promote("a"));
    assert_eq!(strs(&r), ["a", "c", "b"]);
    assert!(r.promote("a"));
    assert_eq!(strs(&r), ["a", "c", "b"]);
}

#[test]
fn slash_and_backslash_and_a_trailing_slash_are_one_entry_and_the_newest_text_is_kept() {
    let mut r = RecentSessions::new();
    assert!(r.promote("C:\\music\\a.wcsession"));
    assert!(r.promote("C:/music/a.wcsession"));
    assert_eq!(strs(&r), ["C:/music/a.wcsession"]);
    assert!(r.promote("C:/music/a.wcsession/"));
    assert_eq!(strs(&r), ["C:/music/a.wcsession/"]);
}

#[test]
fn paths_that_differ_only_in_case_are_two_entries() {
    let r = list(10, &["C:/m/a.wcsession", "C:/m/A.wcsession"]);
    assert_eq!(strs(&r), ["C:/m/A.wcsession", "C:/m/a.wcsession"]);
}

#[test]
fn a_path_is_stored_trimmed_and_matches_its_trimmed_twin() {
    let mut r = RecentSessions::new();
    assert!(r.promote("  a  "));
    assert_eq!(strs(&r), ["a"]);
    assert!(r.promote("b"));
    assert!(r.promote("a"));
    assert_eq!(strs(&r), ["a", "b"]);
}

#[test]
fn blank_paths_and_paths_with_a_line_break_are_not_listed() {
    let mut r = list(10, &["a", "b"]);
    for bad in ["", "   ", "\t", "x\ny", "x\ry", "x\r\ny"] {
        assert!(!r.promote(bad), "{bad:?}");
    }
    assert_eq!(strs(&r), ["b", "a"]);
}

#[test]
fn the_list_is_capped_at_the_maximum_one_below_at_and_one_past() {
    let mut r = RecentSessions::with_max(3);
    r.promote("1");
    r.promote("2");
    assert_eq!(strs(&r), ["2", "1"]);
    r.promote("3");
    assert_eq!(strs(&r), ["3", "2", "1"]);
    r.promote("4");
    assert_eq!(strs(&r), ["4", "3", "2"]);
    r.promote("5");
    assert_eq!(strs(&r), ["5", "4", "3"]);
}

#[test]
fn promoting_a_listed_session_in_a_full_list_drops_nothing() {
    let mut r = list(3, &["a", "b", "c"]);
    assert!(r.promote("a"));
    assert_eq!(strs(&r), ["a", "c", "b"]);
    assert!(r.promote("b"));
    assert_eq!(strs(&r), ["b", "a", "c"]);
}

#[test]
fn a_maximum_of_one_keeps_only_the_newest_and_zero_keeps_none() {
    let mut one = RecentSessions::with_max(1);
    assert!(one.promote("a"));
    assert!(one.promote("b"));
    assert_eq!(strs(&one), ["b"]);
    let mut zero = RecentSessions::with_max(0);
    assert!(!zero.promote("a"));
    assert!(zero.paths().is_empty());
    assert_eq!(zero.to_json(), "[]");
}
