//! Effect registry, Invert action, selection/channel scoping, repeat, cancel, and empty doc tests.

use super::*;

#[test]
fn the_registry_lists_invert_and_the_action_table_finds_it() {
    assert!(effects::all().iter().any(|e| e.id() == "invert" && e.name() == "Invert"));
    let a = by_name("effect.invert").unwrap();
    assert_eq!(a.menu, "Invert");
    assert_eq!(action(a.id).name, "effect.invert");
    assert!(all_actions().any(|x| x.id == a.id));
    // The fixed table is untouched; effects come through all_actions() and by_name().
    assert!(TABLE.iter().all(|t| !t.name.starts_with("effect.")));
    let mut names: Vec<_> = all_actions().map(|a| a.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all_actions().count(), "action names are unique");
}

#[test]
fn invert_flips_the_selection_only_and_the_undo_step_is_named_for_the_effect() {
    let tmp = TempDir::new("sel");
    let mut e = editor(&tmp.0, &stereo(1000));
    let before = now(&e);
    let out = e.run(invert(), 100..200).unwrap();
    assert!(out.doc_changed);
    assert_eq!(out.selection, 100..200);
    assert_eq!(e.history.undo_label(), Some("Invert"));
    assert_eq!(e.label(ActionId::Undo), "Undo Invert");
    let after = now(&e);
    for c in 0..2 {
        for k in 0..1000 {
            let want = if (100..200).contains(&k) { -before[c][k] } else { before[c][k] };
            assert_eq!(after[c][k], want, "ch {c} frame {k}");
        }
    }
    e.run(ActionId::Undo, 100..200).unwrap();
    assert_eq!(now(&e), before);
}

#[test]
fn with_nothing_selected_the_whole_file_is_processed() {
    let tmp = TempDir::new("whole");
    let mut e = editor(&tmp.0, &stereo(3000));
    let before = now(&e);
    let out = e.run(invert(), 500..500).unwrap();
    assert!(out.doc_changed);
    let after = now(&e);
    for c in 0..2 {
        assert!(after[c].iter().zip(&before[c]).all(|(a, b)| *a == -*b));
    }
}

#[test]
fn only_the_enabled_channels_are_processed() {
    let tmp = TempDir::new("chan");
    let mut e = editor(&tmp.0, &stereo(2000));
    let before = now(&e);
    e.run(ActionId::LeftChannel, 0..0).unwrap();
    e.run(invert(), 0..2000).unwrap();
    let after = now(&e);
    assert!(after[0].iter().zip(&before[0]).all(|(a, b)| *a == -*b), "left inverted");
    assert_eq!(after[1], before[1], "right untouched");
}

#[test]
fn invert_twice_is_the_original_and_works_across_blocks() {
    let tmp = TempDir::new("twice");
    let frames = BLOCK_FRAMES * 2 + 17;
    let mut e = editor(&tmp.0, &stereo(frames));
    let before = now(&e);
    e.run(invert(), 10..frames as u64 - 10).unwrap();
    e.run(invert(), 10..frames as u64 - 10).unwrap();
    assert_eq!(now(&e), before);
    assert_eq!(e.history.current().len_frames(), frames as u64);
}

#[test]
fn repeat_last_command_repeats_an_effect() {
    let tmp = TempDir::new("repeat");
    let mut e = editor(&tmp.0, &stereo(1000));
    let before = now(&e);
    e.run(invert(), 0..100).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Invert");
    e.run(ActionId::RepeatLast, 0..100).unwrap();
    assert_eq!(now(&e), before, "the repeat inverted the same range back");
}

#[test]
fn a_cancelled_run_changes_nothing() {
    let tmp = TempDir::new("cancel");
    let e = editor(&tmp.0, &stereo(1000));
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let inv = effects::find("invert").unwrap();
    let r = effects::apply(
        inv,
        &effects::Params::defaults(inv),
        e.history.current(),
        0..1000,
        wavcraft_core::ChannelMask::ALL,
        Crossfades::NONE,
        &cancel,
    );
    assert!(matches!(r, Err(wavcraft_core::EditError::Cancelled)));
}

#[test]
fn an_empty_document_is_refused_by_enabled() {
    let tmp = TempDir::new("empty");
    let e = editor(&tmp.0, &[vec![], vec![]]);
    assert!(!e.enabled(invert(), &(0..0)));
}
