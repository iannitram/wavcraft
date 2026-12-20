use super::*;

#[test]
fn a_release_shortcut_list_leaves_out_the_out_of_v1_commands() {
    let release: Vec<&str> = listed(true).map(|c| c.name()).collect();
    let debug: Vec<&str> = listed(false).map(|c| c.name()).collect();
    assert_eq!(debug.len(), Command::all().len());
    for n in ["diagnostics.declip", "diagnostics.declick", "diagnostics.autoClickRemover"] {
        assert!(!release.contains(&n) && debug.contains(&n), "{n}");
    }
    assert!(release.iter().all(|n| crate::v1::command_offered_in(true, n)), "{release:?}");
    assert!(release.contains(&"edit.delete") && release.contains(&"file.open"));
}
