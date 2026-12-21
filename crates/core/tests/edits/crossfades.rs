//! Crossfade click-elimination and exact fade span length verification on 1 kHz tones.

use std::io;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{NONE, RATE, TempDir, content, doc_from, fade_spans, store};

/// Generate a 1 kHz full-scale sine wave of `frames` samples starting at `phase`.
pub(crate) fn sine(frames: usize, phase: f64) -> Vec<f32> {
    (0..frames).map(|n| (std::f64::consts::TAU * 1_000.0 * n as f64 / f64::from(RATE) + phase).sin() as f32).collect()
}

/// Return the largest absolute frame-to-frame difference in `x`.
pub(crate) fn max_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// Convert a frame count at [`RATE`] into a [`Duration`].
fn frames_dur(frames: u64) -> Duration {
    Duration::from_secs_f64(frames as f64 / f64::from(RATE))
}

/// The most a crossfade's steps may exceed the sine's own largest step. No crossfade between two
/// sines that meet out of phase can stay strictly inside the sine's step: the phase has to move
/// across the fade, which briefly raises the frequency. Measured worst cases over every phase for
/// this curve (raised cosine, gains summing to 1): 6.6 % at 64 frames, 3.1 % at 96 (2 ms), 0.5 %
/// at 240 (5 ms); an equal-power curve: 41-43 %; a hard splice: up to 864 %.
///
/// **These hold for a full-scale sine at 1 kHz and above only** (the tests use 1 kHz), not for
/// any audio. Lower down, the sine's own largest step shrinks while the 2 ms fade's slope does
/// not, so the ratio grows without any discontinuity: a Linux handheld measured Delete at 1.43 × at
/// 220 Hz and 4.12 × at 50 Hz, Paste at 1.10 × and 1.43 × (the Linux handheld review's W6,
/// 2026-10-16). At 50 Hz that step is about 0.027 of full scale, which is the fade's own slope,
/// not a click. A test of "no click" at low frequencies needs another measure (for example the
/// step against the fade's slope); none is written yet.
const STEP_TOLERANCE_64: f32 = 1.07;
const STEP_TOLERANCE_96: f32 = 1.035;

/// Test 8: a 64-frame crossfade where the middle of a full-scale 1 kHz sine is deleted leaves no
/// step bigger than the sine's own (within [`STEP_TOLERANCE_64`]), whatever phase the two sides
/// meet at, and the same deletes without a crossfade do click.
#[test]
fn crossfaded_delete_join_has_no_click() {
    let dir = TempDir::new("t8");
    let s = store(&dir.0.join("s"), 64 << 20);
    let x = sine(2 * RATE as usize, 0.0);
    let limit = max_step(&x);
    let doc = doc_from(&s, &[x], BLOCK_FRAMES);
    let xf = Crossfades { cut_join: frames_dur(64), edge: Duration::ZERO };
    let mut worst = 0.0f32;
    let mut worst_hard = 0.0f32;
    // The sine's period is 48 frames: these 48 lengths meet it at every phase.
    for k in 0..48u64 {
        let r = 30_000..30_000 + 20_000 + k;
        let out = edit::delete(&doc, r.clone(), ChannelMask::ALL, xf).unwrap().state;
        let step = max_step(&content(&out)[0]);
        worst = worst.max(step / limit);
        assert!(step <= limit * STEP_TOLERANCE_64, "delete of {r:?}: step {step} > the sine's {limit}");
        assert_eq!(fade_spans(&doc, &out), vec![(30_000 - 32, 64)], "delete of {r:?}");
        let hard = edit::delete(&doc, r, ChannelMask::ALL, NONE).unwrap().state;
        worst_hard = worst_hard.max(max_step(&content(&hard)[0]) / limit);
    }
    println!("64-frame delete join: worst step {worst:.4} x the sine's own; without a crossfade {worst_hard:.4} x");
    assert!(worst_hard > 5.0);
}

/// Test 9d: default crossfades (2 ms / 5 ms) inside a full-scale 1 kHz sine: a Delete, a paste, a
/// Silence and a `replace_range` at -6 dB leave no click, and each fade is its stated length to
/// the frame.
#[test]
fn default_crossfades_leave_no_click_and_have_their_lengths() {
    let dir = TempDir::new("t9d");
    let s = store(&dir.0.join("s"), 64 << 20);
    let x = sine(3 * RATE as usize, 0.3);
    let limit = max_step(&x);
    let doc = doc_from(&s, &[x], BLOCK_FRAMES);
    let xf = Crossfades::default();
    let (join, edge) = (Crossfades::frames(xf.cut_join, RATE), Crossfades::frames(xf.edge, RATE));
    assert_eq!((join, edge), (96, 240));
    let no_click = |d: &DocState, what: &str| {
        let step = max_step(&content(d)[0]);
        println!("{what}: worst step {:.4} x the sine's own", step / limit);
        assert!(step <= limit * STEP_TOLERANCE_96, "{what}: step {step} > the sine's {limit}");
    };

    let del = edit::delete(&doc, 50_017..90_000, ChannelMask::ALL, xf).unwrap().state;
    no_click(&del, "delete");
    assert_eq!(fade_spans(&doc, &del), vec![(50_017 - 48, 96)]);
    // Every phase the two sides can meet at.
    for k in 0..48u64 {
        let d = edit::delete(&doc, 50_000..80_000 + k, ChannelMask::ALL, xf).unwrap().state;
        let step = max_step(&content(&d)[0]);
        assert!(step <= limit * STEP_TOLERANCE_96, "delete 50000..{}: step {step} > the sine's {limit}", 80_000 + k);
    }

    // A clip of the sine at another phase, pasted in and over a range.
    let clip = edit::copy(&doc, 1_011..20_000, ChannelMask::ALL).unwrap();
    let ins = edit::paste(&doc, PasteAt::Insert(70_005), &clip, ChannelMask::ALL, xf).unwrap().state;
    no_click(&ins, "paste insert");
    let l = 20_000 - 1_011;
    assert_eq!(fade_spans(&doc, &ins), vec![(70_005, 240), (70_005 + l - 240, 240)]);
    let over = edit::paste(&doc, PasteAt::Replace(70_005..80_000), &clip, ChannelMask::ALL, xf).unwrap().state;
    no_click(&over, "paste over");
    assert_eq!(fade_spans(&doc, &over), vec![(70_005, 240), (70_005 + l - 240, 240)]);

    let sil = edit::silence(&doc, 40_003..60_000, ChannelMask::ALL, xf).unwrap().state;
    no_click(&sil, "silence");
    assert_eq!(fade_spans(&doc, &sil), vec![(40_003, 240), (60_000 - 240, 240)]);
    assert!(content(&sil)[0][40_003 + 240..60_000 - 240].iter().all(|v| *v == 0.0));

    let ins_sil = edit::insert_silence(&doc, 40_003, 10_000, xf).unwrap().state;
    no_click(&ins_sil, "insert silence");
    assert_eq!(fade_spans(&doc, &ins_sil), vec![(40_003, 240), (50_003 - 240, 240)]);

    let gain = 10f32.powf(-6.0 / 20.0);
    let fx = |_: u64, i: &[&[f32]], o: &mut [&mut [f32]]| -> io::Result<()> {
        for (a, b) in i[0].iter().zip(o[0].iter_mut()) {
            *b = a * gain;
        }
        Ok(())
    };
    let r = 30_001..100_000u64;
    let quiet = edit::replace_range(&doc, r.clone(), ChannelMask::ALL, "Amplify", xf, &AtomicBool::new(false), fx).unwrap().state;
    no_click(&quiet, "replace_range -6 dB");
    let hard = edit::replace_range(&doc, r.clone(), ChannelMask::ALL, "Amplify", NONE, &AtomicBool::new(false), fx).unwrap().state;
    let (a, b) = (&content(&quiet)[0], &content(&hard)[0]);
    let differs: Vec<usize> = (0..a.len()).filter(|&i| a[i].to_bits() != b[i].to_bits()).collect();
    assert!(differs.iter().all(|&i| (30_001..30_001 + 240).contains(&(i as u64)) || (100_000 - 240..100_000).contains(&(i as u64))));
    let ch = quiet.channel(0).unwrap();
    for at in [30_001, 30_001 + 240, 100_000 - 240, 100_000] {
        assert_eq!(ch.locate(at).unwrap().1, 0, "a piece starts at {at}");
    }
}
