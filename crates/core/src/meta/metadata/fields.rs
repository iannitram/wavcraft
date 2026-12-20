//! Metadata field identifiers, line escaping, and pattern validation.

/// The fields `META get|set` and the panel know, in the panel's order.
pub const FIELDS: [&str; 14] = [
    "description",
    "originator",
    "originator_reference",
    "origination_date",
    "origination_time",
    "time_reference",
    "coding_history",
    "title",
    "artist",
    "comment",
    "date",
    "genre",
    "copyright",
    "software",
];

/// The RIFF INFO tag a field name stands for: the friendly names above, or `INFO.XXXX` for any
/// four-character tag.
pub(super) fn info_id(field: &str) -> Option<[u8; 4]> {
    match field {
        "title" => Some(*b"INAM"),
        "artist" => Some(*b"IART"),
        "comment" => Some(*b"ICMT"),
        "date" => Some(*b"ICRD"),
        "genre" => Some(*b"IGNR"),
        "copyright" => Some(*b"ICOP"),
        "software" => Some(*b"ISFT"),
        _ => {
            let id: [u8; 4] = field.strip_prefix("INFO.")?.as_bytes().try_into().ok()?;
            id.iter().all(|c| c.is_ascii_alphanumeric() || *c == b' ').then_some(id)
        }
    }
}

/// `chname.N` (N counts from 1) to a channel index.
pub(super) fn chname_index(field: &str) -> Option<usize> {
    field.strip_prefix("chname.")?.parse::<usize>().ok()?.checked_sub(1)
}

/// `\r` and `\n` as the two characters `\r`, `\n` (one line for the control channel).
pub fn escape_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out
}

/// The inverse of [`escape_lines`].
pub fn unescape_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Returns whether `s` matches a byte pattern (`b'd'` for ASCII digits, literal byte otherwise).
pub(super) fn is_pattern(s: &str, pattern: &[u8]) -> bool {
    s.len() == pattern.len() && s.bytes().zip(pattern).all(|(c, p)| if *p == b'd' { c.is_ascii_digit() } else { c == *p })
}
