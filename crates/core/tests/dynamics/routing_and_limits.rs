//! Limiter ceiling, channel linking, identity, and autogate tests for Dynamics.

use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::effects::{self, dynamics::Dynamics, dynamics::static_curve};

use super::{RATE, TempDir, db, doc, params, peak, run, sine};

#[test]
fn the_limiter_holds_a_full_scale_burst_with_lookahead() {
    let mut x = vec![0.0f32; RATE as usize / 10];
    x.extend(sine(0.0, 1000.0, RATE as usize / 20));
    x.extend(vec![0.0f32; RATE as usize / 10]);
    let out = run("limiter", "comp_ratio=1 limit_db=-1 lookahead_ms=5", std::slice::from_ref(&x), 0..0);
    let top = db(peak(&out[0]));
    assert!(top <= -1.0 + 0.1, "peak {top} dB above the -1 dB ceiling");
    assert!(top > -3.0, "the burst is limited, not removed: {top} dB");
}

#[test]
fn linked_gain_follows_the_loud_channel_and_per_channel_does_not() {
    let frames = RATE as usize * 2;
    let loud = sine(-6.0, 700.0, frames);
    let quiet = sine(-40.0, 1100.0, frames);
    let args = "comp_db=-20 comp_ratio=4 knee_db=0 limit_db=0";
    let tail = frames - RATE as usize / 4;
    let linked = run("linked", &format!("{args} link=linked"), &[loud.clone(), quiet.clone()], 0..0);
    let split = run("split", &format!("{args} link=1"), &[loud.clone(), quiet.clone()], 0..0);
    let drop_db = |out: &[f32], inp: &[f32]| db(peak(&out[tail..])) - db(peak(&inp[tail..]));
    let l1 = drop_db(&linked[1], &quiet);
    assert!(l1 < -5.0, "linked: the quiet channel is turned down with the loud one ({l1} dB)");
    assert!((drop_db(&linked[0], &loud) - l1).abs() < 0.5, "linked: both channels get the same gain");
    assert!(drop_db(&split[1], &quiet).abs() < 0.1, "per channel: the quiet channel is untouched");
    assert!(drop_db(&split[0], &loud) < -5.0, "per channel: the loud channel is compressed");
}

#[test]
fn all_ratios_one_and_no_makeup_is_the_identity() {
    let frames = 20_000;
    let x: Vec<f32> = (0..frames).map(|n| 0.8 * ((n * 7919 % 2001) as f32 / 1000.0 - 1.0)).collect();
    let out = run("identity", "expand_ratio=1 comp_ratio=1 limit_db=0 makeup_db=0", std::slice::from_ref(&x), 0..0);
    let worst = x.iter().zip(&out[0]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst <= 1e-6, "worst difference {worst}");
}

#[test]
fn the_limiter_is_the_final_ceiling_even_with_makeup() {
    let p = params("makeup_db=12");
    assert!(static_curve(&p, -6.0) <= -1.0 + 1e-9, "the curve ends at the ceiling");
    let x = sine(-6.0, 1000.0, RATE as usize);
    let out = run("ceiling", "makeup_db=12 lookahead_ms=5", std::slice::from_ref(&x), 0..0);
    let top = db(peak(&out[0]));
    assert!(top <= -1.0 + 0.1, "peak {top} dB above the -1 dB ceiling");
}

#[test]
fn the_autogate_closes_below_its_threshold_and_opens_above() {
    let frames = RATE as usize;
    let mut x = sine(-50.0, 500.0, frames);
    x.extend(sine(-10.0, 500.0, frames));
    let out = effects::parse_params(&Dynamics, "gate_on=on autogate_db=-30 gate_release_ms=20").unwrap();
    let tmp = TempDir::new("autogate");
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let cancel = AtomicBool::new(false);
    let edit = effects::apply(&Dynamics, &out, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let mut y = vec![0.0f32; x.len()];
    edit.state.read(0, 0, &mut y).unwrap();
    let quiet = db(peak(&y[frames / 2..frames])) - -50.0;
    let loud = db(peak(&y[frames + frames / 2..])) - -10.0;
    assert!(quiet < -60.0, "below the threshold the gate is shut: {quiet:.1} dB");
    assert!(loud.abs() < 0.5, "above it the gate is open: {loud:.2} dB");
}
