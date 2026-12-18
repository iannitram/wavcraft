use super::*;

#[test]
fn bext_round_trips_byte_for_byte() {
    let mut raw = vec![0u8; BEXT_FIXED];
    raw[..4].copy_from_slice(b"take");
    raw[256..259].copy_from_slice(b"rec");
    raw[320..330].copy_from_slice(b"2026-10-20");
    raw[338..346].copy_from_slice(&123_456_789_000u64.to_le_bytes());
    raw[346..348].copy_from_slice(&1u16.to_le_bytes());
    raw[400] = 7;
    raw.extend_from_slice(b"A=PCM,F=48000\r\n");
    let b = Bext::parse(&raw).unwrap();
    assert_eq!((b.description.as_str(), b.originator.as_str(), b.time_reference), ("take", "rec", 123_456_789_000));
    assert_eq!(b.coding_history, "A=PCM,F=48000\r\n");
    assert_eq!(b.to_bytes(b.time_reference, &b.coding_history), raw);
}

#[test]
fn a_short_old_bext_has_no_padding_added() {
    let raw = vec![0u8; 346];
    let b = Bext::parse(&raw).unwrap();
    assert_eq!(b.to_bytes(0, ""), raw);
    assert!(Bext::parse(&raw[..300]).is_none());
}

#[test]
fn info_tags_round_trip_and_edit() {
    let mut body = b"INFO".to_vec();
    body.extend_from_slice(b"INAM\x05\0\0\0song\0\0ISFT\x03\0\0\0ab\0\0");
    let mut tags = InfoTags::parse(&body).unwrap();
    assert_eq!(tags.0.len(), 2);
    assert_eq!(tags.to_bytes(), body);
    tags.set(*b"ICMT", "hi");
    tags.set(*b"INAM", "");
    assert_eq!(tags.get(*b"ICMT").as_deref(), Some("hi"));
    assert_eq!(tags.get(*b"INAM"), None);
    assert!(InfoTags::parse(b"adtl....").is_none());
}

#[test]
fn fields_validate_and_a_set_creates_bext() {
    let mut m = Metadata::default();
    assert_eq!(m.get("description").as_deref(), Some(""));
    assert!(m.get("nope").is_none());
    assert!(m.set("origination_date", "yesterday").is_err());
    assert!(m.set("time_reference", "-1").is_err());
    assert!(m.set("originator", &"x".repeat(33)).is_err());
    assert!(m.bext.is_none(), "a refused set changes nothing");
    m.set("description", "hello").unwrap();
    m.set("time_reference", "96000").unwrap();
    assert_eq!(m.bext.as_ref().unwrap().time_reference, 96_000);
    m.set("title", "T").unwrap();
    assert!(m.info_edited);
}

#[test]
fn info_fields_and_generic_ids() {
    let mut m = Metadata::default();
    for (f, id) in [("date", *b"ICRD"), ("genre", *b"IGNR"), ("copyright", *b"ICOP"), ("software", *b"ISFT"), ("INFO.IKEY", *b"IKEY")] {
        m.set(f, "v").unwrap();
        assert_eq!(m.info.get(id).as_deref(), Some("v"), "{f}");
        assert_eq!(m.get(f).as_deref(), Some("v"));
    }
    assert!(m.set("INFO.TOOLONG", "x").is_err());
}

#[test]
fn channel_names_from_ixml_and_mask() {
    let x = b"<BWFXML><TRACK_LIST><TRACK_COUNT>2</TRACK_COUNT><TRACK><INTERLEAVE_INDEX>2</INTERLEAVE_INDEX><NAME>Boom &amp; Lav</NAME></TRACK><TRACK><INTERLEAVE_INDEX>1</INTERLEAVE_INDEX><NAME>Mix</NAME></TRACK></TRACK_LIST></BWFXML>\0\0";
    assert_eq!(ixml_names(x, 3), ["Mix", "Boom & Lav", ""]);
    assert_eq!(mask_names(0x3, 2), ["L", "R"]);
    assert_eq!(mask_names(0x4, 2), ["C", ""]);
}

#[test]
fn ixml_rewrite_changes_only_the_names() {
    let x = b"<?xml version=\"1.0\"?>\n<BWFXML>\n <UNKNOWN a=\"1\">keep &#39; me</UNKNOWN>\n<TRACK_LIST><TRACK_COUNT>2</TRACK_COUNT><TRACK><INTERLEAVE_INDEX>1</INTERLEAVE_INDEX><NAME>Mix</NAME></TRACK><TRACK><INTERLEAVE_INDEX>2</INTERLEAVE_INDEX></TRACK></TRACK_LIST>\n</BWFXML>\n\0";
    let same = ixml_with_names(Some(x), &["Mix".into(), String::new()]);
    assert_eq!(same, x, "unchanged names leave every byte");
    let out = ixml_with_names(Some(x), &["Mix".into(), "B<2>".into()]);
    let want = String::from_utf8_lossy(x).replace("</INTERLEAVE_INDEX></TRACK>", "</INTERLEAVE_INDEX><NAME>B&lt;2&gt;</NAME>\n</TRACK>");
    assert_eq!(String::from_utf8(out).unwrap(), want);
    let three = ixml_with_names(Some(x), &["Mix".into(), String::new(), "Z".into()]);
    let t = String::from_utf8(three).unwrap();
    assert!(t.contains("<TRACK_COUNT>3</TRACK_COUNT>") && t.contains("<NAME>Z</NAME>") && t.contains("keep &#39; me"));
    assert_eq!(ixml_names(t.as_bytes(), 3), ["Mix", "", "Z"]);
    let none = ixml_with_names(None, &["A".into(), "B".into()]);
    assert_eq!(ixml_names(&none, 2), ["A", "B"]);
    let no_list = ixml_with_names(Some(b"<BWFXML><X>1</X></BWFXML>"), &["A".into()]);
    let t = String::from_utf8(no_list).unwrap();
    assert!(t.starts_with("<BWFXML><X>1</X><TRACK_LIST>") && t.ends_with("</TRACK_LIST>\n</BWFXML>"));
    assert_eq!(ixml_with_names(Some(&[0xff, 0xfe]), &["A".into()]), [0xff, 0xfe]);
}

#[test]
fn history_lines_end_in_crlf() {
    assert_eq!(Bext::with_history_line("", "A"), "A\r\n");
    assert_eq!(Bext::with_history_line("X\r\n", "A"), "X\r\nA\r\n");
    assert_eq!(Bext::with_history_line("X", "A"), "X\r\nA\r\n");
    assert_eq!(unescape_lines(&escape_lines("a\r\nb\\c")), "a\r\nb\\c");
}

#[test]
fn vorbis_body_with_no_comments() {
    assert_eq!(vorbis_comment_body("wavcraft", &[]), vec![8, 0, 0, 0, 119, 97, 118, 99, 114, 97, 102, 116, 0, 0, 0, 0]);
}

#[test]
fn vorbis_body_one_comment_layout() {
    assert_eq!(
        vorbis_comment_body("wavcraft", &[("TITLE", "Hi")]),
        vec![8, 0, 0, 0, 119, 97, 118, 99, 114, 97, 102, 116, 1, 0, 0, 0, 8, 0, 0, 0, 84, 73, 84, 76, 69, 61, 72, 105]
    );
}

#[test]
fn vorbis_body_length_counts_utf8_bytes() {
    assert_eq!(
        vorbis_comment_body("x", &[("ARTIST", "Zoë")]),
        vec![1, 0, 0, 0, 120, 1, 0, 0, 0, 11, 0, 0, 0, 65, 82, 84, 73, 83, 84, 61, 90, 111, 195, 171]
    );
}

#[test]
fn vorbis_body_skips_invalid_keys_and_does_not_count_them() {
    assert_eq!(
        vorbis_comment_body("x", &[("", "a"), ("A=B", "a"), ("T\u{7f}", "a"), ("BAD\tKEY", "a"), ("ALBUM", "A")]),
        vec![1, 0, 0, 0, 120, 1, 0, 0, 0, 7, 0, 0, 0, 65, 76, 66, 85, 77, 61, 65]
    );
}

#[test]
fn vorbis_body_keeps_order_and_duplicates() {
    assert_eq!(
        vorbis_comment_body("", &[("GENRE", "Pop"), ("GENRE", "Rock")]),
        vec![0, 0, 0, 0, 2, 0, 0, 0, 9, 0, 0, 0, 71, 69, 78, 82, 69, 61, 80, 111, 112, 10, 0, 0, 0, 71, 69, 78, 82, 69, 61, 82, 111, 99, 107]
    );
}
