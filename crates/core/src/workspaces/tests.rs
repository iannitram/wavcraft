use super::*;
use crate::panels::{DockSide, Layout, PanelSet};
use std::path::PathBuf;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-ws-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn moved(id: &str, zone: DockSide) -> Snapshot {
    let (mut set, mut layout) = (PanelSet::default(), Layout::default());
    layout.move_to(id, zone, None).unwrap();
    set.set("selection", false);
    Snapshot::capture(&set, &layout)
}

#[test]
fn default_is_built_in_and_protected() {
    let dir = tmp("default");
    let mut w = Workspaces::new(Some(dir.clone()), "nope");
    assert_eq!(w.current(), DEFAULT);
    assert_eq!(w.names(), BUILTIN.to_vec());
    assert!(w.save("default", &Snapshot::builtin()).is_err());
    assert!(w.save(" DEFAULT ", &Snapshot::builtin()).is_err());
    assert!(w.delete("Default").is_err());
    assert!(w.delete("default").is_err());
    assert!(!w.is_modified(&Snapshot::builtin()));
    assert_eq!(w.snapshot_of("DEFAULT").unwrap(), Snapshot::builtin());
    assert!(!dir.exists(), "the built-in workspace writes nothing");
}

#[test]
fn the_built_in_workspaces_differ_and_cannot_be_changed() {
    let dir = tmp("builtin");
    let mut w = Workspaces::new(Some(dir.clone()), "recording");
    assert_eq!(w.current(), "Recording", "a built-in is remembered between runs");
    let snaps: Vec<Snapshot> = BUILTIN.iter().map(|b| w.snapshot_of(b).unwrap()).collect();
    for (i, a) in snaps.iter().enumerate() {
        assert!(snaps[i + 1..].iter().all(|b| a != b), "built-ins {} must differ", BUILTIN[i]);
    }
    assert_eq!(snaps[0], Snapshot::capture(&PanelSet::default(), &Layout::default()));
    // Different visibility as well as different arrangement.
    let shown = |n: &str, id: &str| w.snapshot_of(n).unwrap().restore().0.is_shown(id);
    assert!(shown("Default", "spectral") && !shown("Recording", "spectral") && !shown("Repair", "waveform"));
    let zone = |n: &str, id: &str| w.snapshot_of(n).unwrap().restore().1.zone_of(id);
    assert_eq!(
        (zone("Default", "history"), zone("Editing", "history"), zone("Repair", "history")),
        (Some(DockSide::Right), Some(DockSide::Left), Some(DockSide::Bottom))
    );
    // The default workspace keeps Selection/View below the editor.
    assert_eq!(zone("Default", "selection"), Some(DockSide::Bottom));
    for b in BUILTIN {
        assert!(is_builtin(&b.to_uppercase()));
        assert!(w.save(&b.to_lowercase(), &snaps[0]).is_err(), "{b} can't be replaced");
        assert!(w.delete(b).is_err(), "{b} can't be deleted");
        // Reset gives back the built-in state; a change shows as modified.
        assert_eq!(w.reset(Some(b)).unwrap(), w.snapshot_of(b).unwrap());
        assert!(!w.is_modified(&w.snapshot_of(b).unwrap()));
        assert_eq!(w.current(), b);
    }
    assert!(w.is_modified(&moved("history", DockSide::Left)));
    // Every built-in keeps the Editor shown.
    assert!(snaps.iter().all(|s| s.restore().0.is_shown("editor")));
    assert!(!dir.exists(), "built-in workspaces write nothing");
}

#[test]
fn names_are_checked_and_tidied() {
    assert_eq!(clean_name("  Mix   down ").unwrap(), "Mix down");
    assert!(clean_name("").is_err() && clean_name("   ").is_err());
    assert!(clean_name("a/b").is_err() && clean_name("..").is_err() && clean_name("x=y").is_err());
    assert!(clean_name(&"x".repeat(41)).is_err());
    assert!(clean_name(&"x".repeat(40)).is_ok());
}

#[test]
fn save_switch_reset_delete_and_persistence() {
    let dir = tmp("cycle");
    let mut w = Workspaces::new(Some(dir.clone()), "");
    let a = moved("history", DockSide::Left);
    let b = moved("history", DockSide::Bottom);
    assert_eq!(w.save("Edit", &a).unwrap(), "Edit");
    assert_eq!(w.save("Mix down", &b).unwrap(), "Mix down");
    assert_eq!(w.current(), "Mix down");
    assert_eq!(w.names(), vec!["Default", "Editing", "Recording", "Repair", "Edit", "Mix down"]);
    assert!(!w.is_modified(&b) && w.is_modified(&a));

    assert_eq!(w.switch("edit").unwrap(), a);
    assert_eq!(w.current(), "Edit");
    let (set, layout) = a.restore();
    assert_eq!(layout.zone_of("history"), Some(DockSide::Left));
    assert!(!set.is_shown("selection"));
    // A change, then reset: back to the saved state.
    assert!(w.is_modified(&Snapshot::builtin()));
    assert_eq!(w.reset(None).unwrap(), a);
    assert_eq!(w.reset(Some("Mix down")).unwrap(), b);
    assert_eq!(w.current(), "Mix down");
    // Delete: not the current one, not an unknown one.
    assert!(w.delete("Mix down").is_err());
    assert!(w.delete("nothing").is_err());
    w.delete("edit").unwrap();
    assert_eq!(w.names(), vec!["Default", "Editing", "Recording", "Repair", "Mix down"]);
    assert!(w.switch("edit").is_err());
    // A fresh process (a restart) sees the same.
    let w2 = Workspaces::new(Some(dir.clone()), "Mix down");
    assert_eq!(w2.current(), "Mix down");
    assert_eq!(w2.snapshot_of("mix down").unwrap(), b);
    assert_eq!(Workspaces::new(Some(dir.clone()), "edit").current(), DEFAULT);
    // Saving again under the same name replaces it.
    let mut w3 = w2.clone();
    w3.save("MIX DOWN", &a).unwrap();
    assert_eq!(w3.names(), vec!["Default", "Editing", "Recording", "Repair", "MIX DOWN"]);
    assert_eq!(w3.snapshot_of("mix down").unwrap(), a);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_a_folder_nothing_is_saved() {
    let mut w = Workspaces::new(None, "x");
    assert!(w.save("A", &Snapshot::builtin()).unwrap_err().contains("no settings folder"));
    assert_eq!(w.names(), BUILTIN.to_vec());
}

#[test]
fn a_damaged_file_is_not_a_workspace() {
    let dir = tmp("damaged");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("junk.workspace"), "\u{0}\u{1} not a workspace").unwrap();
    std::fs::write(
        dir.join("odd.workspace"),
        "name = Odd\npanel_layout = left:history,moon:x,history\nzone_sizes = ,,\nhidden_panels = ghost,selection\n",
    )
    .unwrap();
    let w = Workspaces::new(Some(dir.clone()), "odd");
    assert_eq!(w.names(), vec!["Default", "Editing", "Recording", "Repair", "Odd"]);
    let (set, layout) = w.snapshot_of("odd").unwrap().restore();
    assert!(!set.is_shown("selection") && layout.zone_of("history") == Some(DockSide::Left));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn report_has_current_modified_and_list() {
    let dir = tmp("report");
    let mut w = Workspaces::new(Some(dir.clone()), "");
    w.save("Two words", &moved("history", DockSide::Left)).unwrap();
    assert_eq!(w.report(&moved("history", DockSide::Left)), "current=Two_words modified=0 workspaces=Default|Editing|Recording|Repair|Two_words");
    assert!(w.report(&Snapshot::builtin()).contains("modified=1"));
    let _ = std::fs::remove_dir_all(dir);
}
