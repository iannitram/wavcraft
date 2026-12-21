//! Signal, click, multi-tone, and speech-mix content verification tests for the test kit.

use super::{TempDir, audio, kit, open};
use wavcraft_testkit::*;

#[test]
fn pink_is_at_minus_30_dbfs_and_falls_with_frequency() {
    let dir = kit("pink");
    let doc = open(&dir.0, PINK);
    let x: Vec<f64> = audio(&doc).channels[0].iter().map(|v| f64::from(*v)).collect();
    assert!((rms_dbfs(&x) + 30.0).abs() < 0.05, "{} dBFS", rms_dbfs(&x));
    // Pink: the first difference (a rough high-pass) holds less power than the signal. White
    // noise would hold twice as much (+3 dB).
    let diff: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(rms_dbfs(&diff) < rms_dbfs(&x) - 3.0, "{} vs {}", rms_dbfs(&diff), rms_dbfs(&x));
}

#[test]
fn left_and_right_hold_different_tones() {
    let dir = kit("lr");
    let doc = open(&dir.0, LR);
    let ups = |ch: &[f32]| ch.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    // 30 s of 440 Hz and 660 Hz, give or take the first crossing.
    assert!(ups(&audio(&doc).channels[0]).abs_diff(30 * 440) <= 1);
    assert!(ups(&audio(&doc).channels[1]).abs_diff(30 * 660) <= 1);
    assert_eq!(doc.info.sample_format, wavcraft_core::SampleFormat::Float32);
}

#[test]
fn the_clicks_are_where_the_sidecar_says_and_nowhere_else() {
    let dir = kit("clicks");
    let doc = open(&dir.0, CLICKS);
    let listed: Vec<(usize, i32)> = std::fs::read_to_string(dir.0.join(CLICKS_TXT))
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let mut it = l.split_whitespace();
            (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap())
        })
        .collect();
    assert!(listed.len() > 40);
    let found: Vec<(usize, i32)> =
        audio(&doc).channels[0].iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(n, v)| (n, (*v * 32_768.0) as i32)).collect();
    assert_eq!(found, listed);
    // The waveform overview keeps a one-sample click visible when zoomed all the way out.
    let cols = doc.waveform_columns(0, 0.0, doc.frames() as f64, 1000);
    assert!(cols.iter().any(|(_, hi)| *hi == 0.5) && cols.iter().any(|(lo, _)| *lo == -0.5));
}

#[test]
fn the_ten_minute_file_holds_its_four_tones() {
    let dir = kit("tones");
    let doc = open(&dir.0, TONES);
    let whole = audio(&doc);
    let x = &whole.channels[0];
    for (start, len, _) in TONE_LIST {
        let mid = ((start + len / 2.0) * 48_000.0) as usize;
        let around = &x[mid - 100..mid + 100];
        assert!(around.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.4, "tone at {start} s");
    }
    let quiet = &x[10 * 48_000..11 * 48_000];
    assert!(quiet.iter().all(|v| v.abs() <= 0.0011));
}

#[test]
fn speech_and_noise_mix_at_the_snr_asked_for() {
    let dir = TempDir::new("speech");
    let inputs = TempDir::new("speech-in");
    // A stand-in "speech" (a tone that comes and goes) and a shorter noise file that has to loop.
    let speech = inputs.0.join("speech.wav");
    let noise = inputs.0.join("noise.wav");
    let mut w = WavWriter::create(&speech, 1, 16_000, Encoding::Float32, 32_000).unwrap();
    w.write(&(0..32_000).map(|n| if (n / 4000) % 2 == 0 { 0.3 * (n as f64 * 0.2).sin() } else { 0.0 }).collect::<Vec<_>>()).unwrap();
    w.finish().unwrap();
    let mut rng = Rng::new(1, "noise");
    let mut w = WavWriter::create(&noise, 1, 16_000, Encoding::Float32, 5_000).unwrap();
    w.write(&(0..5_000).map(|_| rng.signed() * 0.1).collect::<Vec<_>>()).unwrap();
    w.finish().unwrap();
    let paths = write_kit(&dir.0, &KitOptions { speech: Some((speech, noise)), ..KitOptions::default() }).unwrap();
    for name in [SPEECH_CLEAN, SPEECH_SNR10, SPEECH_SNR20, SPEECH_TXT] {
        assert!(paths.contains(&dir.0.join(name)), "{name}");
    }
    let clean = open(&dir.0, SPEECH_CLEAN);
    let power = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    for (name, snr) in [(SPEECH_SNR10, 10.0), (SPEECH_SNR20, 20.0)] {
        let mixed = open(&dir.0, name);
        assert_eq!(mixed.frames(), 32_000);
        let noise: Vec<f32> = audio(&mixed).channels[0].iter().zip(&audio(&clean).channels[0]).map(|(m, c)| m - c).collect();
        let got = 10.0 * (power(&audio(&clean).channels[0]) / power(&noise)).log10();
        assert!((got - snr).abs() < 0.05, "{name}: {got} dB");
    }
    // Without both inputs nothing is mixed.
    assert!(!kit("no-speech").0.join(SPEECH_CLEAN).exists());
}
