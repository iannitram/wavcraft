//! Effects Rack width and Parametric EQ dialog parity regression tests.

use crate::effect_dialog::EffectDialog;
use wavcraft_core::effects::{self, peq};

use super::*;

#[test]
fn bug5a_invert_in_effects_rack_never_widens_workbench_left_panel() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("bug5a");
    let (mut app, ctx, mut frame) = new_workbench_app(&scratch);
    app.mtv.show = false;
    app.workbench_left_bottom = WorkbenchLeftBottom::Rack;
    // Place Invert in slot 1 of the Waveform Effects Rack (the exact repro from Bug 5).
    app.rack.config.slots[0].effect = Some("invert".to_string());
    app.rack.config.slots[0].enabled = true;

    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for _ in 0..20 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    let files_w = app.workbench_files_rect.map_or(0.0, |r| r.width());
    assert!(files_w > 100.0, "expected Workbench left Files panel to be visible, got width {files_w}");
    assert!(files_w <= 1280.0 * 0.45 + 8.0, "Bug 5a regression: workbench-left expanded to {files_w}px (max allowed 45% of 1280px)");
    theme::set_green_accent(false);
    theme::set_dark(true);
}

#[test]
fn bug5b_multitrack_rack_renders_without_widening_or_mutating_waveform_doc() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("bug5b");
    let (mut app, ctx, mut frame) = new_workbench_app(&scratch);
    app.mtv.ensure_session();
    app.mtv.show = true;
    app.workbench_left_bottom = WorkbenchLeftBottom::Rack;
    if let Some(mt) = app.mtv.mt.as_mut()
        && let Some(t) = mt.session.tracks.first_mut()
    {
        t.mixer.inserts[0] = Some(wavcraft_core::multitrack::soundcraft_model::Insert::new("invert"));
        app.mtv.selected = Some(t.id);
    }

    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for _ in 0..12 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    let files_w = app.workbench_files_rect.map_or(0.0, |r| r.width());
    assert!(files_w <= 1280.0 * 0.45 + 8.0, "Multitrack Effects Rack must keep workbench-left bounded, got {files_w}px");
    assert!(app.rack.config.slots[0].effect.is_none(), "Waveform rack must remain untouched by Multitrack track insert");
    theme::set_green_accent(false);
    theme::set_dark(true);
}

#[test]
fn bug2_parametric_eq_custom_dialog_renders_32_params_cleanly() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("bug2");
    let (mut app, ctx, mut frame) = new_workbench_app(&scratch);
    let peq_idx = effects::all().iter().position(|e| e.id() == "parametric_eq").expect("parametric_eq effect") as u16;
    let dlg = EffectDialog::new(peq_idx, None).expect("parametric_eq dialog");
    assert_eq!(dlg.values.len(), peq::COUNT);
    app.effect_dialog = Some(dlg);

    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for _ in 0..4 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    assert!(app.effect_dialog.is_some(), "Parametric EQ dialog should remain open until Apply/Close");
    theme::set_green_accent(false);
    theme::set_dark(true);
}
