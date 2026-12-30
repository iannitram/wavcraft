//! Tests for creating new XMP packets and handling malformed or hostile input.

use super::*;

#[test]
fn a_file_without_xmp_gets_a_packet_when_a_field_is_set() {
    let t = TempDir::new("new");
    let f = t.0.join("plain.wav");
    std::fs::write(&f, riff(&[fmt16(), pcm(2_000)])).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    assert!(doc.source().meta.xmp.is_none() && doc.source().meta.xmp_problem.is_none());
    let base = doc;
    let doc = edited(&base, &[("xmp_creator", "Ann; Bo"), ("xmp_artist", "The Band")]);
    let out = t.0.join("o.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert_eq!(ids(&b), ["fmt ", "data", "_PMX"]);
    let again = open_doc(&out, &t.0.join("s2"));
    assert_eq!(again.source().meta.get("xmp_creator").as_deref(), Some("Ann; Bo"));
    assert_eq!(again.source().meta.get("xmp_artist").as_deref(), Some("The Band"));
    // Saving the earlier step (undo) afterwards leaves no packet: the saved file's one is not copied.
    let out2 = t.0.join("o2.wav");
    save_wav(&base, &out2, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(ids(&std::fs::read(&out2).unwrap()), ["fmt ", "data"]);
}

#[test]
fn a_malformed_packet_is_reported_kept_verbatim_and_not_edited() {
    let t = TempDir::new("bad");
    let f = t.0.join("bad.wav");
    let bad: &[u8] = b"<?xpacket begin=''?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF><oops></x:xmpmeta>";
    std::fs::write(&f, with_packet(bad)).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    assert!(doc.source().meta.xmp.is_none());
    assert!(doc.source().meta.xmp_problem.is_some());
    assert!(doc.source().warnings.iter().any(|w| w.contains("XMP")), "{:?}", doc.source().warnings);
    let mut meta = doc.source().meta.clone();
    assert!(meta.set("xmp_title", "x").is_err());
    assert!(!meta.xmp_edited);
    // Another edit still saves, and the packet comes through unchanged.
    let doc = edited(&doc, &[("description", "other field")]);
    let out = t.0.join("out.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(body(&std::fs::read(&out).unwrap(), b"_PMX"), bad);
}

#[test]
fn hostile_packets_open_without_crashing() {
    let t = TempDir::new("hostile");
    let bombs: [&[u8]; 3] = [
        b"<?xml version='1.0'?><!DOCTYPE lolz [<!ENTITY lol 'lol'><!ENTITY lol2 '&lol;&lol;&lol;'>]><x:xmpmeta xmlns:x='adobe:ns:meta/'>&lol2;</x:xmpmeta>",
        &[0xff, 0xfe, b'<', 0, b'a', 0],
        b"",
    ];
    for (n, p) in bombs.iter().enumerate() {
        let f = t.0.join(format!("h{n}.wav"));
        std::fs::write(&f, with_packet(p)).unwrap();
        let doc = open_doc(&f, &t.0.join(format!("s{n}")));
        assert!(doc.source().meta.xmp.is_none());
    }
}
