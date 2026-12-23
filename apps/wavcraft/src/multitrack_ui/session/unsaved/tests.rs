//! The New Multitrack Session dialog is not modal: a change made behind it is asked about on OK.

use super::{MtView, Replace};

#[test]
fn ok_asks_before_replacing_a_session_changed_behind_the_dialog() {
    let mut view = MtView::default();
    view.ensure_session();
    view.request_new_session();
    let tracks = |view: &MtView| view.mt.as_ref().expect("a session").track_count();
    let start = tracks(&view);
    let d = view.dialog.as_mut().expect("the dialog is up");
    (d.name, d.folder) = ("Next".to_string(), String::new());
    view.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");

    view.confirm_new_session();
    assert_eq!(tracks(&view), start + 1, "the changed session is still there");
    assert_eq!(view.replacing, Some(Replace::NewSession));

    // Don't Save: the dialog keeps what was typed, and OK goes through.
    view.replacing = None;
    view.open_dialog();
    assert_eq!(view.dialog.as_ref().map(|d| d.name.as_str()), Some("Next"));
    view.confirm_new_session();
    assert!(view.replacing.is_none() && view.dialog.is_none(), "{:?}", view.message);
    assert_eq!(view.session_name(), "Next");
}
