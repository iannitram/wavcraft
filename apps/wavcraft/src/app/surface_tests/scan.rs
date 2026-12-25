//! Reads the app's source for the menus, windows and right-click menus it draws.

use std::path::{Path, PathBuf};

use wavcraft_core::i18n::tr;

use crate::menus::bar::BAR_NAMES;

/// Folders that only draw surfaces a release build leaves out (M5).
const OUT_OF_V1: &[&str] = &["multitrack_ui", "mt_rack", "batch_panel", "cd_ui", "video", "diagnostics_panel", "mixpaste"];
/// The right-click menus of app.rs that `Menu` does not name, in the order they are written.
const APP_CONTEXT: &[&str] = &["files_row", "files_row", "panel_tab", "history", "history_row", "status", "zoom_preset", "editor", "ruler"];

/// Every `.rs` file under `dir` that is not a test or out of v1.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if path.is_dir() {
            if !OUT_OF_V1.contains(&name.as_str()) && !name.ends_with("tests") {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

/// What follows each `call` in `text`, up to the end of its first argument.
fn arguments<'a>(text: &'a str, call: &'a str) -> impl Iterator<Item = &'a str> {
    text.split(call).skip(1).map(|rest| {
        let rest = rest.trim_start();
        match rest.strip_prefix('"') {
            Some(literal) => &rest[..literal.find('"').map_or(rest.len(), |end| end + 2)],
            None => &rest[..rest.find([',', '\n']).unwrap_or(rest.len())],
        }
    })
}

/// The literal or translated text of an argument, if it is one.
fn text_of(argument: &str) -> Option<String> {
    if let Some(key) = argument.strip_prefix("tr(\"") {
        return key.split_once('"').map(|(key, _)| tr(key));
    }
    argument.strip_prefix('"').and_then(|a| a.strip_suffix('"')).map(String::from)
}

/// `menu:`, `window:` and `context:` keys. Anything the scan cannot name fails the test.
pub(super) fn source_keys() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut keys = Vec::new();
    let mut context_sites = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let name = file.strip_prefix(&root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        // Test modules written inside a file draw nothing the app shows.
        let text = text.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or_default();
        let openers = [".menu_button(", "menu_keys::bar_menu(ui, ", "menu_scroll::submenu(ui, "];
        for argument in openers.iter().flat_map(|opener| arguments(text, opener)) {
            if let Some(bar) = argument.strip_prefix("menus::bar::") {
                let constant = bar.split('.').next().unwrap_or("");
                let entry = BAR_NAMES.iter().find(|(n, _)| *n == constant).map(|(_, e)| *e);
                assert!(entry.is_some(), "{name}: unknown menu {constant}");
                keys.extend(entry.filter(|e| e.offered_in(true)).map(|e| format!("menu:{}", e.label().trim_end_matches('…'))));
            } else if let Some(label) = text_of(argument) {
                // "Clip" is the Multitrack editor's menu.
                keys.extend((label != "Clip").then(|| format!("menu:{label}")));
            } else {
                // menu_keys::bar_menu and menu_scroll::submenu pass their caller's label on.
                let passed_on = argument == "label.into()" && ["menu_keys/mod.rs", "app/menu_scroll.rs"].contains(&name.as_str());
                assert!(argument == "*group" || passed_on, "{name}: the inventory cannot name the menu {argument}");
            }
        }
        // `dialog/mod.rs` makes the window of every `Dialog`: the titles are read where those are made.
        let raw = arguments(text, "Window::new(").filter(|_| name != "dialog/mod.rs");
        for argument in raw.chain(arguments(text, " Dialog::new(")) {
            match text_of(argument) {
                Some(title) => keys.extend((title != "Mix Paste").then(|| format!("window:{title}"))),
                // The effect and generator dialogs: listed from their registries.
                None => assert!(
                    name == "effect_dialog/ui.rs" && argument.starts_with("title)"),
                    "{name}: the inventory cannot name the window {argument}"
                ),
            }
        }
        context_sites.extend((0..text.matches(".context_menu(").count()).map(|_| name.clone()));
    }
    assert_eq!(context_sites, vec!["app.rs"; APP_CONTEXT.len()], "a right-click menu was added or removed: list it");
    keys.extend(APP_CONTEXT.iter().map(|c| format!("context:{c}")));
    keys
}
