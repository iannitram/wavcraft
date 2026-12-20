//! AIFF `AUTH` chunk <-> Dublin Core creator mapping.

use crate::meta::Metadata;

/// An AIFF `AUTH` chunk (id, big-endian size, text, a pad byte when the size is odd) for `creator`.
pub fn auth_chunk(creator: &str) -> Vec<u8> {
    let body = creator.as_bytes();
    let mut v = b"AUTH".to_vec();
    v.extend_from_slice(&(body.len() as u32).to_be_bytes());
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

/// The author text in the body of an `AUTH` chunk (up to the first zero byte).
pub fn creator_from_auth(body: &[u8]) -> String {
    let end = body.iter().position(|&c| c == 0).unwrap_or(body.len());
    String::from_utf8_lossy(&body[..end]).trim().to_string()
}

/// The text an AIFF `AUTH` chunk should hold for this metadata: the Dublin Core creator, if any.
pub fn auth_for(meta: &Metadata) -> Option<String> {
    meta.get("xmp_creator").filter(|c| !c.is_empty())
}

/// Read an `AUTH` body into the Dublin Core creator, unless the packet already has one (the
/// packet wins). Returns whether the creator was set.
pub fn creator_from_auth_into(meta: &mut Metadata, auth_body: &[u8]) -> Result<bool, String> {
    let a = creator_from_auth(auth_body);
    if a.is_empty() || auth_for(meta).is_some() {
        return Ok(false);
    }
    meta.set("xmp_creator", &a)?;
    Ok(true)
}
