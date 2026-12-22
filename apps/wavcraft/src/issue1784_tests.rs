//! Tests for #1784:
//! - One shared block cache budget across all open documents (`cache_mb` sets the total).
//! - Closing a document (`CLOSE`) releases its `DocState` and `Store`, even after Auto Save
//!   tracking, Episode Check, or spectrogram rendering.

use super::*;
use std::path::PathBuf;
use std::sync::Weak;
use std::time::{Duration, Instant};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join(format!("wavcraft-issue1784-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn a_window(scratch: &Scratch) -> (WaveApp, egui::Context) {
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    (app, ctx)
}

fn write_wav(path: &Path, seconds: usize, rate: u32) {
    let frames = (seconds * rate as usize) as u32;
    let data_len = frames * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = (((i as f32) * 0.05).sin() * 16_000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, out).unwrap();
}

fn open_file(app: &mut WaveApp, ctx: &egui::Context, path: &Path) {
    app.open_as(path.to_path_buf(), None, ctx);
    let started = Instant::now();
    while app.opening.is_some() {
        app.finish_opening();
        assert!(started.elapsed() < Duration::from_secs(30), "timed out opening {}", path.display());
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.editor.is_some(), "expected document to open");
}

#[test]
fn closing_a_document_releases_its_store_after_autosave_and_episode_check() {
    let scratch = Scratch::new("close-releases");
    let wav = scratch.0.join("tone.wav");
    write_wav(&wav, 2, 8_000);
    let (mut app, ctx) = a_window(&scratch);
    app.settings.autosave_enabled = true;

    open_file(&mut app, &ctx, &wav);

    let state = app.editor.as_ref().unwrap().history.current().clone();
    let session_dir = state.store().dir().to_path_buf();
    let weak_ch: Weak<wavcraft_core::doc::Channel> = Arc::downgrade(state.channel(0).unwrap());
    assert!(session_dir.exists());

    // Start Auto Save tracking (which starts an Autosaver holding Store).
    app.recovery.track(app.editor.as_ref(), &app.doc_path, app.kept_type, false, &ctx);

    // Run Episode Check to completion (which holds Checked { state: Arc<DocState>, .. }).
    app.check_run.start(state.clone(), &ctx);
    let started = Instant::now();
    while app.check_run.running() {
        app.check_run.poll();
        assert!(started.elapsed() < Duration::from_secs(30), "timed out running Episode Check");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.check_run.report().is_some());

    // Also ask the spectrogram renderer for a picture (which holds Overviews { state: DocState, .. }).
    let columns = wavcraft_core::spectrogram::Columns::covering(0.0, 16_000.0, 1_000.0, &app.params);
    app.renderer.ask(crate::spectrum::Job { generation: app.generation, columns, rows: 16, params: app.params }, &state);
    drop(state);

    let reply = app.control_request("CLOSE", &ctx);
    assert_eq!(reply, "OK count=0");
    assert!(app.editor.is_none());

    // Player read-ahead and spectrogram renderer drop their DocState asynchronously on their worker threads.
    let deadline = Instant::now() + Duration::from_secs(5);
    while (weak_ch.strong_count() > 0 || session_dir.exists()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(weak_ch.strong_count(), 0, "closed document channel is still held alive");
    assert!(!session_dir.exists(), "closed document store session folder still exists at {}", session_dir.display());
}

#[test]
fn open_documents_share_one_block_cache_budget() {
    let scratch = Scratch::new("shared-cache");
    let wav1 = scratch.0.join("one.wav");
    let wav2 = scratch.0.join("two.wav");
    write_wav(&wav1, 2, 8_000);
    write_wav(&wav2, 2, 8_000);
    let (mut app, ctx) = a_window(&scratch);

    let _ = app.pref_set("cache_mb", "64");
    assert_eq!(app.block_cache.stats().budget_bytes, 64 << 20);

    open_file(&mut app, &ctx, &wav1);
    open_file(&mut app, &ctx, &wav2);
    assert_eq!(app.docs.len(app.editor.is_some()), 2);

    let budget = app.block_cache.stats().budget_bytes;
    assert_eq!(budget, 64 << 20);
    assert_eq!(app.editor.as_ref().unwrap().history.current().store().cache_stats().budget_bytes, budget);
    assert_eq!(app.docs.parked()[0].editor.as_ref().unwrap().history.current().store().cache_stats().budget_bytes, budget);

    let mut buf = vec![0.0f32; 1000];
    app.editor.as_ref().unwrap().history.current().read(0, 0, &mut buf).unwrap();
    app.docs.parked()[0].editor.as_ref().unwrap().history.current().read(0, 0, &mut buf).unwrap();
    let st = app.block_cache.stats();
    assert!(st.bytes > 0 && st.bytes <= budget, "shared cache bytes {} vs budget {}", st.bytes, budget);
}
