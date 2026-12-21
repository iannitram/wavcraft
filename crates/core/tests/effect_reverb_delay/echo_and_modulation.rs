//! Echo, analog delay, and modulation (chorus, flanger, phaser) tests.

use super::helpers::{RATE, TempDir, area, doc, read, run};

const FLAT: &str = "eq86=0 eq172=0 eq344=0 eq689=0 eq1k4=0 eq3k=0 eq7k4=0 eq22k=0";

#[test]
fn echo_repeats_fall_by_the_feedback_and_start_at_the_echo_level() {
    let tmp = TempDir::new("echo");
    let at = 1000usize;
    let mut x = vec![0.0f32; RATE as usize * 2];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x]);
    // 100 ms = 4800 frames; feedback 50 %, level 80 %: echoes 0.4, 0.2, 0.1 and the dry 1.
    let out = read(&run("echo", &format!("left_ms=100 left_feedback=50 left_level=80 {FLAT}"), &d, 0..0), 0);
    let got = [area(&out, at), area(&out, at + 4800), area(&out, at + 9600), area(&out, at + 14400)];
    for (g, want) in got.iter().zip([1.0, 0.4, 0.2, 0.1]) {
        assert!((g - want).abs() < 0.01, "{got:?}");
    }
}

#[test]
fn echo_bounce_sends_each_repeat_to_the_other_channel() {
    let tmp = TempDir::new("echo-bounce");
    let at = 1000usize;
    let mut x = vec![0.0f32; RATE as usize];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x, vec![0.0; RATE as usize]]);
    let args = format!("left_ms=100 right_ms=100 left_feedback=50 right_feedback=50 left_level=100 right_level=100 bounce=on {FLAT}");
    let out = run("echo", &args, &d, 0..0);
    let (l, r) = (read(&out, 0), read(&out, 1));
    assert!(area(&l, at + 4800).abs() < 0.01 && (area(&r, at + 4800) - 0.5).abs() < 0.01, "first repeat on the right");
    assert!((area(&l, at + 9600) - 0.25).abs() < 0.01 && area(&r, at + 9600).abs() < 0.01, "second back on the left");
}

#[test]
fn analog_delay_keeps_the_dry_part_and_echoes_the_wet_part() {
    let tmp = TempDir::new("analog-delay");
    let at = 1000usize;
    let mut x = vec![0.0f32; RATE as usize];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x.clone(), vec![0.0; RATE as usize]]);
    // Tape, 70 % dry, 30 % wet, 100 ms (4800 frames), 20 % feedback, Spread 0 (mono echoes).
    let out = run("analog_delay", "mode=0 dry=70 wet=30 delay_ms=100 feedback=20 trash=0 spread=0", &d, 0..0);
    let (l, r) = (read(&out, 0), read(&out, 1));
    assert!((l[at] - 0.7).abs() < 1e-6, "dry {}", l[at]);
    let echo: f32 = l[at + 4790..at + 4900].iter().sum();
    let right: f32 = r[at + 4790..at + 4900].iter().sum();
    assert!((echo - 0.15).abs() < 0.01 && (right - 0.15).abs() < 0.01, "spread 0 halves the echo onto both sides: {echo} {right}");
    let second: f32 = l[at + 9590..at + 9800].iter().sum();
    assert!((second - 0.03).abs() < 0.005, "the second echo is the feedback times the first: {second}");
}

#[test]
fn modulation_effects_keep_the_dry_part_and_add_a_moving_copy() {
    let tmp = TempDir::new("modulation");
    let at = 4800usize;
    let mut x = vec![0.0f32; RATE as usize];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x.clone(), vec![0.0; RATE as usize]]);
    // Chorus defaults: dry 70 %, the left voice stays on the left, about 31 ms later.
    let out = run("chorus", "", &d, 0..0);
    let (l, r) = (read(&out, 0), read(&out, 1));
    assert!((l[at] - 0.7).abs() < 1e-4, "chorus dry {}", l[at]);
    let copy: f32 = l[at + 600..at + 2400].iter().sum();
    assert!((copy - 0.424).abs() < 0.03, "chorus voice {copy}");
    assert!(r.iter().all(|v| v.abs() < 1e-6), "nothing reaches the silent side");
    // Flanger defaults: dry 1 - mix, the copy comes back inverted.
    let out = read(&run("flanger", "feedback=0", &d, 0..0), 0);
    assert!((out[at] - 0.6).abs() < 0.05, "flanger dry {}", out[at]);
    let copy: f32 = out[at + 1..at + 400].iter().sum();
    assert!(copy < -0.2, "flanger copy {copy}");
    // Phaser: an all-pass chain keeps the level of a long tone near where it was.
    let tone: Vec<f32> = (0..RATE as usize).map(|n| (0.5 * (2.0 * std::f64::consts::PI * 300.0 * n as f64 / RATE as f64).sin()) as f32).collect();
    let tmp2 = TempDir::new("phaser");
    let d2 = doc(&tmp2.0, &[tone]);
    let out = read(&run("phaser", "", &d2, 0..0), 0);
    assert!(out.iter().all(|v| v.is_finite() && v.abs() < 1.0), "phaser stays bounded");
}
