//! Shared headless app, control, and query helpers for K4.8 check-fix tests.

use super::*;

/// Pump UI frames until `done` returns true or timeout expires.
pub(super) fn frames_until(app: &mut WaveApp, done: impl Fn(&mut WaveApp) -> bool) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.check_run.poll();
            app.finish_rebuild();
            app.finish_job(ui.ctx());
        });
        output.textures_delta.clear();
        if done(app) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Wait for the fix job and the rebuild after it to finish.
pub(super) fn idle(app: &mut WaveApp) {
    frames_until(app, |a| a.running.is_none() && a.rebuilding.is_none());
}

/// `CHECK fix <row>`: it answers `OK` at once, the step and the list land when the job ends.
pub(super) fn fix_row(app: &mut WaveApp, row: usize) {
    let answer = ask(app, &format!("CHECK fix {row}"));
    assert_eq!(answer, "OK", "{answer}");
    idle(app);
}

/// The mean of the left channel over `range` frames of the open document.
pub(super) fn left_mean(app: &WaveApp, range: std::ops::Range<u32>) -> f32 {
    let doc = app.editor.as_ref().expect("a file is open").history.current().clone();
    let mut buf = vec![0.0f32; (range.end - range.start) as usize];
    let n = doc.read(0, u64::from(range.start), &mut buf).expect("read");
    assert_eq!(n, buf.len());
    buf.iter().sum::<f32>() / buf.len() as f32
}

/// Send a single control request line to `app`.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// Extract the value of `name` from a space-separated control reply.
pub(super) fn field(line: &str, name: &str) -> String {
    line.split(' ').find_map(|f| f.strip_prefix(name)).unwrap_or("?").to_string()
}

/// Run a check scan and wait until it completes.
pub(super) fn scan(app: &mut WaveApp) {
    assert_eq!(ask(app, "CHECK run"), "OK");
    frames_until(app, |a| ask(a, "CHECK state").starts_with("OK running=0 progress=100 "));
}

/// The test file open and checked.
pub(super) fn checked(dir: &Path) -> WaveApp {
    let wav = dir.join("faults.wav");
    write_wav(&wav);
    checked_file(dir, &wav)
}

/// [`checked`] on a WAV already written at `wav`.
pub(super) fn checked_file(dir: &Path, wav: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    (app.settings_path, app.recent_path) = (None, None);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    frames_until(&mut app, |a| a.opening.is_none());
    scan(&mut app);
    app
}

/// The rows of `CHECK list` as (kind, start, end).
pub(super) fn rows(app: &mut WaveApp) -> Vec<(String, u64, u64)> {
    let list = ask(app, "CHECK list");
    let body = list.split_once(' ').and_then(|(_, rest)| rest.split_once(' ')).map_or("", |(_, r)| r);
    body.split(';')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let p: Vec<&str> = s.split(',').collect();
            (p[1].to_string(), p[2].parse().expect("start"), p[3].parse().expect("end"))
        })
        .collect()
}

/// Return the index of the first finding row matching `kind`.
pub(super) fn row_of(app: &mut WaveApp, kind: &str) -> usize {
    let all = rows(app);
    all.iter().position(|r| r.0 == kind).unwrap_or_else(|| panic!("no {kind} row in {all:?}"))
}

/// Return the current history step count from `STATE`.
pub(super) fn steps(app: &mut WaveApp) -> usize {
    field(&ask(app, "STATE"), "steps=").parse().expect("steps")
}

/// Return the current finding count from `CHECK state`.
pub(super) fn findings(app: &mut WaveApp) -> usize {
    field(&ask(app, "CHECK state"), "findings=").parse().expect("findings")
}
