use wavcraft_core::actions::{self, ActionId};

use crate::app::Tool;

use super::*;

fn names(entries: &[Entry]) -> Vec<&'static str> {
    entries.iter().filter_map(|e| if let Entry::Item(i) = e { Some(i.name) } else { None }).collect()
}

#[test]
fn menu_names_come_from_the_action_table() {
    for menu in [Menu::Editor, Menu::Ruler, Menu::History] {
        for e in menu.entries() {
            if let Entry::Item(Item { name, cmd: Cmd::Action(id), label }) = e {
                let a = actions::by_name(name).expect("every menu name is a table name");
                assert_eq!((a.id, a.menu), (id, label));
            }
        }
    }
}

#[test]
fn the_editor_menu_has_the_selection_commands() {
    let n = names(&Menu::Editor.entries());
    for want in ["edit.cut", "edit.copy", "edit.paste", "edit.delete", "edit.silence", "view.zoomToSelection"] {
        assert!(n.contains(&want), "{want} in {n:?}");
    }
}

#[test]
fn toolbar_has_the_common_commands_and_unique_names() {
    let n = names(&toolbar());
    for want in
        ["file.open", "file.save", "edit.undo", "edit.redo", "transport.playStop", "view.zoomIn", "view.zoomOut", "tool.timeSelection", "tool.hand"]
    {
        assert!(n.contains(&want), "{want} in {n:?}");
    }
    let mut sorted = n.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), n.len());
}

#[test]
fn the_toolbar_has_the_snapping_toggle() {
    let item = toolbar_item("view.snap.toggle").expect("Snapping toggle is on the toolbar");
    assert_eq!(item.cmd, Cmd::Action(ActionId::SnapToggle));
    assert_eq!(glyph(&item), "Snap");
}

#[test]
fn the_toolbar_has_the_spectral_toggle() {
    let item = toolbar_item("view.spectral.toggle").expect("Spectral toggle is on the toolbar");
    assert_eq!(item.cmd, Cmd::Action(ActionId::ViewSpectralToggle));
    assert_eq!(glyph(&item), "Spectral");
    let n = names(&toolbar());
    let snap = n.iter().position(|x| *x == "view.snap.toggle").expect("Snap is on the toolbar");
    assert_eq!(n.get(snap + 1), Some(&"view.spectral.toggle"));
}

#[test]
fn lookups_find_items_and_refuse_strangers() {
    assert_eq!(menu_item(Menu::Editor, "edit.copy").map(|i| i.cmd), Some(Cmd::Action(ActionId::Copy)));
    assert!(menu_item(Menu::Ruler, "edit.copy").is_none());
    assert_eq!(toolbar_item("tool.hand").map(|i| i.cmd), Some(Cmd::Tool(Tool::Hand)));
    assert!(Menu::by_name("nope").is_none());
}

#[test]
fn every_tool_entry_with_a_tool_is_on_the_toolbar() {
    let n = names(&toolbar());
    for t in TOOLS.iter().filter(|t| t.tool.is_some()) {
        assert!(n.contains(&t.name));
    }
    assert!(TOOLS.iter().any(|t| t.tool.is_none()), "planned tools are listed");
}

#[test]
fn the_lasso_is_on_the_toolbar() {
    assert_eq!(toolbar_item("tool.lasso").map(|i| i.cmd), Some(Cmd::Tool(Tool::Lasso)));
}

#[test]
fn e1_favorites_menu_lists_fade_in_and_fade_out() {
    assert_eq!(FAVORITES.len(), 2);
    assert_eq!(FAVORITES.iter().map(|f| f.label).collect::<Vec<_>>(), ["Fade In", "Fade Out"]);
    assert_eq!(FAVORITES.iter().map(|f| f.effect_id).collect::<Vec<_>>(), ["fade_in", "fade_out"]);
    for (f, want) in FAVORITES.iter().zip(["effect.fade_in", "effect.fade_out"]) {
        let a = favorite_action(f).expect("every favorite is a registered effect");
        assert_eq!(a.name, want);
        assert_eq!(a.menu, f.label);
        assert!(matches!(a.id, ActionId::Effect(_)));
    }
}

#[test]
fn toolbar_has_episode_check() {
    let item = toolbar_item("check.run").expect("Run Episode Check is on the toolbar");
    assert_eq!(item.label, "Run Episode Check");
    assert_eq!(item.cmd, Cmd::Action(ActionId::EpisodeCheck));
    assert_eq!(glyph(&item), "Check");
    let n = names(&toolbar());
    let check = n.iter().position(|x| *x == "check.run").expect("Check is on the toolbar");
    let zoom_out_full = n.iter().position(|x| *x == "view.zoomOutFull").expect("Fit is on the toolbar");
    assert!(check > zoom_out_full);
    let mut sorted = n.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), n.len());
}

#[test]
fn every_effect_has_one_place_in_the_effects_menu() {
    let mut seen = std::collections::HashSet::new();
    for (group, names) in EFFECT_GROUPS {
        for n in *names {
            assert!(seen.insert(*n), "{n} is in two submenus (last {group})");
            assert!(!EFFECTS_TOP.contains(n), "{n} is both at the top and in {group}");
        }
    }
    let rows: Vec<&str> = wavcraft_core::actions::all_actions().filter(|a| a.name.starts_with("effect.")).map(|a| a.name).collect();
    let unplaced: Vec<&&str> = rows.iter().filter(|n| !EFFECTS_TOP.contains(n) && effect_group(n).is_none()).collect();
    assert!(unplaced.is_empty(), "effects with no submenu (they land under Other): {unplaced:?}");
}

#[test]
fn effects_menu_has_episode_check() {
    let n = names(&effects_extra());
    assert_eq!(n, ["check.run"]);
    let item = effects_extra()
        .into_iter()
        .find_map(|e| {
            if let Entry::Item(i) = e
                && i.name == "check.run"
            {
                Some(i)
            } else {
                None
            }
        })
        .expect("Run Episode Check is in the extra Effects entries");
    assert_eq!(item.label, "Run Episode Check");
    assert_eq!(item.cmd, Cmd::Action(ActionId::EpisodeCheck));
}

/// menus-31: no Play button under the menu bar's, and no separator leads, trails or doubles.
#[test]
fn the_drawn_toolbar_has_no_play_and_no_stray_separator() {
    for podcast in [false, true] {
        let buttons = toolbar_buttons(podcast);
        assert!(!names(&buttons).contains(&"transport.playStop"));
        assert!(names(&buttons).contains(&"view.snap.toggle"));
        assert_eq!(names(&buttons).contains(&"view.spectral.toggle"), !podcast);
        assert!(buttons.first() != Some(&Entry::Sep) && buttons.last() != Some(&Entry::Sep));
        assert!(!buttons.windows(2).any(|w| w[0] == Entry::Sep && w[1] == Entry::Sep));
    }
}
