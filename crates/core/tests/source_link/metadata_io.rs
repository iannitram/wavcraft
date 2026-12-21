//! Metadata INFO tag read/write and RIFF chunk serialization tests for `SourceLink`.

use super::{InfoTags, Metadata, SourceLink, busy_meta, link};
use wavcraft_core::meta::source_link::{LINK_FIELD, read_source_link, write_source_link};

#[test]
fn link_field_is_an_info_tag() {
    assert_eq!(LINK_FIELD, "INFO.WCSL");
}

#[test]
fn write_then_read_gives_the_link_back() {
    let mut m = Metadata::default();
    write_source_link(&mut m, &link()).unwrap();
    assert_eq!(read_source_link(&m), Some(link()));
    assert_eq!(m.get(LINK_FIELD), Some(link().encode()));
    assert_eq!(m.info.0, vec![(*b"WCSL", link().encode().into_bytes())]);
    assert!(m.info_edited);
}

#[test]
fn nothing_to_read_is_none() {
    assert_eq!(read_source_link(&Metadata::default()), None);
    assert_eq!(read_source_link(&busy_meta()), None);
}

#[test]
fn write_touches_only_its_own_field() {
    let before = busy_meta();
    let mut m = before.clone();
    write_source_link(&mut m, &link()).unwrap();
    assert_eq!(m.bext, before.bext);
    assert_eq!(m.ixml, before.ixml);
    assert_eq!(m.chnames, before.chnames);
    assert!(!m.chnames_edited);
    assert_eq!(m.info.0.len(), before.info.0.len() + 1);
    assert_eq!(&m.info.0[..3], &before.info.0[..]);
    assert_eq!(m.info.0[3].0, *b"WCSL");
    assert_eq!(read_source_link(&m), Some(link()));
    for field in ["title", "comment", "software", "description", "originator", "time_reference", "coding_history", "chname.1", "chname.2"] {
        assert_eq!(m.get(field), before.get(field), "{field}");
    }
}

#[test]
fn write_replaces_an_earlier_link_and_keeps_the_rest() {
    let mut m = busy_meta();
    write_source_link(&mut m, &link()).unwrap();
    let second = SourceLink::new("/home/user/other.wcs", "Other", None, 5).unwrap();
    write_source_link(&mut m, &second).unwrap();
    assert_eq!(read_source_link(&m), Some(second));
    assert_eq!(m.info.0.iter().filter(|(id, _)| id == b"WCSL").count(), 1);
    assert_eq!(&m.info.0[..3], &busy_meta().info.0[..]);
}

#[test]
fn write_replaces_an_unreadable_tag() {
    let mut m = Metadata { info: InfoTags(vec![(*b"WCSL", b"junk".to_vec()), (*b"INAM", b"Song".to_vec())]), ..Metadata::default() };
    assert_eq!(read_source_link(&m), None);
    write_source_link(&mut m, &link()).unwrap();
    assert_eq!(read_source_link(&m), Some(link()));
    assert_eq!(m.info.0.len(), 2);
    assert_eq!(m.get("title"), Some("Song".to_string()));
}

#[test]
fn read_ignores_unreadable_values_and_other_tags() {
    let mut m = busy_meta();
    m.info.0.push((*b"WCSL", b"WCLINK1;path=/home/user/a.wcs;name=A;at=x".to_vec()));
    assert_eq!(read_source_link(&m), None);
    // A good link line in some other tag is not the link.
    let mut other = busy_meta();
    other.info.0.push((*b"ICMT", link().encode().into_bytes()));
    assert_eq!(read_source_link(&other), None);
    // Spaces or a line end around the value make it unreadable, not trimmed.
    for padded in [format!(" {}", link().encode()), format!("{} ", link().encode()), format!("{}\n", link().encode())] {
        let m = Metadata { info: InfoTags(vec![(*b"WCSL", padded.into_bytes())]), ..Metadata::default() };
        assert_eq!(read_source_link(&m), None);
    }
}

#[test]
fn the_link_survives_the_info_chunk_bytes() {
    let unicode = SourceLink::new("/home/user/\u{65e5}\u{672c}/s;1.wcs", "\u{e9}t\u{e9}", Some("t%1"), 9).unwrap();
    let mut m = busy_meta();
    write_source_link(&mut m, &unicode).unwrap();
    let again = Metadata { info: InfoTags::parse(&m.info.to_bytes()).unwrap(), ..Metadata::default() };
    assert_eq!(read_source_link(&again), Some(unicode));
    assert_eq!(again.get("title"), Some("Song".to_string()));
    assert_eq!(again.get("comment"), Some("first".to_string()));
}
