//! The amplitude HUD stays inside the waveform when the face changes, and keeps its "Show only for
//! selections" tick between runs.

use egui::{Rect, pos2, vec2};

use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

const SIZE: egui::Vec2 = vec2(1280.0, 800.0);

/// Press at `from`, move to `to` and release.
fn drag(app: &mut WaveApp, from: egui::Pos2, to: egui::Pos2) {
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [egui::Event::PointerMoved(from), press(from, true), egui::Event::PointerMoved(to), press(to, false)] {
        frame(app, SIZE, vec![event]);
    }
    frame(app, SIZE, Vec::new());
}

/// The HUD lies inside the editor, under its time ruler.
fn assert_in_the_waveform(app: &WaveApp) {
    let hud = app.ctx.memory(|m| m.area_rect("amplitude-hud")).expect("the HUD has a place");
    let editor = app.editor_screen_rect.expect("an editor");
    let lane = Rect::from_min_max(pos2(editor.left(), editor.top() + theme::metrics().ruler_height), editor.max);
    assert!(lane.expand(0.5).contains_rect(hud), "{:?}: {hud:?} in {lane:?}", app.face);
}

#[test]
fn a_change_of_face_keeps_it_inside_the_waveform() {
    for (name, pinned, moved) in [("hud-face", false, false), ("hud-face-dragged", false, true), ("hud-face-pinned", true, true)] {
        let scratch = Scratch::new(name);
        let mut app = with_tone(&scratch);
        app.selection = Selection { anchor: 48_000, head: 96_000 };
        let from = at(&texts(&settle(&mut app)), "Gain 0.0 dB").center();
        if moved {
            drag(&mut app, from, pos2(from.x, 30.0));
            app.hud.pinned = pinned;
        }
        // Saving the choice fails here (no settings file); the face changes all the same.
        let _ = app.set_face(settings::Face::Podcast);
        assert_eq!(app.face, settings::Face::Podcast);
        settle(&mut app);
        assert_in_the_waveform(&app);
    }
}

#[test]
fn show_only_for_selections_is_kept_in_the_settings() {
    let scratch = Scratch::new("hud-only");
    let mut app = with_tone(&scratch);
    let path = scratch.0.join("settings.txt");
    app.settings_path = Some(path.clone());
    app.selection = Selection { anchor: 48_000, head: 96_000 };
    let tick = at(&texts(&settle(&mut app)), "Show only for selections").center();
    drag(&mut app, tick, tick);
    assert!(!Settings::load(&path).hud_only_selection, "unticked and saved");
    app.selection = Selection::default();
    assert!(texts(&settle(&mut app)).iter().any(|(t, ..)| t == "Show only for selections"), "shown without a selection");
}
