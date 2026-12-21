//! Construction validation and line-encoding tests for `SourceLink`.

use super::{AT, SourceLink, link};
use wavcraft_core::meta::source_link::{MAX_ID_BYTES, MAX_NAME_BYTES, MAX_PATH_BYTES};

#[test]
fn new_keeps_what_it_is_given() {
    let l = link();
    assert_eq!(l.session_path(), "/home/user/Music/Song Mix.wcs");
    assert_eq!(l.session_name(), "Song Mix");
    assert_eq!(l.item_id(), Some("clip-7"));
    assert_eq!(l.created_at(), AT);
    let none = SourceLink::new("/home/user/a.wcs", "A", None, 0).unwrap();
    assert_eq!(none.item_id(), None);
    assert_eq!(none.created_at(), 0);
}

#[test]
fn new_refuses_empty_fields() {
    assert_eq!(SourceLink::new("", "A", None, 0), Err("session_path cannot be empty".to_string()));
    assert_eq!(SourceLink::new("/home/user/a.wcs", "", None, 0), Err("session_name cannot be empty".to_string()));
    assert_eq!(SourceLink::new("/home/user/a.wcs", "A", Some(""), 0), Err("item_id cannot be empty".to_string()));
}

#[test]
fn new_refuses_a_zero_byte() {
    assert_eq!(SourceLink::new("/home/user/a\0.wcs", "A", None, 0), Err("session_path cannot hold a zero byte".to_string()));
    assert_eq!(SourceLink::new("/home/user/a.wcs", "A\0", None, 0), Err("session_name cannot hold a zero byte".to_string()));
    assert_eq!(SourceLink::new("/home/user/a.wcs", "A", Some("\0"), 0), Err("item_id cannot hold a zero byte".to_string()));
}

#[test]
fn path_limit_is_exact() {
    assert_eq!(MAX_PATH_BYTES, 512);
    let at = |n: usize| SourceLink::new(&"a".repeat(n), "A", None, 0);
    assert!(at(MAX_PATH_BYTES - 1).is_ok());
    assert!(at(MAX_PATH_BYTES).is_ok());
    assert_eq!(at(MAX_PATH_BYTES + 1), Err("session_path takes at most 512 bytes".to_string()));
}

#[test]
fn name_limit_is_exact() {
    assert_eq!(MAX_NAME_BYTES, 128);
    let at = |n: usize| SourceLink::new("/home/user/a.wcs", &"n".repeat(n), None, 0);
    assert!(at(MAX_NAME_BYTES - 1).is_ok());
    assert!(at(MAX_NAME_BYTES).is_ok());
    assert_eq!(at(MAX_NAME_BYTES + 1), Err("session_name takes at most 128 bytes".to_string()));
}

#[test]
fn id_limit_is_exact() {
    assert_eq!(MAX_ID_BYTES, 64);
    let at = |n: usize| SourceLink::new("/home/user/a.wcs", "A", Some(&"i".repeat(n)), 0);
    assert!(at(MAX_ID_BYTES - 1).is_ok());
    assert!(at(MAX_ID_BYTES).is_ok());
    assert_eq!(at(MAX_ID_BYTES + 1), Err("item_id takes at most 64 bytes".to_string()));
}

#[test]
fn limits_count_bytes_not_characters() {
    // 256 two-byte characters are 512 bytes; one more byte is too many.
    assert!(SourceLink::new(&"\u{e9}".repeat(256), "A", None, 0).is_ok());
    assert!(SourceLink::new(&format!("{}\u{e9}", "a".repeat(511)), "A", None, 0).is_err());
    assert!(SourceLink::new("/home/user/a.wcs", &"\u{e9}".repeat(64), None, 0).is_ok());
    assert!(SourceLink::new("/home/user/a.wcs", &"\u{e9}".repeat(65), None, 0).is_err());
    assert!(SourceLink::new("/home/user/a.wcs", "A", Some(&"\u{e9}".repeat(32)), 0).is_ok());
    assert!(SourceLink::new("/home/user/a.wcs", "A", Some(&"\u{e9}".repeat(33)), 0).is_err());
}

#[test]
fn checks_run_path_then_name_then_id() {
    assert_eq!(SourceLink::new("", "", Some(""), 0), Err("session_path cannot be empty".to_string()));
    assert_eq!(SourceLink::new("/home/user/a.wcs", "", Some(""), 0), Err("session_name cannot be empty".to_string()));
}

#[test]
fn encode_is_one_known_line() {
    assert_eq!(link().encode(), "WCLINK1;path=/home/user/Music/Song Mix.wcs;name=Song Mix;id=clip-7;at=1700000000");
}

#[test]
fn encode_leaves_out_a_missing_id() {
    let l = SourceLink::new("/home/user/a.wcs", "A", None, 0).unwrap();
    assert_eq!(l.encode(), "WCLINK1;path=/home/user/a.wcs;name=A;at=0");
}

#[test]
fn encode_escapes_separators_controls_and_unicode() {
    let l = SourceLink::new("/home/user/a;b%c.wcs", "x\ny\tz\u{7f}", Some("\u{e9}"), u64::MAX).unwrap();
    assert_eq!(l.encode(), "WCLINK1;path=/home/user/a%3Bb%25c.wcs;name=x%0Ay%09z%7F;id=%C3%A9;at=18446744073709551615");
    let j = SourceLink::new("/home/user/\u{65e5}\u{672c}.wcs", "A", None, 1).unwrap();
    assert_eq!(j.encode(), "WCLINK1;path=/home/user/%E6%97%A5%E6%9C%AC.wcs;name=A;at=1");
    assert!(j.encode().is_ascii());
    // The edges of the plain range: 0x1f and 0x7f are escaped, 0x20 and 0x7e are not.
    let e = SourceLink::new("/home/user/a~b.wcs", "\u{1f} x", None, 1).unwrap();
    assert_eq!(e.encode(), "WCLINK1;path=/home/user/a~b.wcs;name=%1F x;at=1");
}
