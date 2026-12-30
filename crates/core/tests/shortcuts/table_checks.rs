//! Whole-table conflict checks, platform spellings, parsing, and override tests.

use super::*;

#[test]
fn the_default_table_has_no_chord_on_two_commands() {
    let found = conflicts(BINDINGS);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(Keymap::new().check(), Ok(()));
}

#[test]
fn findings_shortcuts_resolve_next_and_previous() {
    let map = Keymap::new();
    assert_eq!(map.check(), Ok(()));
    assert_eq!(map.resolve_text("F6"), Ok(A(ActionId::CheckNext)));
    assert_eq!(map.resolve_text("Shift+F6"), Ok(A(ActionId::CheckPrev)));
}

// Catches: transcript shortcuts not resolving to their corresponding ActionId commands.
#[test]
fn transcript_shortcuts_resolve() {
    let map = Keymap::new();
    assert_eq!(map.check(), Ok(()));
    assert_eq!(map.resolve_text("Ctrl+F"), Ok(A(ActionId::TranscriptFind)));
    assert_eq!(map.resolve_text("Ctrl+G"), Ok(A(ActionId::TranscriptFindNext)));
    assert_eq!(map.resolve_text("Ctrl+Shift+G"), Ok(A(ActionId::TranscriptFindPrev)));
}

#[test]
fn tool_lasso_d_leaves_ctrl_d_alone() {
    assert_eq!(Keymap::new().resolve_text("Ctrl+D"), Ok(A(ActionId::DeselectAll)));
    assert_eq!(Keymap::new().resolve_text("D"), Ok(A(ActionId::ToolLasso)));
}

#[test]
fn f11_opens_convert_sample_type() {
    let map = Keymap::new();
    assert_eq!(map.resolve_text("F11"), Ok(A(ActionId::ConvertSampleType)));
    assert_eq!(map.resolve_text("Shift+T"), Ok(A(ActionId::ConvertSampleType)));
    let f11 = Shortcut::parse("F11");
    let on_f11: Vec<_> = BINDINGS.iter().filter(|b| Ok(b.chord) == f11).collect();
    assert_eq!(on_f11.len(), 1, "exactly one binding on F11");
    assert!(on_f11.iter().all(|b| b.command == A(ActionId::ConvertSampleType)));
}

#[test]
fn a_conflict_is_detected_and_named() {
    // Ctrl+Z on Redo as well as Undo: the check must say so.
    let two = [BINDINGS[4], wavcraft_core::shortcuts::Binding { command: A(ActionId::Redo), chord: BINDINGS[4].chord }];
    assert_eq!(conflicts(&two).len(), 1);
    // The same command twice on one chord is not a conflict.
    assert!(conflicts(&[BINDINGS[4], BINDINGS[4]]).is_empty());
}

#[test]
fn every_row_of_the_table_has_a_test_above() {
    assert_eq!(LISTED.len(), BINDINGS.len(), "a binding was added or removed without its test");
    let map = Keymap::new();
    for b in BINDINGS {
        let listed = LISTED.iter().any(|(text, cmd)| Shortcut::parse(text) == Ok(b.chord) && *cmd == b.command);
        assert!(listed, "{} on {} has no test", b.chord, b.command.name());
        assert_eq!(map.resolve(b.chord), Some(b.command));
    }
}

#[test]
fn every_default_shortcut_resolves_to_a_registered_action() {
    let ids: HashSet<_> = TABLE.iter().map(|a| a.id).collect();
    let map = Keymap::new();
    for b in BINDINGS {
        if let Command::Action(id) = b.command {
            assert!(ids.contains(&id), "{id:?} is not in the action table");
        }
        assert_eq!(map.resolve(b.chord), Some(b.command), "{} resolves", b.chord);
    }
}

#[test]
fn every_action_in_a_binding_exists_and_command_names_are_unique() {
    let ids: HashSet<_> = TABLE.iter().map(|a| a.id).collect();
    let mut names = HashSet::new();
    for b in BINDINGS {
        if let Command::Action(id) = b.command {
            assert!(ids.contains(&id), "{id:?} is not in the action table");
        }
    }
    for c in [Open, Save, SaveAs, Close, PlayStop, NoiseReductionDialog] {
        assert!(names.insert(c.name()));
        assert!(TABLE.iter().all(|a| a.name != c.name()), "{} clashes with an action name", c.name());
    }
}

#[test]
fn menus_show_the_first_chord_in_each_platforms_spelling() {
    let map = Keymap::new();
    assert_eq!(map.menu_text(A(ActionId::Undo), false), "Ctrl+Z");
    assert_eq!(map.menu_text(A(ActionId::Undo), true), "⌘Z");
    assert_eq!(map.menu_text(A(ActionId::Redo), false), "Ctrl+Shift+Z");
    assert_eq!(map.menu_text(SaveAs, true), "⇧⌘S");
    assert_eq!(map.menu_text(A(ActionId::Silence), false), "", "Audition has no key for Silence");
}

#[test]
fn chords_parse_in_any_case_and_order_and_bad_ones_are_refused() {
    assert_eq!(Shortcut::parse("shift+ctrl+z"), Shortcut::parse("Ctrl+Shift+Z"));
    assert_eq!(Shortcut::parse("Cmd+Z"), Shortcut::parse("Ctrl+Z"));
    assert_eq!(Shortcut::parse("space").map(|c| c.key), Ok("Space"));
    assert!(Shortcut::parse("Ctrl+Nonsense").is_err());
    assert!(Shortcut::parse("Hyper+Z").is_err());
    assert!(Shortcut::parse("").is_err());
    assert!(Keymap::new().resolve_text("Ctrl+Shift+Alt+F12").is_err(), "unbound");
}

#[test]
fn an_override_replaces_a_command_s_chords_and_frees_the_old_ones() {
    let new = Shortcut::parse("Ctrl+Alt+U").unwrap();
    let map = Keymap::with_overrides(&[(new, A(ActionId::Undo))]).unwrap();
    assert_eq!(map.resolve(new), Some(A(ActionId::Undo)));
    assert_eq!(map.resolve_text("Ctrl+Z"), Err("no command is bound to Ctrl+Z".to_string()));
    // Taking a chord another command has moves it; two overrides on one chord are refused.
    let taken = Shortcut::parse("Ctrl+X").unwrap();
    let map = Keymap::with_overrides(&[(taken, A(ActionId::Paste))]).unwrap();
    assert_eq!(map.resolve(taken), Some(A(ActionId::Paste)));
    assert!(map.chords(A(ActionId::Cut)).next().is_none());
    assert!(Keymap::with_overrides(&[(new, A(ActionId::Undo)), (new, A(ActionId::Redo))]).is_err());
}

#[test]
fn alt_5_toggles_match_loudness_panel() {
    let map = Keymap::new();
    assert_eq!(map.resolve_text("Alt+5"), Ok(A(ActionId::ToggleMatchPanel)));
    assert_eq!(actions::by_name("panel.match.toggle").map(|a| a.id), Some(ActionId::ToggleMatchPanel));
    let chord = Shortcut::parse("Alt+5");
    let rows: Vec<_> = BINDINGS.iter().filter(|b| Ok(b.chord) == chord).collect();
    assert_eq!(rows.len(), 1, "Alt+5 must be bound exactly once");
    assert_eq!(rows[0].command, A(ActionId::ToggleMatchPanel));
}
