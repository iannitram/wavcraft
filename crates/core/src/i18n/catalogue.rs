use std::collections::HashMap;

/// The English source catalogue.
pub(super) const EN: &str = include_str!("../../i18n/en.txt");

/// The code of the source language.
pub const ENGLISH: &str = "en";
/// The code of the pseudo-locale.
pub const PSEUDO: &str = "pseudo";

/// A built-in language: its code and, except for the generated pseudo-locale, its file.
/// To add one: put `i18n/<code>.txt` beside `en.txt`, list it here and add `language.<code>`
/// to `en.txt`.
pub const LANGUAGES: &[(&str, Option<&str>)] = &[(ENGLISH, Some(EN)), (PSEUDO, None)];

/// The language codes the app offers, in menu order.
pub fn language_codes() -> Vec<&'static str> {
    LANGUAGES.iter().map(|(c, _)| *c).collect()
}

/// Whether `code` names a built-in language.
pub fn is_language(code: &str) -> bool {
    LANGUAGES.iter().any(|(c, _)| *c == code)
}

/// The keys and texts of one catalogue file: `key = text` per line, `#` for comments.
pub fn parse(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

/// The pseudo-locale form of `text`: vowels and a few consonants accented, about a third longer
/// (`~` padding, as translations often are), in brackets so a clipped end shows. `{n}` blanks
/// are left alone.
pub fn pseudo(text: &str) -> String {
    let mut out = String::from("[");
    let (mut letters, mut in_blank) = (0usize, false);
    for c in text.chars() {
        match c {
            '{' => in_blank = true,
            '}' => in_blank = false,
            _ => {}
        }
        if in_blank || c == '}' {
            out.push(c);
            continue;
        }
        if c.is_alphabetic() {
            letters += 1;
        }
        out.push(match c {
            'a' => 'á',
            'e' => 'é',
            'i' => 'í',
            'o' => 'ó',
            'u' => 'ú',
            'y' => 'ý',
            'c' => 'ç',
            'n' => 'ñ',
            's' => 'š',
            'z' => 'ž',
            'A' => 'Á',
            'E' => 'É',
            'I' => 'Í',
            'O' => 'Ó',
            'U' => 'Ú',
            other => other,
        });
    }
    out.extend(std::iter::repeat_n('~', letters / 3));
    out.push(']');
    out
}

/// Fill `{0}`, `{1}`, … in `template` with `args` (a blank with no argument stays as written).
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = template.to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), a);
    }
    out
}
