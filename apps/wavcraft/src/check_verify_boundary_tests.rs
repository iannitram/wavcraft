//! `CHECK verify` takes only the verb alone or followed by a path: a longer word such as
//! `verifyx` must not fall into it and gets the CHECK fallback reply instead.
use super::*;

fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

#[test]
fn check_verify_needs_a_word_boundary() {
    let dir = std::env::temp_dir().join(format!("wavcraft-check-verify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;

    let fallback = "ERR CHECK run|cancel|state|list|summary|click <row>|fix <row>|ab before|after|pin <row>|verify <mp3>";
    assert_eq!(ask(&mut app, "CHECK verifyx"), fallback);
    assert_eq!(ask(&mut app, "CHECK verifyfoo"), fallback);
    assert_eq!(ask(&mut app, "CHECK verify"), "ERR CHECK verify <mp3>");

    let _ = std::fs::remove_dir_all(&dir);
}
