//! E1.2 (#1718): verify both fade handles are drawn at the top corners of the waveform in a
//! real `WaveApp` frame, dragging the fade-in handle applies a fade as one undo step on release,
//! and `ACTION edit.undo` removes it.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;
use wavcraft_core::fade_handles::{FadeHandle, HANDLE_HIT_PX};

const RATE: u32 = 48_000;
const FRAMES: u32 = RATE;

fn write_const_wav(path: &Path) {
    let data_len = FRAMES * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    let sample: i16 = 16_384; // +0.5 full scale
    for _ in 0..FRAMES {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, out).expect("write constant WAV");
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-e1-2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn find_fade_handle_rects(shapes: &[egui::epaint::ClippedShape], colour: egui::Color32) -> Vec<egui::Rect> {
    fn walk(shape: &egui::epaint::Shape, colour: egui::Color32, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::epaint::Shape::Rect(r)
                if r.fill == colour && (r.rect.width() - HANDLE_HIT_PX).abs() < 0.5 && (r.rect.height() - HANDLE_HIT_PX).abs() < 0.5 =>
            {
                out.push(r.rect);
            }
            egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| walk(s, colour, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in shapes {
        walk(&c.shape, colour, &mut out);
    }
    out.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    out
}

fn sample_at(app: &WaveApp, frame: u64) -> f32 {
    let state = app.editor.as_ref().expect("editor").history.current();
    let mut buf = [0.0f32; 1];
    state.read(0, frame, &mut buf).expect("read sample");
    buf[0]
}

fn run_events(
    app: &mut WaveApp,
    ctx: &egui::Context,
    frame: &mut eframe::Frame,
    screen: Rect,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    <WaveApp as eframe::App>::logic(app, ctx, frame);
    let mut o = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() }, |ui| {
        <WaveApp as eframe::App>::ui(app, ui, frame);
    });
    o.textures_delta.clear();
    o
}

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
    assert!(
        app.zone_rects.iter().any(|(zone, _)| *zone == DockSide::Left),
        "the left dock must be open, found zones: {:?}",
        app.zone_rects
    );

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
