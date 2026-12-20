use std::collections::BTreeSet;

use super::catalogue::EN;
use super::*;

#[test]
fn a_key_the_language_lacks_falls_back_to_english() {
    let t = Translator::from_text("xx", "menu.file = Datei\n");
    assert_eq!(t.lookup("menu.file"), (Some("Datei"), false));
    assert_eq!(t.lookup("menu.edit"), (Some("Edit"), true), "English text, flagged as missing");
    assert_eq!(t.lookup("no.such.key"), (None, true));
    assert!(t.missing().contains(&"menu.edit".to_string()));
    assert!(!t.missing().contains(&"menu.file".to_string()));
}

#[test]
fn pseudo_accents_pads_brackets_and_keeps_blanks() {
    assert_eq!(pseudo("Save"), "[Sávé~]");
    let p = pseudo("Opening {0}… {1}%");
    assert!(p.starts_with('[') && p.ends_with(']'));
    assert!(p.contains("{0}") && p.contains("{1}"), "{p}");
    assert!(p.chars().count() > "Opening {0}… {1}%".chars().count());
    assert!(fill(&pseudo("Cursor {0}"), &["1.5"]).contains("1.5"));
}

#[test]
fn the_pseudo_locale_covers_every_english_key() {
    let t = Translator::builtin(PSEUDO);
    assert!(t.missing().is_empty());
    assert_ne!(t.lookup("menu.file").0, Some("File"));
}

#[test]
fn fill_replaces_numbered_blanks() {
    assert_eq!(fill("{1} before {0}", &["a", "b"]), "b before a");
    assert_eq!(fill("keeps {2}", &["a"]), "keeps {2}");
}

#[test]
fn the_english_file_has_no_duplicate_or_empty_entries() {
    let mut seen = BTreeSet::new();
    for line in EN.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (k, v) = line.split_once('=').unwrap_or((line, ""));
        assert!(seen.insert(k.trim().to_string()), "duplicate key {k}");
        assert!(!v.trim().is_empty(), "empty text for {k}");
    }
}

#[test]
fn every_action_in_the_table_has_its_menu_text_in_english() {
    let en = parse(EN);
    for a in crate::actions::TABLE {
        assert_eq!(en.get(&format!("action.{}", a.name)).map(String::as_str), Some(a.menu), "{}", a.name);
    }
}

/// Every key the code asks for is in the English file (a scan of the source for `tr("…")`
/// and `tr_args("…", …)`).
#[test]
fn every_key_used_in_the_code_exists_in_english() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let i18n_dir = root.join("crates/core/src/i18n");
    let mut files = Vec::new();
    for dir in ["crates/core/src", "apps/wavcraft/src"] {
        collect(&root.join(dir), &mut files);
    }
    assert!(files.iter().any(|f| f.ends_with("app.rs")), "the scan found the app source");
    let en = parse(EN);
    let mut used = 0;
    for f in files.iter().filter(|f| !f.starts_with(&i18n_dir)) {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for key in keys_in(&text) {
            used += 1;
            assert!(en.contains_key(&key), "{} uses key {key:?}, which i18n/en.txt lacks", f.display());
        }
    }
    assert!(used > 20, "found only {used} keys; the scan is not seeing the calls");
}

fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The string literals right after `tr(` / `tr_args(` (not part of a longer name).
fn keys_in(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for call in ["tr(\"", "tr_args(\""] {
        let mut rest = text;
        while let Some(i) = rest.find(call) {
            let before = rest[..i].chars().next_back();
            let after = &rest[i + call.len()..];
            if !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                && let Some(end) = after.find('"')
            {
                keys.push(after[..end].to_string());
            }
            rest = after;
        }
    }
    keys
}

#[test]
fn the_scan_reads_calls_and_skips_longer_names() {
    assert_eq!(keys_in("x(tr(\"a.b\"), tr_args(\"c\", &[]), str(\"no\"), mytr(\"no\"))"), ["a.b", "c"]);
}

#[test]
fn switching_language_changes_the_text_and_unknown_codes_are_refused() {
    assert!(set_language(PSEUDO));
    assert_eq!(language(), PSEUDO);
    assert_ne!(tr("menu.file"), "File");
    assert!(missing().is_empty());
    assert!(!set_language("klingon"));
    assert_eq!(language(), PSEUDO, "unchanged");
    assert_eq!(tr("no.such.key"), "no.such.key");
    assert_eq!(missing(), ["no.such.key"]);
    assert!(set_language(ENGLISH));
    assert_eq!(tr("menu.file"), "File");
}
