//! A document that becomes unsaved while the session prompt is up is still asked about.

use wavcraft_core::SampleFormat;
use wavcraft_core::doc::newdoc;

use super::Answer;
use crate::app::WaveApp;

/// Whether a frame with a viewport `Close` event in its input held the close back.
fn close_is_held(app: &mut WaveApp) -> bool {
    let ctx = app.ctx.clone();
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    let mut output = ctx.run_ui(input, |ui| {
        app.close_prompt(ui.ctx());
        app.session_prompt(ui.ctx());
    });
    output.textures_delta.clear();
    output.viewport_output.values().flat_map(|v| v.commands.iter()).any(|c| matches!(c, egui::ViewportCommand::CancelClose))
}

#[test]
fn answering_the_session_prompt_does_not_close_over_a_document_changed_meanwhile() {
    let dir = std::env::temp_dir().join(format!("wavcraft-session-prompt-late-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
        app.settings_path = None;
        app.recent_path = None;
        app.mtv.ensure_session();
        app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
        assert!(close_is_held(&mut app), "the session is asked about");

        let ctx = app.ctx.clone();
        let state = newdoc::empty(&app.new_doc_options(), 44_100, 1, SampleFormat::Int16).expect("an empty document");
        app.add_document(state, &ctx);
        app.editor.as_mut().expect("a document").insert_silence(0, 100).expect("an edit behind the prompt");
        app.answer_session_prompt(Answer::Discard, &ctx);

        assert!(!app.allow_close && close_is_held(&mut app), "the document holds the close");
        assert!(app.confirm_close, "and is asked about");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
