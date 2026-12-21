//! Zoom action names, zoom-to-time presets, zoom-at-point actions, and keymap-driven tooltips.

use wavcraft_core::actions::{ActionId, TABLE, by_name};
use wavcraft_core::shortcuts::{Command, Keymap};

use super::{TempDir, editor, stereo};

#[test]
fn f19_zoom_actions_answer_to_their_panel_names_and_amplitude_zoom_is_bound() {
    assert_eq!(by_name("view.zoom.in").map(|a| a.id), Some(ActionId::ZoomIn));
    assert_eq!(by_name("view.zoom.out").map(|a| a.id), Some(ActionId::ZoomOut));
    assert_eq!(by_name("view.zoom.selection").map(|a| a.id), Some(ActionId::ZoomToSelection));
    assert_eq!(by_name("view.zoom.full").map(|a| a.id), Some(ActionId::ZoomOutFull));
    assert_eq!(by_name("view.zoom.ampIn").map(|a| a.id), Some(ActionId::ZoomAmpIn));
    assert_eq!(by_name("view.zoom.ampOut").map(|a| a.id), Some(ActionId::ZoomAmpOut));
    assert_eq!(by_name("view.zoom.ampReset").map(|a| a.id), Some(ActionId::ZoomAmpReset));
}

#[test]
fn f69_zoom_to_time_and_zoom_at_point_actions_are_named_and_need_a_file() {
    for n in 1..=5 {
        let a = by_name(&format!("view.zoom.preset.{n}")).unwrap();
        assert_eq!(wavcraft_core::actions::zoom_preset_slot(a.id), Some(n - 1));
    }
    assert_eq!(by_name("view.zoom.in_at_in").map(|a| a.id), Some(ActionId::ZoomInAtIn));
    assert_eq!(by_name("view.zoom.in_at_out").map(|a| a.id), Some(ActionId::ZoomInAtOut));
    assert_eq!(wavcraft_core::actions::zoom_preset_slot(ActionId::ZoomIn), None);
    let t = TempDir::new("f69-enabled");
    let e = editor(&t.0, &stereo(100));
    for id in [ActionId::ZoomInAtIn, ActionId::ZoomInAtOut, ActionId::ZoomPreset3] {
        assert!(e.enabled(id, &(0..0)), "{id:?}");
    }
}

/// A350: hover text carries the keys from the keymap, not a copy of them.
#[test]
fn a350_tooltips_name_every_key_of_the_action() {
    let keys = Keymap::new();
    let tip = |id: ActionId, label: &str, mac: bool| keys.tooltip(Command::Action(id), label, mac);
    assert_eq!(tip(ActionId::Undo, "Undo", false), "Undo (Ctrl+Z)");
    assert_eq!(tip(ActionId::Redo, "Redo", false), "Redo (Ctrl+Shift+Z, Ctrl+Y)");
    assert_eq!(tip(ActionId::Redo, "Redo", true), "Redo (⇧⌘Z, ⌘Y)");
    assert_eq!(tip(ActionId::Silence, "Silence", false), "Silence", "no keys: the label alone");
    assert_eq!(wavcraft_core::shortcuts::tooltip("Play", &[], false), "Play");
    // Every action with keys gets a tooltip that shows each of them.
    for a in TABLE {
        let chords: Vec<_> = keys.chords(Command::Action(a.id)).collect();
        let t = tip(a.id, a.menu, false);
        for k in chords {
            assert!(t.contains(&k.text(false)), "{t}");
        }
    }
}
