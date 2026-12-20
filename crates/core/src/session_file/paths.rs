use std::path::{Path, PathBuf};

use soundcraft_model::SourceId;

use super::MAX_UPS;

/// `target` as a `/`-separated path from the folder `base` (both absolute and normal), or `None`
/// when they share no root (another drive) or the way is more than [`MAX_UPS`] folders up.
pub fn relative_path(base: &Path, target: &Path) -> Option<String> {
    let b: Vec<_> = base.components().collect();
    let t: Vec<_> = target.components().collect();
    let common = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if common == 0 || b.len() - common > MAX_UPS {
        return None;
    }
    let mut parts: Vec<&str> = vec![".."; b.len() - common];
    for c in &t[common..] {
        match c {
            std::path::Component::Normal(s) => parts.push(s.to_str()?),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A stored path as a real one: absolute stays, relative is taken from the session's folder.
pub fn resolve_path(session_dir: &Path, stored: &str) -> PathBuf {
    let p = Path::new(stored);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let mut out = session_dir.to_path_buf();
    for part in stored.split(['/', '\\']).filter(|s| !s.is_empty() && *s != ".") {
        if part == ".." {
            out.pop();
        } else {
            out.push(part);
        }
    }
    out
}

pub(super) fn media_name(id: SourceId, name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    format!("{}-{}.wav", id.0, if clean.is_empty() { "audio".into() } else { clean })
}
