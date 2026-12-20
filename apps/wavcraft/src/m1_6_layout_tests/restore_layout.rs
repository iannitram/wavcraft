//! M1.6 tests verifying switching back to Studio restores the saved custom layout.

use super::*;

/// The settings file's lines that keep the panel choices.
fn panel_settings(scratch: &Scratch) -> Vec<String> {
    let text = std::fs::read_to_string(scratch.0.join("settings.txt")).expect("the settings file");
    let keys = ["hidden_panels", "panel_layout", "zone_sizes", "show_levels"];
    text.lines().filter(|l| keys.iter().any(|k| l.starts_with(k))).map(str::to_string).collect()
}

/// Catches: Podcast done by closing, moving or resetting the Studio panels, so Studio comes back
/// with the default layout or with panels missing, now or after a restart (the settings file).
#[test]
fn switching_back_to_studio_restores_what_was_there() {
    let scratch = Scratch::new("restore");
    let mut app = a_window(&scratch);
    app.set_panel("history", false);
    ask(&mut app, "PANEL move markers right");
    ask(&mut app, "PANEL float tools 400 200 320 260");
    app.show_metadata = true;
    app.show_mixer = true;
    let before = draw(&mut app);
    let reply = ask(&mut app, "PANELS");
    let saved = panel_settings(&scratch);
    assert!(!saved.is_empty(), "the panel choices are in the settings file");

    ask(&mut app, "FACE podcast");
    assert_no_studio_layout(&draw(&mut app), "a custom layout");
    ask(&mut app, "STEP publish");
    draw(&mut app);
    assert_eq!(panel_settings(&scratch), saved, "Podcast does not change the saved Studio layout");

    ask(&mut app, "FACE studio");
    let after = draw(&mut app);
    assert_eq!(ask(&mut app, "PANELS"), reply, "the panels are as they were");
    assert_eq!(after.zones, before.zones, "the zones are drawn as they were");
    assert_eq!(after.tabs, before.tabs, "the tabs are as they were");
    assert_eq!(after.editor, before.editor, "the editor is where it was");
    assert!(after.has("Dock"), "the floating panel is back");
    assert!(app.show_metadata && app.show_mixer, "the metadata and Mixer panels are still on");
}
