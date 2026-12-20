//! Drag and undo tests for waveform corner fade handles.

use super::*;

#[test]
fn e1_2_fade_handles_draw_at_top_corners_and_drag_applies_one_undo_step() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = scratch("fade-drag");
    let wav = dir.join("const.wav");
    write_const_wav(&wav);

    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));

    assert_eq!(app.control_request(&format!("OPEN {}", wav.display()), &ctx), "OK");
    let deadline = Instant::now() + std::time::Duration::from_secs(15);
    let mut last_out = None;
    let mut t = 0.0;
    while Instant::now() < deadline {
        t += 0.02;
        let out = run_events(&mut app, &ctx, &mut frame, screen, t, vec![]);
        if app.opening.is_none() && app.doc.is_some() && !app.fit_on_next_frame {
            last_out = Some(out);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let out = last_out.expect("document should open and fit");

    // Both handles are drawn as HANDLE_HIT_PX squares at the top corners of the waveform.
    let handles = find_fade_handle_rects(&out.shapes, theme::pal().marker);
    assert_eq!(handles.len(), 2, "expected 2 fade handles (in + out), found {handles:?}");
    assert!((handles[0].min.y - handles[1].min.y).abs() < 1.0, "handles must share the waveform top edge: {handles:?}");
    assert!(handles[1].min.x > handles[0].max.x + 100.0, "fade-out handle must sit to the right of fade-in: {handles:?}");

    let before_sample0 = sample_at(&app, 0);
    assert!((before_sample0 - 0.5).abs() < 0.01, "expected ~0.5 before fade, got {before_sample0}");
    let steps_before = app.editor.as_ref().expect("editor").history.steps().len();

    // Drag the fade-in handle from the top-left corner halfway across the waveform and release.
    let start = pos2(handles[0].right() - 1.0, handles[0].center().y);
    let target_x = (handles[0].min.x + handles[1].max.x) * 0.5;
    let mid = pos2(target_x, start.y);

    run_events(&mut app, &ctx, &mut frame, screen, 1.0, vec![egui::Event::PointerMoved(start)]);
    run_events(
        &mut app,
        &ctx,
        &mut frame,
        screen,
        1.05,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ],
    );
    run_events(&mut app, &ctx, &mut frame, screen, 1.10, vec![egui::Event::PointerMoved(pos2(start.x + 20.0, start.y))]);
    assert_eq!(app.fade_drag, Some(FadeHandle::In), "dragging the left handle must engage FadeHandle::In");
    run_events(&mut app, &ctx, &mut frame, screen, 1.15, vec![egui::Event::PointerMoved(mid)]);
    run_events(
        &mut app,
        &ctx,
        &mut frame,
        screen,
        1.20,
        vec![
            egui::Event::PointerMoved(mid),
            egui::Event::PointerButton { pos: mid, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ],
    );
    assert_eq!(app.fade_drag, None, "releasing the pointer must end the fade drag");

    // Wait for the background effect job to commit its single undo step.
    let deadline = Instant::now() + std::time::Duration::from_secs(30);
    while Instant::now() < deadline {
        run_events(&mut app, &ctx, &mut frame, screen, 1.25, vec![]);
        if app.running.is_none() && app.editor.as_ref().expect("editor").history.steps().len() > steps_before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let steps_after = app.editor.as_ref().expect("editor").history.steps().len();
    assert_eq!(steps_after, steps_before + 1, "fade drag must commit exactly one History step");
    assert!(sample_at(&app, 0).abs() < 1e-3, "sample 0 should fade to ~0.0, got {}", sample_at(&app, 0));
    assert!((sample_at(&app, u64::from(FRAMES - 1)) - 0.5).abs() < 0.01, "tail sample should stay untouched");

    // Ctrl+Z / ACTION edit.undo removes the fade step and restores sample 0.
    assert!(app.control_request("ACTION edit.undo", &ctx).starts_with("OK"));
    assert!((sample_at(&app, 0) - 0.5).abs() < 0.01, "undo should restore sample 0 to ~0.5");

    let _ = std::fs::remove_dir_all(&dir);
}
