use super::super::open_stream;
use super::*;

const RATE: u32 = 48_000;

/// A second of a sine at `hz` and `db`, through `mode`: the output's level over its last half, dB.
fn level(mode: f64, hz: f64, db: f64) -> f64 {
    let amp = 10f64.powf(db / 20.0);
    let x: Vec<f32> = (0..RATE).map(|n| (amp * (2.0 * std::f64::consts::PI * hz * f64::from(n) / f64::from(RATE)).sin()) as f32).collect();
    let mut y = vec![0.0f32; x.len()];
    open_stream(&VocalEnhancer, &[mode], 1, RATE).unwrap().process_block(&[&x], &mut [&mut y]);
    let half = &y[y.len() / 2..];
    20.0 * (half.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / half.len() as f64 * 2.0).sqrt().log10()
}

#[test]
fn quiet_tones_get_the_measured_gain() {
    // (mode, Hz, gain in dB), from Audition's output at -50 dBFS.
    for (mode, hz, want) in [
        (0.0, 60.0, -15.42),
        (0.0, 200.0, 6.08),
        (0.0, 1000.0, 4.45),
        (0.0, 3000.0, 6.0),
        (0.0, 15000.0, 0.28),
        (1.0, 100.0, -16.59),
        (1.0, 1000.0, 4.3),
        (1.0, 5000.0, 6.72),
        (2.0, 40.0, -4.61),
        (2.0, 300.0, 0.28),
        (2.0, 2500.0, -5.47),
    ] {
        let got = level(mode, hz, -50.0) + 50.0;
        assert!((got - want).abs() < 0.1, "{} at {hz} Hz: {got} dB, wanted {want}", MODES[mode as usize]);
    }
}

#[test]
fn loud_tones_are_compressed_as_measured() {
    // (mode, input dBFS, output dBFS) at 1 kHz.
    for (mode, db, want) in [(0.0, -12.0, -9.79), (0.0, -6.0, -8.58), (1.0, -6.0, -8.6), (2.0, -6.0, -10.32), (2.0, 0.0, -8.68)] {
        let got = level(mode, 1000.0, db);
        assert!((got - want).abs() < 0.3, "{} at {db} dBFS: {got}, wanted {want}", MODES[mode as usize]);
    }
}

#[test]
fn both_channels_share_one_gain() {
    let loud: Vec<f32> = (0..RATE).map(|n| (n as f32 * 0.13).sin()).collect();
    let quiet: Vec<f32> = loud.iter().map(|v| v * 0.01).collect();
    let (mut a, mut b) = (vec![0.0f32; loud.len()], vec![0.0f32; loud.len()]);
    open_stream(&VocalEnhancer, &[2.0], 2, RATE).unwrap().process_block(&[&loud, &quiet], &mut [&mut a, &mut b]);
    for (l, q) in a.iter().zip(&b).skip(24_000) {
        assert!((l * 0.01 - q).abs() < 1e-5);
    }
}

#[test]
fn the_voice_modes_fade_in_a_sudden_tone() {
    // A -20 dBFS tone out of silence. Level over 10 ms from its start, 10 ms in and 50 ms in,
    // against the same tone settled: Audition's Low Tone gives -23.5, -10 and 0 dB at 1 kHz.
    let x: Vec<f32> = (0..RATE).map(|n| if n < 9600 { 0.0 } else { (f64::from(n - 9600) * 0.1309).sin() as f32 * 0.1 }).collect();
    let run = |mode: f64| {
        let mut y = vec![0.0f32; x.len()];
        open_stream(&VocalEnhancer, &[mode], 1, RATE).unwrap().process_block(&[&x], &mut [&mut y]);
        let power = |at: usize| y[at..at + 480].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        [0, 480, 2400].map(|n| 10.0 * (power(9648 + n) / power(40_000)).log10())
    };
    let [start, middle, end] = run(0.0);
    assert!((start + 23.5).abs() < 3.0 && (middle + 10.0).abs() < 2.0 && end.abs() < 0.1, "{start} {middle} {end}");
    assert!(run(2.0)[0].abs() < 1.0);
}

#[test]
fn process_block_handles_empty_and_mismatched_buffers() {
    let mut s = open_stream(&VocalEnhancer, &[0.0], 2, RATE).unwrap();
    s.process_block(&[], &mut []);
    let (mut e0, mut e1) = (Vec::new(), Vec::new());
    s.process_block(&[&[], &[]], &mut [&mut e0, &mut e1]);
    let (in0, in1) = (vec![0.25f32; 64], vec![-0.25f32; 17]);
    let (mut out0, mut out1) = (vec![0.0f32; 64], vec![0.0f32; 17]);
    s.process_block(&[&in0, &in1], &mut [&mut out0, &mut out1]);
    assert!(out0.iter().chain(&out1).all(|v| v.is_finite()));
    let (mut m0, mut m1) = (vec![0.0f32; 32], vec![0.0f32; 32]);
    s.process_block(&[&in0[..32]], &mut [&mut m0, &mut m1]);
    let in2 = vec![0.1f32; 32];
    s.process_block(&[&in0[..32], &in1[..16], &in2], &mut [&mut m0]);
    assert!(m0.iter().chain(&m1).all(|v| v.is_finite()));
}
