//! E1.2 (#1718): verify both fade handles are drawn at the top corners of the waveform in a
//! real `WaveApp` frame, dragging the fade-in handle applies a fade as one undo step on release,
//! and `ACTION edit.undo` removes it.

#[path = "e1_2_fade_handle_tests/dock_boundary.rs"]
mod dock_boundary;
#[path = "e1_2_fade_handle_tests/fade_drag.rs"]
mod fade_drag;

pub(super) use super::*;
pub(super) use std::path::{Path, PathBuf};
pub(super) use std::time::Instant;
pub(super) use wavcraft_core::fade_handles::{FadeHandle, HANDLE_HIT_PX};

pub(super) const RATE: u32 = 48_000;
pub(super) const FRAMES: u32 = RATE;

/// Write a 1-second mono constant +0.5 full-scale 16-bit WAV file.
pub(super) fn write_const_wav(path: &Path) {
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

/// Create a fresh scratch directory for one test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-e1-2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Collect fade-handle rectangles matching `colour` sorted left-to-right.
pub(super) fn find_fade_handle_rects(shapes: &[egui::epaint::ClippedShape], colour: egui::Color32) -> Vec<egui::Rect> {
    /// Recursively scan a shape tree for square fade-handle markers.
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

/// Read a single sample from channel 0 of the active editor history state.
pub(super) fn sample_at(app: &WaveApp, frame: u64) -> f32 {
    let state = app.editor.as_ref().expect("editor").history.current();
    let mut buf = [0.0f32; 1];
    state.read(0, frame, &mut buf).expect("read sample");
    buf[0]
}

/// Run one logic + UI frame with the supplied input events.
pub(super) fn run_events(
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
