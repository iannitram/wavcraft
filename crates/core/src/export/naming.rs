use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The longest file name stem we make, in characters.
const MAX_STEM: usize = 80;

/// `name` as a safe file name stem: letters, digits, space, `-`, `_`, `.`, `(`, `)` stay; anything
/// else (separators, `:`, `*`, control characters…) becomes `_`. Leading and trailing spaces and
/// dots go, the length is capped, a Windows device name (`CON`, `NUL`, `COM1`…) gets a `_` in
/// front, and an empty result is `untitled`.
pub fn sanitize_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') { c } else { '_' })
        .take(MAX_STEM * 2)
        .collect();
    out = out.trim_matches([' ', '.']).to_string();
    if out.chars().count() > MAX_STEM {
        out = out.chars().take(MAX_STEM).collect::<String>().trim_end_matches([' ', '.']).to_string();
    }
    if out.is_empty() {
        return "untitled".to_string();
    }
    let device = out.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.as_bytes()[3].is_ascii_digit());
    if reserved { format!("_{out}") } else { out }
}

/// Fill in a pattern. The values are sanitised first, then the whole result again, so neither a
/// marker's name nor the pattern can make a separator.
pub fn expand_pattern(pattern: &str, name: &str, index: usize, channel: &str, base: &str) -> String {
    let text = pattern
        .replace("{name}", &sanitize_name(name))
        .replace("{index}", &format!("{index:03}"))
        .replace("{channel}", &sanitize_name(channel))
        .replace("{base}", &sanitize_name(base));
    sanitize_name(&text)
}

/// The suffix for channel `i` of `count`: `L` and `R` for two, otherwise `C1`, `C2`… (1-based).
pub fn channel_suffix(i: usize, count: usize) -> String {
    match (count, i) {
        (2, 0) => "L".to_string(),
        (2, 1) => "R".to_string(),
        _ => format!("C{}", i + 1),
    }
}

/// `folder/stem.wav`, or `stem_2.wav`, `stem_3.wav`… when that exists or was just chosen.
pub(super) fn free_path(folder: &Path, stem: &str, taken: &mut HashSet<String>) -> PathBuf {
    let mut n = 1;
    loop {
        let file = if n == 1 { format!("{stem}.wav") } else { format!("{stem}_{n}.wav") };
        let key = file.to_lowercase();
        let path = folder.join(&file);
        if !taken.contains(&key) && std::fs::symlink_metadata(&path).is_err() {
            taken.insert(key);
            return path;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sanitised() {
        assert_eq!(sanitize_name("Verse 1/Intro"), "Verse 1_Intro");
        assert_eq!(sanitize_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(sanitize_name("a:b*c?d\"e<f>g|h\\i"), "a_b_c_d_e_f_g_h_i");
        assert_eq!(sanitize_name("  .. "), "untitled");
        assert_eq!(sanitize_name(""), "untitled");
        assert_eq!(sanitize_name("CON"), "_CON");
        assert_eq!(sanitize_name("com1.take"), "_com1.take");
        assert_eq!(sanitize_name("Café ré"), "Café ré");
        assert_eq!(sanitize_name("tab\there\nnl"), "tab_here_nl");
        assert!(sanitize_name(&"x".repeat(500)).chars().count() <= MAX_STEM);
    }

    #[test]
    fn patterns_fill_in_and_cannot_escape() {
        assert_eq!(expand_pattern("{index}-{name}", "Take/1", 7, "", "song"), "007-Take_1");
        assert_eq!(expand_pattern("{name}_{channel}", "song", 1, "L", "song"), "song_L");
        assert!(!expand_pattern("../{name}", "x", 1, "", "b").contains('/'));
    }

    #[test]
    fn channel_suffixes() {
        assert_eq!(channel_suffix(0, 2), "L");
        assert_eq!(channel_suffix(1, 2), "R");
        assert_eq!(channel_suffix(2, 6), "C3");
    }
}
