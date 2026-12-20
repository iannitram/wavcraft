//! Dock resize boundary test for the waveform fade-in handle (#1809).

use super::*;

/// #1809 (E1): the left dock's resize strip must stay on the dock's side of the boundary, so a
/// press 1 px inside the fade-in handle's left edge starts a fade drag, not a dock resize.
#[test]
fn fade_handle_left_dock_does_not_steal_the_press() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = scratch("fade-dock-strip");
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
    let mut out = last_out.expect("document should open and fit");

    // Move the Markers panel to the left dock so the zone is open with a panel on its front.
    assert!(app.control_request("PANEL move markers left", &ctx).starts_with("OK"));
    for _ in 0..3 {
        t += 0.02;
        out = run_events(&mut app, &ctx, &mut frame, screen, t, vec![]);
    }
    assert!(app.zone_rects.iter().any(|(zone, _)| *zone == DockSide::Left), "the left dock must be open, found zones: {:?}", app.zone_rects);

    // The fade-in handle sits flush against the dock's right edge: a press 1 px inside its left
    // edge is inside the dock's resize strip, which must not take the press.
    let handles = find_fade_handle_rects(&out.shapes, theme::pal().marker);
    assert_eq!(handles.len(), 2, "expected 2 fade handles (in + out), found {handles:?}");
    let start = pos2(handles[0].min.x + 1.0, handles[0].center().y);
    let end = pos2(start.x + 20.0, start.y);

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
    run_events(&mut app, &ctx, &mut frame, screen, 1.10, vec![egui::Event::PointerMoved(end)]);
    assert_eq!(app.fade_drag, Some(FadeHandle::In), "the left dock's resize strip must not steal the press on the fade-in handle");

    run_events(
        &mut app,
        &ctx,
        &mut frame,
        screen,
        1.15,
        vec![
            egui::Event::PointerMoved(end),
            egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ],
    );
    assert_eq!(app.fade_drag, None, "releasing the pointer must end the fade drag");

    let _ = std::fs::remove_dir_all(&dir);
}
