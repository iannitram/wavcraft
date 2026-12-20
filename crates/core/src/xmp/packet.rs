//! XMP packet parsing, prefix lookup, key splitting, and property queries.

use super::edit::{check_name, check_uri};
use super::model::{collect, find_rdf};
use super::xml::{lookup, parse_document};
use super::{ArrKind, Form, MAX_XMP_BYTES, NS_DC, NS_XMP, NS_XMPDM, Property, Xmp};

/// The namespace a well-known prefix stands for.
pub(super) fn well_known_prefix(p: &str) -> Option<&'static str> {
    match p {
        "dc" => Some(NS_DC),
        "xmp" => Some(NS_XMP),
        "xmpDM" => Some(NS_XMPDM),
        _ => None,
    }
}

/// Return the conventional XML namespace prefix for a well-known XMP namespace URI.
pub(super) fn preferred_prefix(uri: &str) -> Option<&'static str> {
    match uri {
        NS_DC => Some("dc"),
        NS_XMP => Some("xmp"),
        NS_XMPDM => Some("xmpDM"),
        _ => None,
    }
}

/// How a property is written when this module adds one.
pub(super) fn kind_for(ns: &str, name: &str) -> Option<ArrKind> {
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
