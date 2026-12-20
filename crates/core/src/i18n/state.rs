use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use super::catalogue::{ENGLISH, fill, is_language};
use super::translator::Translator;

struct State {
    translator: Translator,
    /// Keys already logged as missing (log once).
    logged: BTreeSet<String>,
    /// Keys looked up that no catalogue has at all.
    unknown: BTreeSet<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = guard.get_or_insert_with(|| State { translator: Translator::builtin(ENGLISH), logged: BTreeSet::new(), unknown: BTreeSet::new() });
    f(state)
}

/// Switch the interface language. False (nothing changed) for a code that is not built in.
pub fn set_language(code: &str) -> bool {
    if !is_language(code) {
        return false;
    }
    with_state(|s| {
        s.translator = Translator::builtin(code);
        s.logged.clear();
    });
    true
}

/// The current language's code.
pub fn language() -> String {
    with_state(|s| s.translator.code().to_string())
}

/// The text for `key` in the current language. A key the language lacks gives the English text
/// and is logged once; a key nobody has gives the key itself.
pub fn tr(key: &str) -> String {
    with_state(|s| {
        let (text, lacked) = s.translator.lookup(key);
        let text = text.map(str::to_string);
        if lacked && s.logged.insert(key.to_string()) {
            if text.is_none() {
                s.unknown.insert(key.to_string());
            }
            log::warn!(target: "wavcraft", "i18n: no text for key {key:?} in language {:?}; {}", s.translator.code(), if text.is_some() { "using English" } else { "showing the key" });
        }
        text.unwrap_or_else(|| key.to_string())
    })
}

/// [`tr`] with `{0}`, `{1}`, … filled from `args`.
pub fn tr_args(key: &str, args: &[&str]) -> String {
    fill(&tr(key), args)
}

/// Keys missing in the current language: English keys it lacks, and keys the code asked for that
/// no catalogue has. Sorted.
pub fn missing() -> Vec<String> {
    with_state(|s| {
        let mut v: BTreeSet<String> = s.translator.missing().into_iter().collect();
        v.extend(s.unknown.iter().cloned());
        v.into_iter().collect()
    })
}
