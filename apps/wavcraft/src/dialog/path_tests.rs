//! The middle of a long text left out.

use super::shortened;

#[test]
fn the_start_and_the_end_stay() {
    let fits = |t: &str| t.chars().count() <= 10;
    assert_eq!(shortened("short", fits), "short");
    let cut = shortened("abcdefghijklmnopqrstuvwxyz", fits);
    assert_eq!(cut.chars().count(), 10);
    assert!(cut.starts_with("abc") && cut.ends_with("uvwxyz") && cut.contains('…'), "{cut}");
    // Nothing fits: the mark alone, and no panic.
    assert_eq!(shortened("abc", |_| false), "…");
}
