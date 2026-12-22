//! The namespace prefixes in force at an element.

use std::collections::HashMap;
use std::sync::Arc;

/// The namespaces an element declares, and through `outer` those of the elements around it. Every
/// element shares its parent's scope unless it declares some itself: a copy for each would let a
/// packet of a few hundred kilobytes fill the memory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::xmp) struct Scope {
    outer: Option<Arc<Scope>>,
    /// Prefix (empty for the default namespace) and URI, as declared.
    declared: Vec<(String, String)>,
    /// Where each prefix is in `declared`.
    index: HashMap<String, usize>,
}

impl Scope {
    /// The scope inside an element that declares `declared`; `outer` itself when that is nothing.
    pub(super) fn nested(outer: &Arc<Scope>, declared: Vec<(String, String)>) -> Arc<Scope> {
        if declared.is_empty() {
            return outer.clone();
        }
        let index = declared.iter().enumerate().map(|(i, (p, _))| (p.clone(), i)).collect();
        Arc::new(Scope { outer: Some(outer.clone()), declared, index })
    }

    /// This scope and those around it, innermost first.
    fn chain(&self) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(self), |s| s.outer.as_deref())
    }

    /// The URI `prefix` stands for: the innermost declaration.
    pub(in crate::xmp) fn lookup(&self, prefix: &str) -> Option<&str> {
        self.chain().find_map(|s| s.index.get(prefix).and_then(|&i| s.declared.get(i))).map(|(_, u)| u.as_str())
    }

    /// A prefix bound to `uri` (not the default namespace), innermost and latest first.
    pub(in crate::xmp) fn prefix_of(&self, uri: &str) -> Option<&str> {
        self.chain().flat_map(|s| s.declared.iter().rev()).find(|(p, u)| !p.is_empty() && u == uri).map(|(p, _)| p.as_str())
    }
}
