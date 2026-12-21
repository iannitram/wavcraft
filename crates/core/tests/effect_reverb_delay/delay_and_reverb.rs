//! Effect registration, delay timing/inversion, and reverb decay/chunking tests.

use wavcraft_core::effects;
use wavcraft_core::store::BLOCK_FRAMES;

use super::helpers::{RATE, TempDir, area, doc, energy, noise, read, run};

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
