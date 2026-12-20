//! XMP in a WAV (roadmap A268): the `_PMX` chunk holds an XMP packet (RDF/XML). The packet is read
//! into a small property model (namespace URI + property name -> value), the known fields are
//! shown and edited, and a save writes the packet back.
//!
//! The packet's text is kept as it was read. An edit is a splice of the one property's bytes, so
//! every other property, comment, namespace declaration, padding and the `xpacket` wrapper come
//! back byte for byte; a property this module has no field for is "unknown" and simply stays.
//! After each edit the new text is parsed again and every other property is checked to be
//! unchanged; if not, nothing changes.
//!
//! The parser is our own and covers the subset XMP uses: elements, attributes, text, comments,
//! processing instructions, CDATA (kept, not interpreted). A DOCTYPE or any entity beyond the
//! five predefined ones and numeric references is refused (no entity expansion), as is deep or
//! huge input. A packet that cannot be read is reported and kept verbatim by the save.

mod edit;
mod model;
mod xml;

#[cfg(test)]
mod tests;

use std::ops::Range;

use edit::{check_name, check_uri};
use model::{collect, find_rdf};
use xml::{lookup, parse_document};

/// A packet bigger than this is left alone (copied through, not parsed).
pub const MAX_XMP_BYTES: u64 = 4 << 20;

pub const NS_RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub const NS_DC: &str = "http://purl.org/dc/elements/1.1/";
pub const NS_XMP: &str = "http://ns.adobe.com/xap/1.0/";
pub const NS_XMPDM: &str = "http://ns.adobe.com/xmp/1.0/DynamicMedia/";
const NS_XML: &str = "http://www.w3.org/XML/1998/namespace";

/// A field the panel and `META` know: its name, label, namespace and property.
pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    pub ns: &'static str,
    pub prop: &'static str,
}

/// The known fields, in the panel's order.
pub const FIELDS: [Field; 8] = [
    Field { name: "xmp_title", label: "XMP title (Dublin Core)", ns: NS_DC, prop: "title" },
    Field { name: "xmp_creator", label: "XMP creator (Dublin Core)", ns: NS_DC, prop: "creator" },
    Field { name: "xmp_description", label: "XMP description (Dublin Core)", ns: NS_DC, prop: "description" },
    Field { name: "xmp_rights", label: "XMP rights (Dublin Core)", ns: NS_DC, prop: "rights" },
    Field { name: "xmp_artist", label: "XMP artist (xmpDM)", ns: NS_XMPDM, prop: "artist" },
    Field { name: "xmp_album", label: "XMP album (xmpDM)", ns: NS_XMPDM, prop: "album" },
    Field { name: "xmp_genre", label: "XMP genre (xmpDM)", ns: NS_XMPDM, prop: "genre" },
    Field { name: "xmp_track", label: "XMP track number (xmpDM)", ns: NS_XMPDM, prop: "trackNumber" },
];

/// The namespace a well-known prefix stands for.
fn well_known_prefix(p: &str) -> Option<&'static str> {
    match p {
        "dc" => Some(NS_DC),
        "xmp" => Some(NS_XMP),
        "xmpDM" => Some(NS_XMPDM),
        _ => None,
    }
}

/// Return the conventional XML namespace prefix for a well-known XMP namespace URI.
fn preferred_prefix(uri: &str) -> Option<&'static str> {
    match uri {
        NS_DC => Some("dc"),
        NS_XMP => Some("xmp"),
        NS_XMPDM => Some("xmpDM"),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ArrKind {
    Alt,
    Seq,
    Bag,
}

/// How a property is written when this module adds one.
fn kind_for(ns: &str, name: &str) -> Option<ArrKind> {
    if ns == NS_DC {
        return match name {
            "title" | "description" | "rights" => Some(ArrKind::Alt),
            "creator" | "date" => Some(ArrKind::Seq),
            "contributor" | "language" | "publisher" | "relation" | "subject" | "type" => Some(ArrKind::Bag),
            _ => None,
        };
    }
    None
}

/// One property as the model shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub ns: String,
    pub name: String,
    /// Text of a simple property; the `x-default` (or first) item of a language alternative;
    /// the items of a sequence or bag joined by `"; "`. Empty for a structured property.
    pub value: String,
    /// Dublin Core, XMP basic or xmpDM: the panel knows these. Others are kept verbatim.
    pub known: bool,
    /// False for a structured value (nested elements, `rdf:parseType`, `rdf:resource`).
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    lang: Option<String>,
    inner: Range<usize>,
    value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Form {
    /// An attribute of `rdf:Description`: the whole attribute with its leading space, the
    /// text between the quotes, the quote character.
    Attr {
        full: Range<usize>,
        inner: Range<usize>,
        quote: u8,
    },
    /// An element holding text: the element, and the text span (`None` for `<p:x/>`).
    Text {
        el: Range<usize>,
        inner: Option<Range<usize>>,
    },
    /// An element holding `rdf:Alt`, `rdf:Seq` or `rdf:Bag` of plain `rdf:li` items.
    Array {
        el: Range<usize>,
        kind: ArrKind,
        cont: Range<usize>,
        cont_inner: Option<Range<usize>>,
        cont_name: String,
        items: Vec<Item>,
    },
    Opaque {
        el: Range<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Prop {
    ns: String,
    name: String,
    value: String,
    form: Form,
}

/// The first `rdf:Description`, where a new property goes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    open: Range<usize>,
    close: Option<Range<usize>>,
    qname: String,
    scope: Vec<(String, String)>,
}

/// An XMP packet: its text and the properties found in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xmp {
    raw: String,
    props: Vec<Prop>,
    target: Option<Target>,
    read_only: bool,
}

impl Xmp {
    /// Read a `_PMX` chunk body. An error says why the packet cannot be read (the caller keeps
    /// the bytes as they are).
    pub fn parse(bytes: &[u8]) -> Result<Xmp, String> {
        if bytes.len() as u64 > MAX_XMP_BYTES {
            return Err("the packet is larger than 4 MiB".to_string());
        }
        let raw = std::str::from_utf8(bytes).map_err(|_| "the packet is not UTF-8 text".to_string())?.to_string();
        let root = parse_document(&raw)?;
        if find_rdf(&root, 0).is_none() {
            return Err("the packet has no rdf:RDF element".to_string());
        }
        let (props, target) = collect(&raw, &root);
        let tail = raw.trim_end_matches(['\0', ' ', '\r', '\n', '\t']);
        // Per the XMP spec, `end="r"` forbids in-place edits by downstream tools.
        let read_only =
            tail.rfind("<?xpacket end=").is_some_and(|i| tail[i..].starts_with("<?xpacket end=\"r\"") || tail[i..].starts_with("<?xpacket end='r'"));
        Ok(Xmp { raw, props, target, read_only })
    }

    /// A packet with no properties, for a file that has none.
    pub fn empty() -> Xmp {
        let raw = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\">\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        match Xmp::parse(raw.as_bytes()) {
            Ok(x) => x,
            Err(_) => Xmp { raw: raw.to_string(), props: Vec::new(), target: None, read_only: false },
        }
    }

    /// The chunk body.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.raw.as_bytes().to_vec()
    }

    /// The packet's text.
    pub fn text(&self) -> &str {
        &self.raw
    }

    /// Every property, in packet order.
    pub fn properties(&self) -> Vec<Property> {
        self.props
            .iter()
            .map(|p| Property {
                ns: p.ns.clone(),
                name: p.name.clone(),
                value: p.value.clone(),
                known: matches!(p.ns.as_str(), NS_DC | NS_XMP | NS_XMPDM),
                editable: !matches!(p.form, Form::Opaque { .. }),
            })
            .collect()
    }

    /// The value of a property; `None` when the packet has none by that name.
    pub fn get(&self, ns: &str, name: &str) -> Option<String> {
        self.props.iter().find(|p| p.ns == ns && p.name == name).map(|p| p.value.clone())
    }

    /// The namespace a prefix stands for in this packet, or one of the well-known ones.
    pub fn resolve_prefix(&self, prefix: &str) -> Option<String> {
        if let Some(t) = &self.target
            && let Some(u) = lookup(&t.scope, prefix)
        {
            return Some(u.to_string());
        }
        well_known_prefix(prefix).map(str::to_string)
    }

    /// Split `<ns>:<prop>` where `<ns>` is a namespace URI or a prefix.
    pub fn split_key(&self, key: &str) -> Result<(String, String), String> {
        let (ns, name) = key.rsplit_once(':').ok_or("a property is written <namespace>:<name>, for example dc:title")?;
        check_name(name)?;
        let uri = self.resolve_prefix(ns).unwrap_or_else(|| ns.to_string());
        if !uri.contains(':') && !uri.contains('/') {
            return Err(format!("no namespace prefix {ns:?} in this packet"));
        }
        check_uri(&uri)?;
        Ok((uri, name.to_string()))
    }
}
