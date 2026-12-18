use std::collections::HashMap;

use super::catalogue::{EN, ENGLISH, LANGUAGES, PSEUDO, is_language, parse, pseudo};

/// One language's catalogue with English behind it.
pub struct Translator {
    code: String,
    strings: HashMap<String, String>,
    english: HashMap<String, String>,
}

impl Translator {
    /// A translator for the built-in language `code` (an unknown code gives English).
    pub fn builtin(code: &str) -> Translator {
        let english = parse(EN);
        let code = if is_language(code) { code } else { ENGLISH };
        let strings = match LANGUAGES.iter().find(|(c, _)| *c == code) {
            Some((_, Some(file))) => parse(file),
            _ if code == PSEUDO => english.iter().map(|(k, v)| (k.clone(), pseudo(v))).collect(),
            _ => english.clone(),
        };
        Translator { code: code.to_string(), strings, english }
    }

    /// A translator over a given catalogue text (tests, and languages not built in).
    pub fn from_text(code: &str, text: &str) -> Translator {
        Translator { code: code.to_string(), strings: parse(text), english: parse(EN) }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// The text for `key`: this language, else English, else `None`. The bool is true when the
    /// language lacked the key.
    pub fn lookup(&self, key: &str) -> (Option<&str>, bool) {
        match self.strings.get(key) {
            Some(t) => (Some(t), false),
            None => (self.english.get(key).map(String::as_str), true),
        }
    }

    /// English keys this language lacks, sorted.
    pub fn missing(&self) -> Vec<String> {
        let mut v: Vec<String> = self.english.keys().filter(|k| !self.strings.contains_key(*k)).cloned().collect();
        v.sort();
        v
    }
}
