//! Parsing, round-trip, and rejection tests for `SourceLink::parse`.

use super::{SourceLink, link};
use wavcraft_core::meta::source_link::{MAX_ID_BYTES, MAX_NAME_BYTES, MAX_PATH_BYTES};

#[test]
fn parse_round_trips() {
    let cases = [
        link(),
        SourceLink::new("/home/user/a.wcs", "A", None, 0).unwrap(),
        SourceLink::new("/home/user/a;b%c=d.wcs", "x\ny\tz", Some("id;1%"), u64::MAX).unwrap(),
        SourceLink::new("/home/user/\u{65e5}\u{672c}/\u{43c}\u{443}\u{437}.wcs", "\u{e9}t\u{e9}", Some("\u{1f3b5}"), 42).unwrap(),
        SourceLink::new(&"a".repeat(MAX_PATH_BYTES), &"n".repeat(MAX_NAME_BYTES), Some(&"i".repeat(MAX_ID_BYTES)), 7).unwrap(),
        SourceLink::new(&"\u{e9}".repeat(256), "A", None, 7).unwrap(),
    ];
    for l in cases {
        assert_eq!(SourceLink::parse(&l.encode()), Some(l.clone()), "{}", l.encode());
    }
}

#[test]
fn parse_reads_a_hand_written_line() {
    let got = SourceLink::parse("WCLINK1;path=/home/user/a%3Bb.wcs;name=A;id=t1;at=12").unwrap();
    assert_eq!(got.session_path(), "/home/user/a;b.wcs");
    assert_eq!(got.item_id(), Some("t1"));
    assert_eq!(got.created_at(), 12);
    // Lower-case hex is accepted.
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/%c3%a9.wcs;name=A;at=1").unwrap().session_path(), "/home/user/\u{e9}.wcs");
}

#[test]
fn parse_gives_none_for_junk() {
    for v in ["", " ", "garbage", "WCLINK1", "WCLINK1;", ";;;", "path=/home/user/a.wcs;name=A;at=1", "\u{0}"] {
        assert_eq!(SourceLink::parse(v), None, "{v:?}");
    }
}

#[test]
fn parse_gives_none_for_another_version() {
    for v in [
        "WCLINK2;path=/home/user/a.wcs;name=A;at=1",
        "wclink1;path=/home/user/a.wcs;name=A;at=1",
        " WCLINK1;path=/home/user/a.wcs;name=A;at=1",
        "WCLINK;path=/home/user/a.wcs;name=A;at=1",
    ] {
        assert_eq!(SourceLink::parse(v), None, "{v:?}");
    }
    assert!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;at=1").is_some());
}

#[test]
fn parse_gives_none_when_a_field_is_missing() {
    assert_eq!(SourceLink::parse("WCLINK1;name=A;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A"), None);
}

#[test]
fn parse_gives_none_for_a_bad_timestamp() {
    for at in ["", "x", "+5", "-1", "1.5", " 1", "1 ", "18446744073709551616"] {
        assert_eq!(SourceLink::parse(&format!("WCLINK1;path=/home/user/a.wcs;name=A;at={at}")), None, "{at:?}");
    }
    assert!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;at=18446744073709551615").is_some());
}

#[test]
fn parse_gives_none_for_repeated_unknown_or_malformed_parts() {
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;path=/home/user/b.wcs;name=A;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;name=B;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;id=a;id=b;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;at=1;at=2"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;at=1;extra=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;at=1;"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;;name=A;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name;at=1"), None);
}

#[test]
fn parse_gives_none_for_empty_values() {
    assert_eq!(SourceLink::parse("WCLINK1;path=;name=A;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=;at=1"), None);
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/a.wcs;name=A;id=;at=1"), None);
}

#[test]
fn parse_gives_none_for_a_bad_escape() {
    for bad in ["%", "a%", "a%4", "a%ZZ", "a%G1", "a%1G", "a%+1", "a%-1", "%FF", "%C3", "%00"] {
        assert_eq!(SourceLink::parse(&format!("WCLINK1;path=/home/user/{bad};name=A;at=1")), None, "{bad:?}");
        assert_eq!(SourceLink::parse(&format!("WCLINK1;path=/home/user/a.wcs;name={bad};at=1")), None, "{bad:?}");
        assert_eq!(SourceLink::parse(&format!("WCLINK1;path=/home/user/a.wcs;name=A;id={bad};at=1")), None, "{bad:?}");
    }
}

#[test]
fn parse_gives_none_for_raw_non_ascii() {
    assert_eq!(SourceLink::parse("WCLINK1;path=/home/user/\u{e9}.wcs;name=A;at=1"), None);
}

#[test]
fn parse_keeps_the_limits() {
    let line = |p: usize, n: usize, i: usize| format!("WCLINK1;path={};name={};id={};at=1", "a".repeat(p), "n".repeat(n), "i".repeat(i));
    assert!(SourceLink::parse(&line(512, 128, 64)).is_some());
    assert_eq!(SourceLink::parse(&line(513, 128, 64)), None);
    assert_eq!(SourceLink::parse(&line(512, 129, 64)), None);
    assert_eq!(SourceLink::parse(&line(512, 128, 65)), None);
    // The limit is on the decoded bytes, not the escaped text.
    assert!(SourceLink::parse(&format!("WCLINK1;path={};name=A;at=1", "%C3%A9".repeat(256))).is_some());
    assert_eq!(SourceLink::parse(&format!("WCLINK1;path={};name=A;at=1", "%C3%A9".repeat(257))), None);
}
