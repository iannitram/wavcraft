//! #1794 review: a transcription must not be folded through a step whose shift is unknown (a plain
//! `History::push`): the result is dropped.

use std::time::{Duration, Instant};

use super::*;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};

/// A 16-bit 48 kHz mono WAV, `frames` long.
fn write_wav(path: &std::path::Path, frames: u32) {
    let data_len = frames * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for part in [&16u32.to_le_bytes()[..], &1u16.to_le_bytes(), &1u16.to_le_bytes(), &48_000u32.to_le_bytes(), &96_000u32.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for part in [&2u16.to_le_bytes()[..], &16u16.to_le_bytes(), b"data", &data_len.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for i in 0..frames {
        out.extend_from_slice(&(if i % 2 == 0 { 1_000i16 } else { -1_000 }).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

#[test]
fn an_edit_of_unknown_shift_during_a_run_drops_the_result() {
    let dir = std::env::temp_dir().join(format!("wavcraft-l1-19-unknown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
        (app.settings_path, app.recent_path) = (None, None);
        let wav = dir.join("tone.wav");
        write_wav(&wav, 300_000);
        app.open_as(wav, None, &ctx);
        let started = Instant::now();
        while app.opening.is_some() {
            app.finish_opening();
            assert!(started.elapsed() < Duration::from_secs(60), "the file did not open");
            std::thread::sleep(Duration::from_millis(2));
        }
        let (state, step) = {
            let h = &app.editor.as_ref().expect("a document").history;
            (h.current().clone(), h.current_id())
        };
        app.transcript_run.start_with(state, app.doc_id, step, &ctx, true);

        let history = &mut app.editor.as_mut().expect("a document").history;
        let cut = edit::delete(history.current(), 1_000..2_000, ChannelMask::ALL, Crossfades::NONE).expect("a cut");
        history.push("a plain push", cut.state);

        let started = Instant::now();
        while app.transcript_run.running() {
            app.poll_transcript();
            assert!(started.elapsed() < Duration::from_secs(60), "the run did not end");
            std::thread::sleep(Duration::from_millis(2));
        }
        let state = app.editor.as_ref().expect("a document").history.current().clone();
        assert!(state.transcript().is_none(), "the result was folded through a step whose shift is unknown");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
