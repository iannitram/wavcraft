//! Tests for byte-exact XMP copy, single-step undo edits, and repeated saves.

use super::*;

#[test]
fn an_unedited_packet_is_copied_byte_for_byte() {
    let t = TempDir::new("copy");
    let f = t.0.join("in.wav");
    std::fs::write(&f, with_packet(PACKET.as_bytes())).unwrap();
    let doc = open_doc(&f, &t.0.join("s"));
    let x = doc.source().meta.xmp.as_ref().expect("the packet is read");
    assert_eq!(x.get(NS_DC, "title").as_deref(), Some("Old title"));
    let out = t.0.join("out.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert_eq!(body(&b, b"_PMX"), PACKET.as_bytes());
    assert_eq!(ids(&b), ["fmt ", "_PMX", "data", "tail"]);
    assert_eq!(body(&b, b"tail"), AFTER);
}

#[test]
fn an_edit_is_one_undo_step_and_changes_only_that_property_on_save() {
    let t = TempDir::new("edit");
    let f = t.0.join("in.wav");
    std::fs::write(&f, with_packet(PACKET.as_bytes())).unwrap();
    let mut hist = History::new(open_doc(&f, &t.0.join("s")), u64::MAX);
    let next = edited(hist.current(), &[("xmp_title", "New title"), ("xmp_rights", "(c) test"), ("xmp:acme:mood", "tense")]);
    hist.push_metadata("Edit Metadata", next);
    assert_eq!(hist.steps().len(), 2);
    let out = t.0.join("out.wav");
    save_wav(hist.current(), &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    let text = String::from_utf8(body(&b, b"_PMX").to_vec()).unwrap();
    assert!(text.contains(">New title<") && text.contains(">tense<") && text.contains("(c) test"), "{text}");
    // The unknown properties and everything else around them are as they were.
    assert!(text.contains("acme:take=\"7\"") && text.contains("<acme:shape rdf:parseType=\"Resource\"><acme:w>3</acme:w></acme:shape>"));
    assert!(text.starts_with(&PACKET[..PACKET.find("<dc:title>").unwrap()]));
    assert!(text.ends_with("</rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"));
    assert_eq!(ids(&b), ["fmt ", "_PMX", "data", "tail"]);
    assert_eq!(body(&b, b"tail"), AFTER);
    // Read again: the file's model has the edits, and a second save keeps them.
    let again = open_doc(&out, &t.0.join("s2"));
    let x = again.source().meta.xmp.as_ref().unwrap();
    assert_eq!(x.get(NS_DC, "title").as_deref(), Some("New title"));
    assert_eq!(x.get(NS_DC, "rights").as_deref(), Some("(c) test"));
    assert_eq!(x.get(ACME, "mood").as_deref(), Some("tense"));
    assert_eq!(x.get(ACME, "take").as_deref(), Some("7"));
    // Undo restores the old packet.
    hist.undo();
    assert_eq!(hist.current().source().meta.get("xmp_title").as_deref(), Some("Old title"));
    let out2 = t.0.join("out2.wav");
    save_wav(hist.current(), &out2, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(body(&std::fs::read(&out2).unwrap(), b"_PMX"), PACKET.as_bytes());
}

#[test]
fn saving_twice_after_an_edit_keeps_the_packet() {
    let t = TempDir::new("twice");
    let f = t.0.join("in.wav");
    std::fs::write(&f, with_packet(PACKET.as_bytes())).unwrap();
    let doc = edited(&open_doc(&f, &t.0.join("s")), &[("xmp_title", "Second")]);
    let out = t.0.join("out.wav");
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    save_wav(&doc, &out, SampleType::Int16, &mut |_| {}).unwrap();
    let b = std::fs::read(&out).unwrap();
    assert_eq!(ids(&b), ["fmt ", "_PMX", "data", "tail"]);
    assert!(String::from_utf8_lossy(body(&b, b"_PMX")).contains(">Second<"));
}
