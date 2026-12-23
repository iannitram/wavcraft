//! Episode Check's findings belong to the document it scanned: they are not shown against another
//! one, and are still there on going back.

use super::ux_close_tests::until;
use super::ux_probe_tests::{Scratch, settle, with_tone};
use super::*;

#[test]
fn findings_are_shown_only_on_the_document_scanned() {
    let scratch = Scratch::new("check-here");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file while it runs");
    until(&mut app, |a| !a.check_run.running() && a.rebuilding.is_none());
    settle(&mut app);
    assert!(app.check_run.report_for(app.doc_id).is_none());
    assert!(app.control_request("CHECK state", &ctx).contains("findings=0 stale=0"));
    assert!(app.control_request("CHECK list", &ctx).starts_with("ERR"));
    assert_eq!(app.goto_finding(true), Err("no findings to go to".to_string()));

    // Closing the other document leaves the report alone.
    app.remove_current();
    settle(&mut app);
    assert!(app.check_run.report_for(app.doc_id).is_some(), "there on going back");
    assert!(app.control_request("CHECK state", &ctx).contains("stale=0"));
}
