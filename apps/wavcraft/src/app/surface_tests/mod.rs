//! S6.2: every surface the code can show is in the capture list and in docs/design/surfaces.md.
// Test-only here, not on the `mod` line: source-reading tests cut app.rs at its first test attribute.
#![cfg(test)]

mod scan;

use std::collections::BTreeSet;

use wavcraft_core::panels::{self, PanelSet};

use super::{PrefPage, offered};
use crate::menus::{self, Menu};

const LIST: &str = include_str!("../../../../../tools/alpha/design-surfaces.tsv");
const DOC: &str = include_str!("../../../../../docs/design/surfaces.md");

/// Each row's id and the keys it covers.
fn rows(list: &str) -> Vec<(&str, Vec<&str>)> {
    let lines = list.lines().filter(|l| !l.starts_with('#') && !l.is_empty());
    lines
        .map(|l| {
            let mut cols = l.split('\t');
            (cols.next().unwrap_or(""), cols.nth(1).unwrap_or("").split('|').collect())
        })
        .collect()
}

/// What a release build can show, from the registry, the menu tables and the source.
fn required() -> BTreeSet<String> {
    let mut keys: BTreeSet<String> = ["toolbar", "view:waveform", "view:spectral", "face:studio", "face:podcast"].map(String::from).into();
    keys.extend(["state:empty", "state:busy", "state:error", "state:disabled"].map(String::from));
    let offered = PanelSet::for_build(true);
    for p in panels::REGISTRY.iter().filter(|p| offered.offers(p.id)) {
        keys.insert(format!("panel:{}", p.id));
        if panels::is_movable(p.id) {
            keys.insert(format!("float:{}", p.id));
        }
    }
    for menu in [Menu::Editor, Menu::Ruler, Menu::History] {
        // Exhaustive, so a new context menu cannot be added without a key here.
        let name = match menu {
            Menu::Editor => "editor",
            Menu::Ruler => "ruler",
            Menu::History => "history",
        };
        keys.insert(format!("context:{name}"));
    }
    let effects = wavcraft_core::effects::listed(true);
    keys.extend(effects.filter(|(_, e)| !e.parameters().is_empty()).map(|(_, e)| format!("effect:{}", e.id())));
    keys.extend(wavcraft_core::generate::all().iter().map(|g| format!("generate:{}", g.id())));
    keys.extend(offered::pref_pages(&PrefPage::ALL, true).into_iter().map(|p| format!("pref:{}", p.title())));
    let rows = crate::app::WaveApp::effects_menu_rows(true);
    for (group, _) in menus::EFFECT_GROUPS {
        let has_members = rows.iter().any(|a| menus::effect_group(a.name) == Some(*group));
        if has_members || matches!(*group, "Diagnostics" | "Noise Reduction / Restoration") {
            keys.insert(format!("menu:{group}"));
        }
    }
    let other = rows.iter().any(|a| !menus::EFFECTS_TOP.contains(&a.name) && menus::effect_group(a.name).is_none());
    // View > Language is drawn only when there is a language to choose.
    let languages = offered::languages(true).len() > 1;
    keys.extend(scan::source_keys().into_iter().filter(|k| (k != "menu:Other" || other) && (k != "menu:Language" || languages)));
    keys
}

/// What the lists miss: keys no row covers, and ids only one of the two lists has.
fn gaps(required: &BTreeSet<String>, list: &str, doc: &str) -> Vec<String> {
    let rows = rows(list);
    let documented: BTreeSet<&str> = doc.lines().filter_map(|l| l.strip_prefix("| `")?.split_once('`').map(|(id, _)| id)).collect();
    let listed: BTreeSet<&str> = rows.iter().map(|r| r.0).collect();
    let mut gaps: Vec<String> =
        required.iter().filter(|k| !rows.iter().any(|r| r.1.contains(&k.as_str()))).map(|k| format!("design-surfaces.tsv misses {k}")).collect();
    gaps.extend(listed.difference(&documented).map(|id| format!("surfaces.md misses {id}")));
    gaps.extend(documented.difference(&listed).map(|id| format!("design-surfaces.tsv misses {id}")));
    gaps
}

#[test]
fn the_inventory_and_the_capture_list_miss_no_surface() {
    let gaps = gaps(&required(), LIST, DOC);
    assert!(gaps.is_empty(), "{}", gaps.join("\n"));
}

#[test]
fn a_missing_line_is_named() {
    let without = |text: &str, start: &str| text.lines().filter(|l| !l.starts_with(start)).collect::<Vec<_>>().join("\n");
    let required = required();
    assert_eq!(gaps(&required, LIST, &without(DOC, "| `panel.history`")), ["surfaces.md misses panel.history"]);
    let found = gaps(&required, &without(LIST, "panel.history\t"), DOC);
    assert_eq!(found, ["design-surfaces.tsv misses panel:history", "design-surfaces.tsv misses panel.history"]);
}
