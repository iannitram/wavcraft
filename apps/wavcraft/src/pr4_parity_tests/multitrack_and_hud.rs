//! Multitrack scroll, live hot-swap, and waveform volume HUD parity regression tests.

use std::sync::Arc;

use wavcraft_core::mtplay::{PlaybackSession, SilentPlayer};
use wavcraft_core::multitrack::soundcraft_model::BitDepthSetting;
use wavcraft_core::multitrack::{ModelBuffer, Multitrack};

use super::*;

#[test]
fn bug1_multitrack_horizontal_scroll_shifts_drop_time_while_headers_stay_pinned() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("bug1");
    let (mut app, ctx, mut frame) = new_workbench_app(&scratch);
    app.mtv.ensure_session();
    app.mtv.show = true;
    app.mtv.px_per_sec = 32.0;

    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for _ in 0..3 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    let first_before = app.mtv.last_rows.first().copied().expect("at least one track row");
    // Probe a lane point to the right of the pinned track header.
    let probe = pos2(700.0, first_before.1.center().y);
    let before = app.mtv.drop_target_at(probe).expect("lane drop target at scroll_x=0");
    // Simulate Shift+wheel panning horizontally by 320px (10 seconds at 32 px/sec).
    app.mtv.scroll_x = 320.0;
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    let first_after = app.mtv.last_rows.first().copied().expect("at least one track row after scroll");
    assert!(
        (first_before.1.left() - first_after.1.left()).abs() < 0.5,
        "Bug 1 regression: track header moved sideways on horizontal scroll ({} -> {})",
        first_before.1.left(),
        first_after.1.left()
    );
    assert!(
        (first_before.2.left() - first_after.2.left()).abs() < 0.5,
        "Bug 1 regression: lane viewport left edge moved sideways ({} -> {})",
        first_before.2.left(),
        first_after.2.left()
    );
    let after = app.mtv.drop_target_at(probe).expect("lane drop target after horizontal scroll");
    assert_eq!(before.0, after.0, "same track row remains under probe point");
    assert!(((after.1 - before.1) - 10.0).abs() < 0.1, "320px scroll at 32 px/sec must shift lane time by +10.0s, got {} -> {}", before.1, after.1);
    theme::set_green_accent(false);
    theme::set_dark(true);
}

#[test]
fn bug4_live_multitrack_silent_player_hot_swaps_on_clip_edit() {
    let mut mt = Multitrack::new("LiveEdit", 48_000, BitDepthSetting::Float32).expect("mt");
    let t = mt.add_track(None, 2).expect("track");
    let buf = ModelBuffer { sample_rate: 48_000, channels: vec![vec![0.2; 96_000]; 2] };
    let clip = mt.add_clip_buffer(t, "Take", "take.wav", buf, 0.0).expect("clip");
    let ps1 = Arc::new(PlaybackSession::new(&mt));
    let player = SilentPlayer::new(Arc::clone(&ps1));
    player.play(0);
    mt.move_clip(clip, t, 48_000).expect("move clip");
    let ps2 = Arc::new(PlaybackSession::new_reusing(&mt, Some(&ps1)));
    player.update_session(ps2);
    assert!(player.is_playing());
    assert!(player.position() >= 0);
    player.stop();
}

#[test]
fn bug3_dragging_waveform_volume_hud_horizontally_adjusts_and_commits_gain() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("bug3");
    let (mut app, ctx, mut frame) = new_workbench_app(&scratch);
    app.mtv.show = false;
    // Create a simple 1-second -12 dBFS sine waveform document and finish peak rebuild.
    assert!(app.control_request("NEWDOC rate=48000 ch=1 bits=32", &ctx).starts_with("OK"));
    assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let pre_peak = {
        let ed = app.editor.as_ref().expect("editor");
        let mut buf = vec![0.0f32; 4800];
        let _ = ed.history.current().read(0, 0, &mut buf);
        buf.iter().map(|v| v.abs()).fold(0.0f32, f32::max)
    };
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for _ in 0..3 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
        });
        out.textures_delta.clear();
    }
    // Locate the exact "+0.0 dB" drag label rect and click-drag horizontally right by 60px.
    let drag_rect = app.hud.last_drag_rect.expect("amplitude-hud drag rect");
    let start = drag_rect.center();
    let mid = pos2(start.x + 60.0, start.y);
    let step = |events: Vec<egui::Event>, app: &mut WaveApp, frame: &mut eframe::Frame| {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(app, ui, frame);
        });
        out.textures_delta.clear();
    };
    step(vec![egui::Event::PointerMoved(start)], &mut app, &mut frame);
    step(
        vec![egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }],
        &mut app,
        &mut frame,
    );
    step(vec![egui::Event::PointerMoved(mid)], &mut app, &mut frame);
    let during_db = app.hud.gain_db;
    assert!(during_db > 4.0, "Bug 3 regression: dragging HUD right by 60px must raise gain_db (~+6 dB), got {during_db}");
    step(
        vec![egui::Event::PointerButton { pos: mid, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }],
        &mut app,
        &mut frame,
    );
    // Run one more frame and wait for background effect/rebuild completion.
    step(vec![], &mut app, &mut frame);
    while app.running.is_some() || app.rebuilding.is_some() {
        <WaveApp as eframe::App>::logic(&mut app, &ctx, &mut frame);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let post_peak = {
        let ed = app.editor.as_ref().expect("editor");
        let mut buf = vec![0.0f32; 4800];
        let _ = ed.history.current().read(0, 0, &mut buf);
        buf.iter().map(|v| v.abs()).fold(0.0f32, f32::max)
    };
    assert!(post_peak > pre_peak * 1.5, "releasing dragged HUD must commit gain to waveform: pre_peak={pre_peak}, post_peak={post_peak}");
    theme::set_green_accent(false);
    theme::set_dark(true);
}
