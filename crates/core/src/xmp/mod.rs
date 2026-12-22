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
mod packet;
mod xml;

#[cfg(test)]
mod tests;

use std::ops::Range;
use std::sync::Arc;

use packet::{kind_for, preferred_prefix};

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ArrKind {
    Alt,
    Seq,
    Bag,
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
    scope: Arc<xml::Scope>,
}

/// An XMP packet: its text and the properties found in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xmp {
    raw: String,
    props: Vec<Prop>,
    target: Option<Target>,
    read_only: bool,
}
