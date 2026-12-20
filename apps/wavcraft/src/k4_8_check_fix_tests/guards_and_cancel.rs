//! K4.8 tests covering busy guards, panel-verb parity, and delete-fix cancellation.

use super::*;

#[test]
fn a_second_fix_or_a_job_is_refused_while_one_runs_and_the_panel_rows_match_the_verb() {
    // Catches: a second CHECK fix (or one during another job or a rebuild) starting a second worker,
    // and the panel's row i meaning another row than `CHECK fix i`.
    if ran_in_silent_child(module_path!(), "a_second_fix_or_a_job_is_refused_while_one_runs_and_the_panel_rows_match_the_verb") {
        return;
    }
    let mut app = checked(&scratch("busy"));
    let all = rows(&mut app);
    let labels = app.check_run.report().map(check_fix::fix_labels).expect("a report");
    assert_eq!(labels.len(), all.len());
    for (i, row) in all.iter().enumerate() {
        // The panel shows a button on row i exactly when `CHECK fix i` has a fix for it.
        let has_fix = matches!(row.0.as_str(), "DC offset" | "Dead air" | "Clipping" | "True peak");
        assert_eq!(labels[i].is_some(), has_fix, "row {i} {row:?}");
    }
    let dc = row_of(&mut app, "DC offset");
    assert!(labels[dc].is_some());
    let busy = "ERR wait for the current job to finish";
    let (steps_before, findings_before) = (steps(&mut app), findings(&mut app));
    assert_eq!(ask(&mut app, &format!("CHECK fix {dc}")), "OK");
    assert_eq!(ask(&mut app, &format!("CHECK fix {dc}")), busy);
    assert_eq!(ask(&mut app, "CHECK fix 0"), busy);
    idle(&mut app);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), findings_before - 1);
    // Another background job in flight refuses a fix (JOB testslow is the deterministic hold).
    assert_eq!(ask(&mut app, "JOB testslow 20"), "OK");
    let dead = row_of(&mut app, "Dead air");
    assert_eq!(ask(&mut app, &format!("CHECK fix {dead}")), busy);
    assert_eq!(ask(&mut app, "JOB cancel"), "OK");
    idle(&mut app);
    // (A rebuild in flight is covered by `the_panel_button_is_disabled_exactly_when_the_command_refuses`.)
}

#[test]
fn the_panel_button_is_disabled_exactly_when_the_command_refuses() {
    // Catches: a Fix button that looks enabled while the command would refuse (running job, rebuild,
    // stale list, scan running, no file), or the panel and the command using different rules.
    if ran_in_silent_child(module_path!(), "the_panel_button_is_disabled_exactly_when_the_command_refuses") {
        return;
    }
    // Saving and opening are in the same rule (`fix_blocked`) but cannot be set up headlessly.
    let dir = scratch("blocked");
    let mut app = checked(&dir);
    let dead = row_of(&mut app, "Dead air");
    let line = format!("CHECK fix {dead}");
    let agrees = |app: &mut WaveApp, expect: Option<&str>| {
        let panel_blocked = app.fix_blocked();
        assert_eq!(panel_blocked.as_deref(), expect);
        // The command refuses with the very text the panel predicate gives, and only then.
        if let Some(why) = panel_blocked {
            assert_eq!(ask(app, &line), why);
        }
    };
    agrees(&mut app, None);
    // A job running.
    assert_eq!(ask(&mut app, "JOB testslow 20"), "OK");
    agrees(&mut app, Some("ERR wait for the current job to finish"));
    assert_eq!(ask(&mut app, "JOB cancel"), "OK");
    idle(&mut app);
    agrees(&mut app, None);
    // A rebuild in flight.
    let (tx, rx) = std::sync::mpsc::channel();
    app.rebuilding = Some(rx);
    agrees(&mut app, Some("ERR wait for the current job to finish"));
    app.rebuilding = None;
    drop(tx);
    // A scan running.
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    agrees(&mut app, Some("ERR CHECK fix: a scan is running"));
    frames_until(&mut app, |a| ask(a, "CHECK state").starts_with("OK running=0 progress=100 "));
    agrees(&mut app, None);
    // A stale list.
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    idle(&mut app);
    agrees(&mut app, Some("ERR CHECK fix: the list is stale, run CHECK run again"));
    // No file open.
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let empty = WaveApp::new(&cc, None, Some(dir.join("sessions2")), false);
    assert_eq!(empty.fix_blocked().as_deref(), Some("ERR CHECK fix needs a file open"));
}

#[test]
fn cancelling_a_delete_fix_before_it_starts_pushes_no_step_and_keeps_the_list() {
    // Catches: a Delete fix that ignores Cancel and still lands its History step. The job is held
    // before it starts (the test hook), cancelled, then released: the cancel is certainly set.
    if ran_in_silent_child(module_path!(), "cancelling_a_delete_fix_before_it_starts_pushes_no_step_and_keeps_the_list") {
        return;
    }
    let mut app = checked(&scratch("cancel"));
    let before = rows(&mut app);
    let (steps_before, frames_before) = (steps(&mut app), field(&ask(&mut app, "STATE"), "frames="));
    let findings_before = findings(&mut app);
    let dead = row_of(&mut app, "Dead air");
    let gate = check_fix::tests_hold::set();
    assert_eq!(ask(&mut app, &format!("CHECK fix {dead}")), "OK");
    assert!(app.running.is_some());
    assert_eq!(ask(&mut app, "JOB cancel"), "OK");
    gate.store(true, std::sync::atomic::Ordering::Relaxed);
    idle(&mut app);
    assert_eq!(steps(&mut app), steps_before, "a cancelled fix pushes no step");
    assert_eq!(field(&ask(&mut app, "STATE"), "frames="), frames_before, "the document is unchanged");
    let state = ask(&mut app, "CHECK state");
    assert_eq!(field(&state, "stale="), "0", "{state}");
    assert_eq!(findings(&mut app), findings_before);
    assert_eq!(rows(&mut app), before);
}
