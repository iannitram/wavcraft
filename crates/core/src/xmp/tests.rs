//! Unit tests for XMP packet parsing and editing.

use super::*;

const PACKET: &str = concat!(
    "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n",
    "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Some Toolkit\">\n",
    " <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n",
    "  <!-- a comment that must stay -->\n",
    "  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n",
    "    xmlns:xmpDM=\"http://ns.adobe.com/xmp/1.0/DynamicMedia/\" xmlns:acme=\"http://example.com/acme/1.0/\"\n",
    "    xmpDM:artist=\"The Band\" acme:take=\"7\">\n",
    "   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Old &amp; title</rdf:li></rdf:Alt></dc:title>\n",
    "   <dc:creator><rdf:Seq><rdf:li>Ann</rdf:li><rdf:li>Bo</rdf:li></rdf:Seq></dc:creator>\n",
    "   <acme:mood>calm</acme:mood>\n",
    "   <acme:shape rdf:parseType=\"Resource\"><acme:w>3</acme:w></acme:shape>\n",
    "   <xmpDM:album>First</xmpDM:album>\n",
    "  </rdf:Description>\n",
    " </rdf:RDF>\n",
    "</x:xmpmeta>\n",
    "                    \n",
    "<?xpacket end=\"w\"?>"
);
const ACME: &str = "http://example.com/acme/1.0/";

/// Parse the shared test XMP packet fixture.
fn packet() -> Xmp {
    Xmp::parse(PACKET.as_bytes()).unwrap()
}

#[test]
fn reads_known_and_unknown_properties() {
    let x = packet();
    assert_eq!(x.get(NS_DC, "title").as_deref(), Some("Old & title"));
    assert_eq!(x.get(NS_DC, "creator").as_deref(), Some("Ann; Bo"));
    assert_eq!(x.get(NS_XMPDM, "artist").as_deref(), Some("The Band"));
    assert_eq!(x.get(NS_XMPDM, "album").as_deref(), Some("First"));
    assert_eq!(x.get(ACME, "take").as_deref(), Some("7"));
    assert_eq!(x.get(ACME, "mood").as_deref(), Some("calm"));
    let shape = x.properties().into_iter().find(|p| p.name == "shape").unwrap();
    assert!(!shape.editable && !shape.known);
    assert!(x.get(NS_DC, "rights").is_none());
    assert_eq!(x.to_bytes(), PACKET.as_bytes(), "an unedited packet writes back byte for byte");
}

#[test]
fn an_edit_changes_only_that_property() {
    let mut x = packet();
    assert!(x.set(NS_DC, "title", "New <title>").unwrap());
    let expect = PACKET.replace("Old &amp; title", "New &lt;title&gt;");
    assert_eq!(x.text(), expect);
    let mut y = packet();
    y.set(NS_XMPDM, "artist", "Other \"Band\"").unwrap();
    assert_eq!(y.text(), PACKET.replace("xmpDM:artist=\"The Band\"", "xmpDM:artist=\"Other &quot;Band&quot;\""));
    let mut z = packet();
    z.set(ACME, "mood", "tense").unwrap();
    assert_eq!(z.text(), PACKET.replace(">calm<", ">tense<"));
    let mut c = packet();
    c.set(NS_DC, "creator", "Cy; Di; Ed").unwrap();
    assert_eq!(c.get(NS_DC, "creator").as_deref(), Some("Cy; Di; Ed"));
    assert!(c.text().contains("<rdf:Seq><rdf:li>Cy</rdf:li><rdf:li>Di</rdf:li><rdf:li>Ed</rdf:li></rdf:Seq>"));
    assert!(!x.set(NS_DC, "title", "New <title>").unwrap(), "the same value changes nothing");
}

#[test]
fn adds_and_removes_properties() {
    let mut x = packet();
    x.set(NS_DC, "rights", "(c) me").unwrap();
    assert_eq!(x.get(NS_DC, "rights").as_deref(), Some("(c) me"));
    assert!(x.text().contains("<dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">(c) me</rdf:li></rdf:Alt></dc:rights>"));
    x.set(NS_XMPDM, "genre", "Rock").unwrap();
    assert!(x.text().contains("<xmpDM:genre>Rock</xmpDM:genre>"));
    x.set("http://example.com/new/", "thing", "v").unwrap();
    assert!(x.text().contains("xmlns:ns1=\"http://example.com/new/\"") && x.text().contains("<ns1:thing>v</ns1:thing>"));
    x.set(ACME, "mood", "").unwrap();
    x.set(ACME, "take", "").unwrap();
    assert!(x.get(ACME, "mood").is_none() && x.get(ACME, "take").is_none());
    assert!(!x.text().contains("acme:mood") && !x.text().contains("acme:take"));
    assert_eq!(x.get(NS_DC, "title").as_deref(), Some("Old & title"));
    assert!(x.set(ACME, "shape", "x").is_err(), "a structured value is not edited");
    assert!(!x.set(NS_DC, "format", "").unwrap(), "removing what is not there is no change");
}

#[test]
fn a_new_packet_takes_properties() {
    let mut x = Xmp::empty();
    assert!(x.properties().is_empty());
    x.set(NS_DC, "title", "Hello").unwrap();
    x.set(NS_DC, "creator", "A; B").unwrap();
    x.set(NS_XMPDM, "artist", "Z").unwrap();
    let y = Xmp::parse(&x.to_bytes()).unwrap();
    assert_eq!(y.get(NS_DC, "title").as_deref(), Some("Hello"));
    assert_eq!(y.get(NS_DC, "creator").as_deref(), Some("A; B"));
    assert_eq!(y.get(NS_XMPDM, "artist").as_deref(), Some("Z"));
}

#[path = "tests/cases.rs"]
mod cases;
