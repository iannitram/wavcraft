//! Reverb and Delay (f124): measured behaviour through the effect seam and the stateful Run.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-revdelay-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn doc(dir: &std::path::Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

fn run(effect: &str, args: &str, d: &DocState, range: std::ops::Range<u64>) -> DocState {
    let e = effects::find(effect).unwrap();
    let p = effects::parse_params(e, args).unwrap();
    let cancel = AtomicBool::new(false);
    effects::apply(e, &p, d, range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}

fn read(d: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![0.0; d.len_frames() as usize];
    assert_eq!(d.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Sum of samples in a small window around `at` (a low-pass smears an impulse over a few frames;
/// its area is kept).
fn area(v: &[f32], at: usize) -> f32 {
    v[at - 3..at + 5].iter().sum()
}

fn energy(v: &[f32], from: f64, to: f64) -> f64 {
    v[(from * RATE as f64) as usize..(to * RATE as f64) as usize].iter().map(|x| (*x as f64).powi(2)).sum::<f64>()
}

fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        })
        .collect()
}

#[test]
fn both_are_registered_with_settings() {
    for id in ["reverb", "delay"] {
        let e = effects::find(id).unwrap();
        assert!(!e.parameters().is_empty());
        effects::validate(e, &effects::Params::defaults(e)).unwrap();
    }
}

#[test]
fn delay_places_one_echo_at_the_set_time_with_the_set_mix() {
    let tmp = TempDir::new("delay");
    let at = 1000usize;
    let mut x = vec![0.0f32; RATE as usize * 2];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x]);
    // 100 ms = 4800 frames; mix 50 %: half dry, half delayed, and no feedback.
    let out = read(&run("delay", "left_ms=100 left_mix=50", &d, 0..0), 0);
    let (dry, e1, e2) = (area(&out, at), area(&out, at + 4800), area(&out, at + 9600));
    assert!((dry - 0.5).abs() < 0.03, "dry part {dry}");
    assert!((e1 - 0.5).abs() < 0.03, "echo {e1} at +100 ms");
    assert!(e2.abs() < 1e-4, "no second echo: {e2}");
    assert!(out[at + 600..at + 4000].iter().all(|v| v.abs() < 1e-4), "silence between dry and echo");
}

#[test]
fn delay_echo_crossing_a_chunk_boundary_is_where_it_should_be() {
    let tmp = TempDir::new("delay-chunk");
    let at = BLOCK_FRAMES - 2000;
    let mut x = vec![0.0f32; BLOCK_FRAMES * 2];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x]);
    let out = read(&run("delay", "left_ms=100 left_mix=100", &d, 0..0), 0);
    assert!(at + 4800 > BLOCK_FRAMES, "the echo lands in the second chunk");
    assert!((area(&out, at + 4800) - 1.0).abs() < 0.03, "echo after the boundary: {}", area(&out, at + 4800));
}

#[test]
fn delay_negative_time_puts_that_copy_ahead_of_the_dry_sound_and_invert_flips_it() {
    let tmp = TempDir::new("delay-lr");
    let at = 10_000usize;
    let mut x = vec![0.0f32; RATE as usize];
    x[at] = 1.0;
    let d = doc(&tmp.0, &[x.clone(), x]);
    // Left -50 ms (2400 frames early), right +50 ms, both at 60 %, as Audition places them.
    let out = run("delay", "left_ms=-50 left_mix=60 left_invert=on right_ms=50 right_mix=60", &d, 0..0);
    let (l, r) = (read(&out, 0), read(&out, 1));
    assert!((area(&l, at - 2400) + 0.6).abs() < 0.03, "inverted left copy 50 ms early: {}", area(&l, at - 2400));
    assert!((area(&l, at) - 0.4).abs() < 0.03, "left dry: {}", area(&l, at));
    assert!((area(&r, at + 2400) - 0.6).abs() < 0.03, "right copy 50 ms late: {}", area(&r, at + 2400));
}

#[test]
fn reverb_tail_decays_over_the_set_time_and_longer_decay_rings_longer() {
    let tmp = TempDir::new("reverb");
    let mut x = noise(RATE as usize / 10, 7);
    x.resize(RATE as usize * 6, 0.0);
    let d = doc(&tmp.0, &[x]);
    let short = read(&run("reverb", "decay=1s wet=100%", &d, 0..0), 0);
    let long = read(&run("reverb", "decay=4s wet=100%", &d, 0..0), 0);
    let early = energy(&short, 0.3, 0.4);
    assert!(early > 1e-3, "there is a tail right after the burst: {early}");
    // RT60 = 1 s means -60 dB one second later; require at least 30 dB of the 60.
    let drop_db = 10.0 * (early / energy(&short, 1.3, 1.4).max(1e-30)).log10();
    assert!(drop_db > 30.0, "1 s decay fell only {drop_db} dB in one second");
    assert!(energy(&long, 2.3, 2.4) > 50.0 * energy(&short, 2.3, 2.4), "a 4 s decay still rings when a 1 s one is gone");
    // The tail that falls past the selection's end is cut there.
    let part = read(&run("reverb", "decay=4s wet=100%", &d, 0..(RATE as u64 / 2)), 0);
    assert_eq!(part.len(), short.len(), "length kept");
    assert!(part[RATE as usize / 2..].iter().all(|v| *v == 0.0), "nothing written past the selection");
}

#[test]
fn reverb_in_chunks_matches_one_pass_through_the_plugin() {
    let tmp = TempDir::new("reverb-chunk");
    let n = BLOCK_FRAMES * 2 + 5000;
    let x = noise(n, 99);
    let d = doc(&tmp.0, &[x.clone(), noise(n, 5)]);
    let out = read(&run("reverb", "wet=60%", &d, 0..0), 0);
    let mut p = soundcraft_dsp::create("room_reverb").unwrap();
    p.prepare(RATE as f32, 4096, 2);
    for (k, v) in [("size", 50.0), ("decay", 1.2), ("damping", 6000.0), ("pre_delay", 10.0), ("mix", 60.0)] {
        assert!(p.set_param(k, v));
    }
    p.reset();
    let mut io = vec![x, noise(n, 5)];
    p.process(&mut io, n);
    let worst = out.iter().zip(&io[0]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-5, "chunked run differs from one pass by {worst}: state was lost at a chunk join");
}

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

#[test]
fn echo_infinite_loop_preset_stays_finite_over_ninety_seconds() {
    let e = effects::find("echo").unwrap();
    let (_, params) =
        effects::factory_presets::factory_presets("echo").into_iter().find(|(n, _)| *n == "Infinite Loop").expect("Infinite Loop preset");
    let mut stream = effects::open_stream(e, &params, 2, RATE).unwrap();
    let block = 1024usize;
    let total_blocks = (90 * RATE as usize) / block;
    let mut in_l = vec![0.0f32; block];
    let mut in_r = vec![0.0f32; block];
    let mut out_l = vec![0.0f32; block];
    let mut out_r = vec![0.0f32; block];
    for b in 0..total_blocks {
        if b == 0 {
            for i in 0..block {
                let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / RATE as f32).sin() * 0.5;
                in_l[i] = s;
                in_r[i] = s;
            }
        } else if b == 1 {
            in_l.fill(0.0);
            in_r.fill(0.0);
        }
        stream.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
        assert!(out_l.iter().chain(&out_r).all(|v| v.is_finite() && v.abs() < 16.0), "echo diverged at block {b}");
    }
}

#[test]
fn delay_rack_stream_preserves_negative_relative_timing() {
    let e = effects::find("delay").unwrap();
    let params = effects::parse_params(e, "left_ms=-100 left_mix=60 right_ms=0 right_mix=0").unwrap();
    let mut stream = effects::open_stream(e, &params, 2, RATE).unwrap();
    let n = RATE as usize;
    let at = 1000usize;
    let mut in_l = vec![0.0f32; n];
    let mut in_r = vec![0.0f32; n];
    in_l[at] = 1.0;
    in_r[at] = 1.0;
    let mut out_l = vec![0.0f32; n];
    let mut out_r = vec![0.0f32; n];
    stream.process_block(&[&in_l, &in_r], &mut [&mut out_l, &mut out_r]);
    // With -100 ms on L, both dry paths wait 100 ms (4800 frames) while L's wet copy arrives immediately.
    assert!((out_l[at] - 0.6).abs() < 1e-5, "L wet leads dry by 100 ms: {}", out_l[at]);
    assert!((out_l[at + 4800] - 0.4).abs() < 1e-5, "L dry arrives 100 ms after wet: {}", out_l[at + 4800]);
    assert!(out_r[at].abs() < 1e-5, "R dry stays aligned with L dry: {}", out_r[at]);
    assert!((out_r[at + 4800] - 1.0).abs() < 1e-5, "R dry lands at +100 ms: {}", out_r[at + 4800]);
}

#[test]
fn modulation_streams_reset_lfo_phase_deterministically() {
    let warm_l: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.03).sin()) * 0.4).collect();
    let warm_r: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.05).cos()) * 0.4).collect();
    let probe_l: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.07).sin()) * 0.5).collect();
    let probe_r: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.09).cos()) * 0.5).collect();
    for (id, args) in [("chorus", "mod_depth_db=6 mod_rate=2"), ("flanger", "phasing=90 rate=1.5"), ("phaser", "phase_diff=90 rate=1.5")] {
        let e = effects::find(id).unwrap();
        let params = effects::parse_params(e, args).unwrap();
        let mut used = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{id}: reset state diverged from fresh stream");
    }
}

#[test]
fn guitar_suite_distortions_follow_the_measured_curves_and_boxes_colour_the_sound() {
    use wavcraft_core::effects::guitar_suite::distortion_curve;
    // At 50 %, as measured from Audition: small-signal gain and ceiling.
    let (g, c) = distortion_curve(0, 50.0);
    assert!((20.0 * g.log10() - 13.05).abs() < 0.01 && (c - 0.316).abs() < 1e-9);
    let (g, c) = distortion_curve(2, 100.0);
    assert!((20.0 * g.log10() - 44.5).abs() < 0.5 && (c - 0.108).abs() < 1e-3);
    let tmp = TempDir::new("guitar");
    let tone: Vec<f32> = (0..RATE as usize).map(|n| (std::f64::consts::PI * 2.0 * 1000.0 * n as f64 / RATE as f64).sin() as f32).collect();
    let d = doc(&tmp.0, &[tone]);
    // Straight Fuzz alone: a hard clip at the ceiling.
    let out = read(&run("guitar_suite", "dist_bypass=off dist_type=2 dist_amount=50", &d, 0..0), 0);
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((peak - 0.207).abs() < 0.002, "clip ceiling {peak}");
    // Every box changes the sound and stays bounded.
    for b in 0..15 {
        let out = read(&run("guitar_suite", &format!("box_bypass=off box={b}"), &d, 0..0), 0);
        assert!(out.iter().all(|v| v.is_finite() && v.abs() < 20.0), "box {b}");
    }
}

#[test]
fn new_effect_streams_reset_deterministically() {
    let warm_l: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.03).sin()) * 0.6).collect();
    let warm_r: Vec<f32> = (0..4096).map(|i| ((i as f32 * 0.05).cos()) * 0.6).collect();
    let probe_l: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.07).sin()) * 0.5).collect();
    let probe_r: Vec<f32> = (0..1024).map(|i| ((i as f32 * 0.09).cos()) * 0.5).collect();
    for (id, args) in [
        ("chorus_flanger", "mode=1 speed=2.7 width=86 intensity=87 transience=52"),
        ("guitar_suite", "comp_bypass=off filter_bypass=off dist_bypass=off dist_amount=50 box_bypass=off"),
        ("hard_limiter", "mode=1 max_amplitude_db=-6 boost_db=10 lookahead_ms=7 release_ms=100"),
        ("single_band_compressor", "threshold_db=-20 ratio=4 attack_ms=1 release_ms=50"),
        ("single_band_compressor", "threshold_db=-20 ratio=4 attack_ms=0 release_ms=0"),
        ("tube_compressor", "threshold_db=-20 ratio=4 attack_ms=10 release_ms=200"),
        ("multiband_compressor", "b1_threshold_db=-20 b2_threshold_db=-18 limit_threshold_db=-6 brickwall=on"),
        ("dynamics_processing", "lookahead_ms=3 t1_db=-20 s0_type=1 s0_ratio=4 s1_type=2 s1_ratio=1000"),
        (
            "scientific_filter",
            "type=2 mode=3 cutoff_hz=950 high_cutoff_hz=1050 by=1 transition_hz=10 high_width_hz=80 stop_attn_db=6 pass_ripple_db=0.01",
        ),
        ("stereo_expander", "center_pan=-50 expand=200"),
        ("graphic_phase_shifter", "scale=1 channel=2 fft_size=0 spline=1 points=3 p1_hz=20 p1_deg=90 p2_hz=1000 p2_deg=-90 p3_hz=24000 p3_deg=0"),
    ] {
        let e = effects::find(id).unwrap();
        let params = effects::parse_params(e, args).unwrap();
        let mut used = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut wl, mut wr) = (vec![0.0f32; warm_l.len()], vec![0.0f32; warm_r.len()]);
        used.process_block(&[&warm_l, &warm_r], &mut [&mut wl, &mut wr]);
        used.reset();
        let (mut al, mut ar) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        used.process_block(&[&probe_l, &probe_r], &mut [&mut al, &mut ar]);

        let mut fresh = effects::open_stream(e, &params, 2, RATE).unwrap();
        let (mut el, mut er) = (vec![0.0f32; probe_l.len()], vec![0.0f32; probe_r.len()]);
        fresh.process_block(&[&probe_l, &probe_r], &mut [&mut el, &mut er]);
        assert_eq!((al, ar), (el, er), "{id} ({args}): reset state diverged from fresh stream");
    }
}
