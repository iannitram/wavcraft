use super::super::Transcript;

/// The filler words the finder looks for by default.
pub const DEFAULT_FILLERS: [&str; 8] = ["um", "uh", "er", "erm", "ah", "hm", "hmm", "mm"];

/// Collapses a trailing run of one repeated character in `text` to a single character:
/// "uhhh" becomes "uh", while "um" and single-letter words are unchanged.
pub(super) fn collapse(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(last) = out.chars().next_back() {
        while out.chars().rev().nth(1) == Some(last) {
            out.pop();
        }
    }
    out
}

/// Returns the lowercase alphanumeric characters of `text` for case- and punctuation-insensitive comparison.
fn word_key(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Returns the normalized filler key for `text`: its [`word_key`] with trailing repeated letters collapsed.
/// For example, "Ummm," produces "um".
fn filler_key(text: &str) -> String {
    collapse(&word_key(text))
}

/// Returns the index of every word in `t` whose [`filler_key`] equals the key of any entry in `list`, in order.
/// Words containing only punctuation produce an empty key and never match.
pub fn fillers(t: &Transcript, list: &[&str]) -> Vec<usize> {
    let keys: Vec<String> = list.iter().map(|f| filler_key(f)).filter(|k| !k.is_empty()).collect();
    t.words
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            let k = filler_key(&w.text);
            !k.is_empty() && keys.contains(&k)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Returns the index of every word in `t` that repeats the immediately preceding word (the second word of each pair),
/// in order. Case and punctuation are ignored via [`word_key`]; punctuation-only words are never repeats.
pub fn repeats(t: &Transcript) -> Vec<usize> {
    t.words
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| {
            let k = word_key(&pair[0].text);
            !k.is_empty() && k == word_key(&pair[1].text)
        })
        .map(|(i, _)| i + 1)
        .collect()
}
