//! Delay and echo factory presets.

use super::super::Effect;
use super::preset;

pub(super) fn delay(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Left time, mix, invert; right time, mix, invert. "Bounce" and "Slap Back" load the
    // defaults in Audition too.
    for (name, l, lm, li, r, rm, ri) in [
        ("100ms Delay on Left", 100.0, 50.0, 0.0, 0.0, 50.0, 0.0),
        ("Bounce", 120.0, 75.0, 0.0, 180.0, 65.0, 0.0),
        ("Dueling Drunk Drummers", -482.0, 43.0, 1.0, 284.0, 57.0, 0.0),
        ("Mono Repeater", 120.0, 65.0, 0.0, 0.0, 100.0, 0.0),
        ("Out of Time", -500.0, 75.0, 0.0, 333.0, 65.0, 0.0),
        ("Rich Double", 60.0, 75.0, 0.0, 65.0, 65.0, 0.0),
        ("Rockabilly", 150.0, 50.0, 0.0, 150.0, 50.0, 0.0),
        ("Room Ambience", 110.0, 24.0, 0.0, 126.7, 23.0, 0.0),
        ("Slap Back", 120.0, 75.0, 0.0, 180.0, 65.0, 0.0),
        ("Spatial Echo", -200.0, 60.0, 0.0, 200.0, 60.0, 0.0),
        ("Stutter", 75.0, 75.0, 0.0, 75.0, 65.0, 0.0),
        ("Tape Slap", -200.0, 80.0, 0.0, 200.0, 80.0, 0.0),
        ("Wide Max Delay", -500.0, 50.0, 1.0, 500.0, 50.0, 0.0),
    ] {
        let set = [("left_ms", l), ("left_mix", lm), ("left_invert", li), ("right_ms", r), ("right_mix", rm), ("right_invert", ri)];
        out.push(preset(e, name, &set));
    }
}

pub(super) fn echo(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Left time, feedback, level; right time, feedback, level; the eight band gains;
    // Echo Bounce.
    #[allow(clippy::type_complexity)]
    let list: [(&'static str, [f64; 6], [f64; 8], bool); 13] = [
        ("Analog Delay", [800.0, 50.0, 85.01, 800.0, 50.0, 85.01], [-9.8, -9.9, -4.1, 4.5, 2.0, 1.0, 0.5, 0.0], false),
        ("Danger - Sci Fi Cliche Approaching", [2000.0, 75.0, 100.0, 200.0, 75.0, 100.0], [-9.8, 0.0, 1.0, -9.5, 1.0, -2.0, 1.0, 0.0], false),
        ("Delicate Whispers", [1800.0, 60.0, 75.0, 277.0, 60.0, 75.0], [-15.0, -15.0, -15.0, -15.0, -15.0, 1.0, 1.5, 2.0], false),
        ("Echo Weighted Left", [200.0, 40.0, 75.0, 100.0, 40.0, 75.0], [-4.4, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], false),
        ("Echo Weighted Right", [100.0, 40.0, 75.0, 200.0, 40.0, 75.0], [-4.5, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], false),
        ("Formant Delay", [1000.0, 70.0, 85.01, 1000.0, 70.0, 85.01], [-9.8, -9.9, -6.7, -4.0, -2.4, -1.0, -1.2, -4.0], false),
        ("Hi-Pass Delay", [400.0, 50.0, 85.01, 800.0, 50.0, 85.01], [-15.0, -15.0, -15.0, -15.0, 1.0, 2.0, 3.0, 4.0], false),
        ("Infinite Loop", [600.0, 80.0, 75.0, 600.0, 80.0, 75.0], [9.8, 9.8, 9.6, 0.5, -2.4, 0.5, -1.1, 0.0], false),
        ("Low-Pass Delay", [348.8, 64.04, 85.01, 232.6, 64.04, 85.01], [-5.0, -3.0, -2.0, 1.0, -2.4, -7.0, -3.0, -3.0], false),
        ("Spooky", [200.0, 70.0, 100.0, 200.0, 70.0, 100.0], [-9.8, -9.9, -9.6, 1.0, -2.2, -4.7, -9.5, -15.0], true),
        ("Springy Telephone", [160.0, 64.04, 85.01, 160.0, 64.04, 85.01], [-9.8, -9.9, -9.6, -9.5, 4.0, -7.0, -1.1, 0.0], false),
        ("Stereo Vocals", [250.0, 64.04, 30.0, 200.0, 64.04, 30.0], [-9.8, -9.9, -9.6, 0.0, 2.0, 0.0, -1.1, 0.0], false),
        ("Synthesizing SMPTE", [80.0, 45.0, 75.0, 80.0, 45.0, 75.0], [-4.5, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], true),
    ];
    for (name, lr, eq, bounce) in list {
        let (_, mut v) = preset(e, name, &[]);
        v[..6].copy_from_slice(&lr);
        v[super::super::echo::EQ..super::super::echo::EQ + 8].copy_from_slice(&eq);
        v[super::super::echo::BOUNCE] = if bounce { 1.0 } else { 0.0 };
        out.push((name, v));
    }
}

pub(super) fn analog_delay(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Mode (0 Tape, 1 Tape/Tube, 2 Analog), Dry Out, Wet Out, Delay, Feedback, Trash, Spread.
    for (name, mode, dry, wet, ms, fb, trash, spread) in [
        ("50's Slapback", 2.0, 100.0, 37.0, 160.0, 0.0, 92.0, 0.0),
        ("Call of Kaifu", 2.0, 100.0, 100.0, 427.0, 82.0, 40.0, 168.0),
        ("Canyon Echoes", 0.0, 100.0, 55.0, 749.0, 25.0, 58.0, 72.0),
        ("Crazy Train", 2.0, 100.0, 55.0, 333.0, 22.0, 67.0, 87.0),
        ("Dagon Lives!", 1.0, 100.0, 66.0, 1999.0, 160.0, 60.0, 0.0),
        ("Delay to Wash", 1.0, 34.0, 62.0, 1751.0, 132.0, 100.0, 0.0),
        ("Drain Pipe", 0.0, 100.0, 72.0, 56.0, 35.0, 71.0, 173.0),
        ("Dub Delay", 2.0, 100.0, 70.0, 215.0, 73.0, 85.0, 0.0),
        ("Guitar Pedal", 1.0, 64.0, 62.0, 550.0, 79.0, 66.0, 92.0),
        ("Hot Fusion", 1.0, 0.0, 81.0, 875.0, 170.0, 80.0, 164.0),
        ("Idling Semi", 1.0, 100.0, 12.0, 125.0, 142.0, 89.0, 79.0),
        ("Jellyphone", 0.0, 80.0, 65.0, 250.0, 12.0, 93.0, 50.0),
        ("Monster Truck Rally", 2.0, 100.0, 50.0, 125.0, 30.0, 59.0, 150.0),
        ("Nightmare Steps", 2.0, 19.0, 76.0, 500.0, 85.0, 59.0, 160.0),
        ("Plastic 1968s", 2.0, 100.0, 71.0, 795.0, 9.0, 16.0, 161.0),
        ("Public Address", 1.0, 100.0, 55.0, 149.0, 20.0, 85.0, 87.0),
        ("Quagmire 120", 0.0, 0.0, 100.0, 8000.0, 89.0, 90.0, 0.0),
        ("Robot Voice", 0.0, 100.0, 62.0, 50.0, 33.0, 100.0, 0.0),
        ("Round-robin Delay", 0.0, 100.0, 80.0, 1800.0, 50.0, 50.0, 100.0),
        ("Triplet Refrain", 2.0, 50.0, 53.0, 333.0, 50.0, 20.0, 140.0),
    ] {
        let set = [("mode", mode), ("dry", dry), ("wet", wet), ("delay_ms", ms), ("feedback", fb), ("trash", trash), ("spread", spread)];
        out.push(preset(e, name, &set));
    }
}

/// Add all 14 named Audition Studio Reverb presets after `(Default)`.
pub(super) fn studio_reverb(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    #[allow(clippy::type_complexity)]
    let list: [(&'static str, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64); 14] = [
        ("Drum Plate (large)", 70.0, 2500.0, 52.0, 25.0, 13_800.0, 50.0, 50.0, 50.0, 65.0, 35.0),
        ("Drum Plate (medium)", 80.0, 3500.0, 50.0, 100.0, 12_000.0, 500.0, 30.0, 30.0, 70.0, 30.0),
        ("Drum Plate (small)", 60.0, 2000.0, 30.0, 60.0, 14_000.0, 525.0, 20.0, 0.0, 60.0, 40.0),
        ("Great Hall", 70.0, 6000.0, 20.0, 85.0, 4000.0, 300.0, 100.0, 70.0, 60.0, 40.0),
        ("Guitar Amp Verb (mono)", 20.0, 3500.0, 0.0, 9.0, 20_000.0, 500.0, 0.0, 0.0, 70.0, 30.0),
        ("Guitar Amp Verb (stereo)", 20.0, 3500.0, 60.0, 100.0, 14_500.0, 500.0, 0.0, 0.0, 70.0, 30.0),
        ("Mastering Reverb", 30.0, 500.0, 30.0, 40.0, 14_001.0, 600.0, 40.0, 20.0, 80.0, 20.0),
        ("Outside Club", 100.0, 2000.0, 100.0, 50.0, 897.0, 385.0, 80.0, 20.0, 0.0, 80.0),
        ("Room Ambience 1", 50.0, 1000.0, 40.0, 90.0, 9000.0, 250.0, 15.0, 10.0, 80.0, 20.0),
        ("Room Ambience 2", 30.0, 1600.0, 40.0, 30.0, 6500.0, 225.0, 0.0, 20.0, 70.0, 30.0),
        ("Swirly Reverb", 70.0, 2500.0, 52.0, 25.0, 13_800.0, 800.0, 50.0, 50.0, 75.0, 25.0),
        ("Vocal Reverb (large)", 100.0, 5250.0, 30.0, 96.0, 6000.0, 550.0, 50.0, 85.0, 50.0, 50.0),
        ("Vocal Reverb (medium)", 90.0, 3500.0, 40.0, 90.0, 5800.0, 350.0, 35.0, 70.0, 60.0, 40.0),
        ("Vocal Reverb (small)", 10.0, 2400.0, 60.0, 100.0, 6000.0, 400.0, 80.0, 100.0, 70.0, 30.0),
    ];
    for (name, room, decay, er, width, hi, lo, damp, diff, dry, wet) in list {
        let set = [
            ("room_size", room),
            ("decay_ms", decay),
            ("early_reflections", er),
            ("width", width),
            ("high_cut_hz", hi),
            ("low_cut_hz", lo),
            ("damping", damp),
            ("diffusion", diff),
            ("dry", dry),
            ("wet", wet),
        ];
        out.push(preset(e, name, &set));
    }
}
