//! CLIP edit writes the clip's source into a private temp folder, never through a planted link.

use std::time::{Duration, Instant};

use super::*;

/// Folders removed when the test ends.
struct Scratch(Vec<PathBuf>);

impl Drop for Scratch {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(unix)]
#[test]
fn a_clip_source_is_private_and_ignores_a_planted_link() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let base = std::env::temp_dir().join(format!("wavcraft-clip-source-test-{}", std::process::id()));
    std::fs::create_dir_all(&base).expect("a scratch folder");
    let mut scratch = Scratch(vec![base.clone()]);
    let (wav, victim) = (base.join("tone.wav"), base.join("victim"));
    let mut b = [&b"RIFF"[..], &1_636u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
    b.extend_from_slice(&[&8_000u32.to_le_bytes()[..], &16_000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &1_600u32.to_le_bytes()].concat());
    b.resize(b.len() + 1_600, 0);
    std::fs::write(&wav, b).expect("a WAV file");
    std::fs::write(&victim, "keep me").expect("a victim");
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = WaveApp::new(&cc, None, Some(base.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    for line in ["SESSION new s rate=8000".to_string(), "TRACK add T mono".to_string(), format!("CLIP add T \"{}\" 0", wav.display())] {
        let answer = app.control_request(&line, &ctx);
        assert!(answer.starts_with("OK"), "{line}: {answer}");
    }
    // The name the folder had when it could be guessed, with a link where the file would go.
    let guessed = std::env::temp_dir().join(format!("wavcraft-clip-source-{}-{}", std::process::id(), app.doc_id));
    std::fs::create_dir_all(&guessed).expect("the planted folder");
    scratch.0.push(guessed.clone());
    symlink(&victim, guessed.join("tone.wav")).expect("the planted link");

    let answer = app.control_request("CLIP edit T 1", &ctx);
    assert_eq!(answer, "OK");
    let (dir, path) = app.clip_edit.as_ref().map(|c| (c.dir.clone(), c.path.clone())).expect("a clip is open");
    scratch.0.push(dir.clone());
    assert_eq!(std::fs::read_to_string(&victim).expect("the victim"), "keep me");
    let mode = |p: &std::path::Path| std::fs::symlink_metadata(p).expect("metadata").permissions().mode() & 0o777;
    assert_eq!((mode(&dir), mode(&path)), (0o700, 0o600));
    let started = Instant::now();
    while app.opening.is_some() {
        app.finish_opening();
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(app.doc_path, path, "{:?}", app.error);
    let answer = app.control_request("SESSION return", &ctx);
    assert!(answer.starts_with("OK"), "{answer}");
    assert!(!dir.exists(), "the folder goes with the return");
}
