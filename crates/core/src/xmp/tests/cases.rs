//! Additional XMP parsing, namespace, and safety tests.

use super::*;

#[test]
fn a_self_closing_description_takes_a_property() {
    let p = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\"/></rdf:RDF></x:xmpmeta>";
    let mut x = Xmp::parse(p.as_bytes()).unwrap();
    x.set(NS_XMP, "CreatorTool", "WavCraft").unwrap();
    assert_eq!(Xmp::parse(&x.to_bytes()).unwrap().get(NS_XMP, "CreatorTool").as_deref(), Some("WavCraft"));
}

#[test]
fn malformed_and_hostile_packets_are_refused_not_crashed() {
    let bad: [&[u8]; 9] = [
        b"",
        b"not xml at all",
        b"<a><b></a>",
        b"<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a \"b\">]><x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>",
        b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description a=\"&boom;\"/></rdf:RDF></x:xmpmeta>",
        b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><y:z/></x:xmpmeta>",
        b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"></x:xmpmeta>",
        b"\xff\xfe<\0x\0>\0",
        b"<a x=\"1\" x=\"2\"/>",
    ];
    for b in bad {
        assert!(Xmp::parse(b).is_err(), "{:?}", String::from_utf8_lossy(b));
    }
    let deep = "<a>".repeat(200);
    assert!(Xmp::parse(deep.as_bytes()).is_err());
    // Chopped anywhere, a good packet never panics.
    for n in 0..PACKET.len() {
        if PACKET.is_char_boundary(n) {
            let _ = Xmp::parse(&PACKET.as_bytes()[..n]);
        }
    }
}

#[test]
fn keys_resolve_prefixes_and_uris() {
    let x = packet();
    assert_eq!(x.split_key("dc:title").unwrap(), (NS_DC.to_string(), "title".to_string()));
    assert_eq!(x.split_key("acme:mood").unwrap(), (ACME.to_string(), "mood".to_string()));
    assert_eq!(x.split_key(&format!("{ACME}:mood")).unwrap().0, ACME);
    assert!(x.split_key("nope:mood").is_err());
    assert!(x.split_key("title").is_err());
    assert!(x.split_key("dc:bad name").is_err());
}

#[test]
fn a_read_only_packet_is_not_edited() {
    let mut x = Xmp::parse(PACKET.replace("end=\"w\"", "end=\"r\"").as_bytes()).unwrap();
    assert!(x.set(NS_DC, "title", "x").is_err());
}

/// A packet whose Description declares `spaces` namespaces and holds `elements` empty elements.
fn crowded(spaces: usize, elements: usize) -> String {
    let declared: String = (0..spaces).map(|i| format!(" xmlns:n{i}=\"http://e/{i}\"")).collect();
    format!(
        "<r:RDF xmlns:r=\"{NS_RDF}\" xmlns:dc=\"{NS_DC}\"><r:Description{declared}><dc:title>T</dc:title>{}</r:Description></r:RDF>",
        "<n1:x/>".repeat(elements)
    )
}

#[test]
fn elements_share_the_namespaces_around_them() {
    // 5,000 namespaces for each of 19,000 elements was tens of gigabytes when each kept a copy.
    let text = crowded(5_000, 19_000);
    let root = xml::parse_document(&text).unwrap();
    let xml::Kid::El(description) = &root.kids[0] else { panic!("no Description") };
    let shared = description.kids.iter().filter(|k| matches!(k, xml::Kid::El(e) if Arc::ptr_eq(&e.scope, &description.scope))).count();
    assert_eq!(shared, 19_001);
    assert_eq!(Xmp::parse(text.as_bytes()).unwrap().get(NS_DC, "title").as_deref(), Some("T"));
}

#[test]
fn an_inner_namespace_declaration_wins_and_ends_with_its_element() {
    let text = format!(
        "<r:RDF xmlns:r=\"{NS_RDF}\" xmlns:p=\"http://a/\"><r:Description><p:one xmlns:p=\"http://b/\">1</p:one><p:one>2</p:one></r:Description></r:RDF>"
    );
    let x = Xmp::parse(text.as_bytes()).unwrap();
    assert_eq!((x.get("http://b/", "one").as_deref(), x.get("http://a/", "one").as_deref()), (Some("1"), Some("2")));
}

#[test]
fn a_packet_with_too_many_attributes_or_a_huge_namespace_is_refused() {
    assert!(Xmp::parse(crowded(20_001, 1).as_bytes()).is_err());
    assert!(Xmp::parse(crowded(1, 1).replace("http://e/0", &"u".repeat(2_000)).as_bytes()).is_err());
}
