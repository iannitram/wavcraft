use std::ops::Range;

use super::xml::{El, Kid, decode};
use super::{ArrKind, Form, Item, NS_RDF, NS_XML, Prop, Target};

/// Return `true` if the byte range `r` in `s` contains only whitespace.
fn only_ws(s: &str, r: &Range<usize>) -> bool {
    s.get(r.clone()).is_some_and(|t| t.trim().is_empty())
}

/// Return `true` if `el` carries attributes other than `xmlns` declarations or `xml:*` attributes.
fn has_rdf_or_odd_attr(el: &El) -> bool {
    el.attrs.iter().any(|a| !(a.qname == "xmlns" || a.qname.starts_with("xmlns:") || a.uri == NS_XML))
}

/// Extract and decode the plain text content and byte span of an element with no child elements or comments.
fn text_of(s: &str, el: &El) -> Option<(String, Option<Range<usize>>)> {
    if el.kids.iter().any(|k| !matches!(k, Kid::Text(_))) {
        return None;
    }
    let close = el.close.as_ref()?;
    let inner = el.open.end..close.start;
    decode(&s[inner.clone()]).ok().map(|v| (v, Some(inner)))
}

/// Classify an RDF property element into `Form::Text`, `Form::Array` (`Alt`/`Seq`/`Bag`), or `Form::Opaque`.
fn classify(s: &str, c: &El) -> (String, Form) {
    let whole = c.open.start..c.close.as_ref().map_or(c.open.end, |x| x.end);
    let opaque = (String::new(), Form::Opaque { el: whole.clone() });
    if has_rdf_or_odd_attr(c) {
        return opaque;
    }
    if c.close.is_none() {
        return (String::new(), Form::Text { el: whole, inner: None });
    }
    if let Some((value, inner)) = text_of(s, c) {
        return (value, Form::Text { el: whole, inner });
    }
    // One container element, white space around it.
    let mut els = c.kids.iter().filter_map(|k| if let Kid::El(e) = k { Some(e) } else { None });
    let (Some(cont), None) = (els.next(), els.next()) else { return opaque };
    if c.kids.iter().any(|k| matches!(k, Kid::Other)) || c.kids.iter().any(|k| matches!(k, Kid::Text(r) if !only_ws(s, r))) {
        return opaque;
    }
    let kind = match (cont.uri.as_str(), cont.local.as_str()) {
        (NS_RDF, "Alt") => ArrKind::Alt,
        (NS_RDF, "Seq") => ArrKind::Seq,
        (NS_RDF, "Bag") => ArrKind::Bag,
        _ => return opaque,
    };
    if has_rdf_or_odd_attr(cont) || cont.kids.iter().any(|k| matches!(k, Kid::Other)) {
        return opaque;
    }
    let mut items = Vec::new();
    for k in &cont.kids {
        match k {
            Kid::Text(r) if only_ws(s, r) => {}
            Kid::El(li) if li.uri == NS_RDF && li.local == "li" && !has_rdf_or_odd_attr(li) && li.close.is_some() => {
                let Some((value, Some(inner))) = text_of(s, li) else { return opaque };
                let lang = li.attrs.iter().find(|a| a.uri == NS_XML && a.local == "lang").map(|a| a.value.clone());
                items.push(Item { lang, inner, value });
            }
            _ => return opaque,
        }
    }
    let value = match kind {
        ArrKind::Alt => items.iter().find(|i| i.lang.as_deref() == Some("x-default")).or(items.first()).map(|i| i.value.clone()).unwrap_or_default(),
        _ => items.iter().map(|i| i.value.as_str()).collect::<Vec<_>>().join("; "),
    };
    let cont_range = cont.open.start..cont.close.as_ref().map_or(cont.open.end, |x| x.end);
    let cont_inner = cont.close.as_ref().map(|x| cont.open.end..x.start);
    (value, Form::Array { el: whole, kind, cont: cont_range, cont_inner, cont_name: cont.qname.clone(), items })
}

/// Locate the `rdf:RDF` element within the first 4 levels of the parsed XML tree.
pub(super) fn find_rdf(el: &El, depth: usize) -> Option<&El> {
    if el.uri == NS_RDF && el.local == "RDF" {
        return Some(el);
    }
    if depth >= 4 {
        return None;
    }
    el.kids.iter().find_map(|k| if let Kid::El(e) = k { find_rdf(e, depth + 1) } else { None })
}

/// Walk all `rdf:Description` blocks under `rdf:RDF` to collect properties and the first insertion target.
pub(super) fn collect(s: &str, root: &El) -> (Vec<Prop>, Option<Target>) {
    let mut props = Vec::new();
    let mut target = None;
    let Some(rdf) = find_rdf(root, 0) else { return (props, target) };
    for k in &rdf.kids {
        let Kid::El(d) = k else { continue };
        if !(d.uri == NS_RDF && d.local == "Description") {
            continue;
        }
        if target.is_none() {
            target = Some(Target { open: d.open.clone(), close: d.close.clone(), qname: d.qname.clone(), scope: d.scope.clone() });
        }
        for a in &d.attrs {
            if a.qname == "xmlns" || a.qname.starts_with("xmlns:") || a.uri.is_empty() || a.uri == NS_RDF || a.uri == NS_XML {
                continue;
            }
            props.push(Prop {
                ns: a.uri.clone(),
                name: a.local.clone(),
                value: a.value.clone(),
                form: Form::Attr { full: a.full.clone(), inner: a.inner.clone(), quote: a.quote },
            });
        }
        for k in &d.kids {
            let Kid::El(c) = k else { continue };
            if c.uri == NS_RDF || c.uri.is_empty() {
                continue;
            }
            let (value, form) = classify(s, c);
            props.push(Prop { ns: c.uri.clone(), name: c.local.clone(), value, form });
        }
    }
    (props, target)
}
