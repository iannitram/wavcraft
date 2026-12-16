//! K4.8: `CHECK fix <row>` runs the row's suggested fix as one History step and the list becomes
//! `after_fix` of the old one; any other move of history marks the list stale (`stale=1`).
//!
//! Headless, with the silent output, each test re-running itself in a child process as
//! k3_4_check_nav_tests.rs does.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

const RATE: u32 = 8_000;
/// 20 s at 8 kHz.
const FRAMES: u32 = 20 * RATE;
/// Dead air on both channels, 1.0 s to 4.5 s.
const DEAD: std::ops::Range<u32> = RATE..(RATE * 9 / 2);
/// Clipped stretch on the left channel, 6.0 s to 6.2 s.
const CLIP: std::ops::Range<u32> = 6 * RATE..(6 * RATE + RATE / 5);
/// DC offset on the left channel, 12 s to 14 s.
const DC: std::ops::Range<u32> = 12 * RATE..14 * RATE;

fn ran_in_silent_child(name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return false;
    }
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("app::k4_8_check_fix_tests::{name}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the test with silent output");
    assert!(status.success(), "{name} failed with silent output");
    true
}

/// A 16-bit 8 kHz stereo WAV of a quiet sawtooth with the three faults above planted.
fn write_wav(path: &Path) {
    let data_len = FRAMES * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    for part in [&b"RIFF"[..], &(36 + data_len).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for part in [&RATE.to_le_bytes()[..], &(RATE * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &data_len.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for i in 0..FRAMES {
        let base = (5000.0 * (f64::from(i % 97) / 48.0 - 1.0)) as i16;
        let (mut left, mut right) = (base, base);
        if DEAD.contains(&i) {
            (left, right) = (0, 0);
        } else if CLIP.contains(&i) {
            left = if (i / 8) % 2 == 0 { 32767 } else { -32767 };
        } else if DC.contains(&i) {
            left = base.saturating_add(4000);
        }
        out.extend_from_slice(&left.to_le_bytes());
        out.extend_from_slice(&right.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-k4-8-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn frames_until(app: &mut WaveApp, done: impl Fn(&mut WaveApp) -> bool) {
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
fn idle(app: &mut WaveApp) {
    frames_until(app, |a| a.running.is_none() && a.rebuilding.is_none());
}

/// `CHECK fix <row>`: it answers `OK` at once, the step and the list land when the job ends.
fn fix_row(app: &mut WaveApp, row: usize) {
    let answer = ask(app, &format!("CHECK fix {row}"));
    assert_eq!(answer, "OK", "{answer}");
    idle(app);
}

/// The mean of the left channel over `range` frames of the open document.
fn left_mean(app: &WaveApp, range: std::ops::Range<u32>) -> f32 {
    let doc = app.editor.as_ref().expect("a file is open").history.current().clone();
    let mut buf = vec![0.0f32; (range.end - range.start) as usize];
    let n = doc.read(0, u64::from(range.start), &mut buf).expect("read");
    assert_eq!(n, buf.len());
    buf.iter().sum::<f32>() / buf.len() as f32
}

fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

fn field(line: &str, name: &str) -> String {
    line.split(' ').find_map(|f| f.strip_prefix(name)).unwrap_or("?").to_string()
}

fn scan(app: &mut WaveApp) {
    assert_eq!(ask(app, "CHECK run"), "OK");
    frames_until(app, |a| ask(a, "CHECK state").starts_with("OK running=0 progress=100 "));
}

/// The test file open and checked.
fn checked(dir: &Path) -> WaveApp {
    let wav = dir.join("faults.wav");
    write_wav(&wav);
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    (app.settings_path, app.recent_path) = (None, None);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    frames_until(&mut app, |a| a.opening.is_none());
    scan(&mut app);
    app
}

/// The rows of `CHECK list` as (kind, start, end).
fn rows(app: &mut WaveApp) -> Vec<(String, u64, u64)> {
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

fn row_of(app: &mut WaveApp, kind: &str) -> usize {
    let all = rows(app);
    all.iter().position(|r| r.0 == kind).unwrap_or_else(|| panic!("no {kind} row in {all:?}"))
}

fn steps(app: &mut WaveApp) -> usize {
    field(&ask(app, "STATE"), "steps=").parse().expect("steps")
}

fn findings(app: &mut WaveApp) -> usize {
    field(&ask(app, "CHECK state"), "findings=").parse().expect("findings")
}

#[test]
fn fixing_dc_offset_is_one_step_drops_the_row_and_undo_makes_the_list_stale() {
    // Catches: no History step or two, the row not dropped, and an undo that leaves stale=0.
    if ran_in_silent_child("fixing_dc_offset_is_one_step_drops_the_row_and_undo_makes_the_list_stale") {
        return;
    }
    let mut app = checked(&scratch("dc"));
    let before = rows(&mut app);
    let row = row_of(&mut app, "DC offset");
    assert_eq!((before[row].1, before[row].2), (u64::from(DC.start), u64::from(DC.end)), "{before:?}");
    let (steps_before, findings_before) = (steps(&mut app), findings(&mut app));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    let dc_before = left_mean(&app, DC);
    assert!(dc_before.abs() > 0.05, "the planted offset is in the audio: {dc_before}");
    assert_eq!(ask(&mut app, &format!("CHECK fix {row}")), "OK");
    // The job is in flight: nothing has landed yet.
    assert!(app.running.is_some());
    assert_eq!(steps(&mut app), steps_before);
    idle(&mut app);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), findings_before - 1);
    // Catches: a fix that records a step but leaves the offset in the samples.
    let dc_after = left_mean(&app, DC);
    assert!(dc_after.abs() < 0.01, "the offset is gone: {dc_after}");
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    // An effect keeps the length, so the other rows stay where they were.
    let mut expected = before.clone();
    expected.remove(row);
    assert_eq!(rows(&mut app), expected);
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1");
    // Undo brings the offset back, and a new scan finds it again.
    assert!(left_mean(&app, DC).abs() > 0.05);
    scan(&mut app);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    assert_eq!(rows(&mut app), before);
}

#[test]
fn fixing_dead_air_deletes_it_and_shifts_the_later_rows() {
    // Catches: a Delete fix that leaves the later rows where they were (they must move back by the
    // deleted length), or that does not drop the fixed row.
    if ran_in_silent_child("fixing_dead_air_deletes_it_and_shifts_the_later_rows") {
        return;
    }
    let mut app = checked(&scratch("dead"));
    let before = rows(&mut app);
    let row = row_of(&mut app, "Dead air");
    let (start, end) = (before[row].1, before[row].2);
    let (steps_before, frames_before) = (steps(&mut app), field(&ask(&mut app, "STATE"), "frames="));
    fix_row(&mut app, row);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), before.len() - 1);
    let frames_after: u64 = field(&ask(&mut app, "STATE"), "frames=").parse().expect("frames");
    assert_eq!(frames_after, frames_before.parse::<u64>().expect("frames") - (end - start));
    let mut expected = before.clone();
    expected.remove(row);
    for r in &mut expected {
        if r.1 >= end {
            r.1 -= end - start;
            r.2 -= end - start;
        }
    }
    assert_eq!(rows(&mut app), expected);
}

#[test]
fn a_bad_row_a_row_without_a_fix_and_a_second_fix_are_refused() {
    // Catches: a panic or silent OK for a row past the end, a Fix on a Clipping row, and a second
    // CHECK fix of the same row number acting on the old row instead of what moved into its place.
    if ran_in_silent_child("a_bad_row_a_row_without_a_fix_and_a_second_fix_are_refused") {
        return;
    }
    let mut app = checked(&scratch("refuse"));
    let n = rows(&mut app).len();
    let out_of_range = ask(&mut app, &format!("CHECK fix {n}"));
    assert_eq!(out_of_range, format!("ERR CHECK fix <row>, 0 to {}", n - 1));
    // Catches: a negative row parsed as something else (or acted on): it answers as an out-of-range row.
    for line in ["CHECK fix", "CHECK fix x", "CHECK fix -1"] {
        assert_eq!(ask(&mut app, line), out_of_range, "{line}");
    }
    assert_eq!(steps(&mut app), 1);
    let clip = row_of(&mut app, "Clipping");
    let steps_before = steps(&mut app);
    let answer = ask(&mut app, &format!("CHECK fix {clip}"));
    assert!(answer.starts_with("ERR ") && answer.contains("no fix"), "{answer}");
    assert_eq!(steps(&mut app), steps_before);
    // Fix the same row number twice: the second acts on what is now at that row (the Clipping row
    // takes the dead air's place at 0), so it has no fix and records nothing.
    let dead = row_of(&mut app, "Dead air");
    fix_row(&mut app, dead);
    assert_eq!(rows(&mut app).iter().filter(|r| r.0 == "Dead air").count(), 0);
    let again = ask(&mut app, &format!("CHECK fix {dead}"));
    assert!(again.starts_with("ERR ") && again.contains("no fix"), "{again}");
    assert_eq!(steps(&mut app), steps_before + 1);
}

#[test]
fn a_stale_list_is_not_fixed() {
    // Catches: a fix run on rows that no longer match the document (after an undo or any edit).
    if ran_in_silent_child("a_stale_list_is_not_fixed") {
        return;
    }
    let mut app = checked(&scratch("stale"));
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    idle(&mut app);
    let steps_before = steps(&mut app);
    let answer = ask(&mut app, &format!("CHECK fix {dc}"));
    assert!(answer.starts_with("ERR ") && answer.contains("stale"), "{answer}");
    assert_eq!(steps(&mut app), steps_before);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1");
}

#[test]
fn a_second_fix_or_a_job_is_refused_while_one_runs_and_the_panel_rows_match_the_verb() {
    // Catches: a second CHECK fix (or one during another job or a rebuild) starting a second worker,
    // and the panel's row i meaning another row than `CHECK fix i`.
    if ran_in_silent_child("a_second_fix_or_a_job_is_refused_while_one_runs_and_the_panel_rows_match_the_verb") {
        return;
    }
    let mut app = checked(&scratch("busy"));
    let all = rows(&mut app);
    let labels = app.check_run.report().map(super::check_fix::fix_labels).expect("a report");
    assert_eq!(labels.len(), all.len());
    for (i, row) in all.iter().enumerate() {
        // The panel shows a button on row i exactly when `CHECK fix i` has a fix for it.
        let has_fix = matches!(row.0.as_str(), "DC offset" | "Dead air");
        assert_eq!(labels[i].is_some(), has_fix, "row {i} {row:?}");
    }
    let dc = row_of(&mut app, "DC offset");
    assert!(labels[dc].is_some());
    let busy = "ERR wait for the current job to finish";
    let (steps_before, findings_before) = (steps(&mut app), findings(&mut app));
    assert_eq!(ask(&mut app, &format!("CHECK fix {dc}")), "OK");
    assert_eq!(ask(&mut app, &format!("CHECK fix {dc}")), busy);
    assert_eq!(ask(&mut app, "CHECK fix 0"), busy);
    idle(&mut app);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), findings_before - 1);
    // Another background job in flight refuses a fix; a rebuild in flight does too.
    assert_eq!(ask(&mut app, "JOB testslow 20"), "OK");
    let dead = row_of(&mut app, "Dead air");
    assert_eq!(ask(&mut app, &format!("CHECK fix {dead}")), busy);
    assert_eq!(ask(&mut app, "JOB cancel"), "OK");
    idle(&mut app);
}

#[test]
fn a_cancelled_fix_leaves_the_list_fresh_and_unchanged() {
    // Catches: a cancelled fix that adopts the new list without its step, or marks the list stale.
    if ran_in_silent_child("a_cancelled_fix_leaves_the_list_fresh_and_unchanged") {
        return;
    }
    let mut app = checked(&scratch("cancel"));
    let before = rows(&mut app);
    let steps_before = steps(&mut app);
    let dead = row_of(&mut app, "Dead air");
    assert_eq!(ask(&mut app, &format!("CHECK fix {dead}")), "OK");
    assert_eq!(ask(&mut app, "JOB cancel"), "OK");
    idle(&mut app);
    // The worker may have finished before it saw the flag; either way the list matches the document.
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    if steps(&mut app) == steps_before {
        assert_eq!(rows(&mut app), before);
    } else {
        assert_eq!(steps(&mut app), steps_before + 1);
        assert_eq!(findings(&mut app), before.len() - 1);
    }
}
