//! Phaser, guitar suite, and chorus/flanger factory presets.

use super::super::super::Effect;
use super::super::preset;

/// Appends factory presets for the phaser effect.
pub(in crate::effects::factory_presets) fn phaser(out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Stages, Intensity, Depth, Mod Rate, Phase Diff, Upper Freq, Feedback, Mix, Output Gain.
    let list: [(&'static str, [f64; 9]); 17] = [
        ("A Cup of Water", [4.0, 100.0, 22.5, 2.88, -180.0, 2265.0, 90.0, 100.0, 3.0]),
        ("Brainball", [5.0, 94.6, 100.0, 3.15, -28.0, 18793.0, 87.0, 78.0, -4.8]),
        ("Bubble Popper", [2.0, 100.0, 83.8, 0.86, -60.0, 1216.0, -61.0, 100.0, -1.0]),
        ("Cartoon Effect", [5.0, 94.6, 100.0, 0.5, -180.0, 18793.0, 90.0, 78.0, -4.8]),
        ("Crystalline Enmity", [6.0, 66.6, 86.5, 1.5, -60.0, 2250.0, 83.0, 50.0, 0.0]),
        ("Landing Lights", [3.0, 82.9, 31.5, 3.82, 135.0, 4700.0, -70.0, 50.0, 1.0]),
        ("Lo-Fi Phasing", [2.0, 100.0, 72.0, 2.43, 41.0, 54.0, 64.0, 100.0, -3.3]),
        ("Log Drummer", [6.0, 100.0, 0.9, 0.0, 180.0, 101.0, 88.0, 83.0, -2.0]),
        ("Magic Feather", [5.0, 25.1, 72.4, 0.77, 60.0, 13000.0, 33.0, 50.0, 0.0]),
        ("MegaPlexzor", [5.0, 100.0, 86.5, 1.44, -128.0, 2265.0, 90.0, 100.0, -12.6]),
        ("Over and Under", [6.0, 95.0, 96.6, 0.51, 45.0, 16314.0, 45.0, 86.0, 0.9]),
        ("Phase80", [6.0, 64.0, 97.6, 0.75, 94.0, 4967.0, 64.0, 93.0, 0.6]),
        ("Rubber Monster", [4.0, 100.0, 75.0, 4.91, -138.0, 129.0, -56.0, 100.0, 0.2]),
        ("Shimmer Phase", [6.0, 94.0, 87.4, 0.17, 110.0, 14000.0, 31.0, 84.0, 1.0]),
        ("Underwater", [6.0, 86.0, 76.2, 4.47, -31.0, 2251.0, 53.0, 87.0, 0.6]),
        ("Whistler's Brother", [2.0, 100.0, 37.8, 0.6, 92.0, 2180.0, -90.0, 50.0, 0.0]),
        ("Zed Lepplin", [6.0, 71.0, 89.8, 0.24, 94.0, 9913.0, -83.0, 83.0, 0.6]),
    ];
    for (name, v) in list {
        out.push((name, v.to_vec()));
    }
}

/// Appends factory presets for the guitar suite effect.
pub(in crate::effects::factory_presets) fn guitar_suite(out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Compressor Amount and Bypass; Filter, Type, Frequency, Resonance and Bypass; Distortion
    // Type, Amount and Bypass; Amplifier Box and Bypass; Mix.
    let list: [(&'static str, [f64; 13]); 18] = [
        ("Big And Dumb", [70.0, 0.0, 0.0, 0.0, 1000.0, 20.0, 1.0, 1.0, 72.0, 0.0, 4.0, 0.0, 100.0]),
        ("Breakfast of Radiation", [61.0, 0.0, 0.0, 2.0, 674.0, 100.0, 0.0, 0.0, 59.0, 0.0, 3.0, 0.0, 50.0]),
        ("Driven Box", [51.0, 0.0, 0.0, 0.0, 20000.0, 0.0, 1.0, 0.0, 50.0, 1.0, 6.0, 0.0, 100.0]),
        ("Drum Suite", [100.0, 0.0, 0.0, 0.0, 1000.0, 0.0, 1.0, 0.0, 44.0, 0.0, 13.0, 0.0, 50.0]),
        ("Drunken Filter", [29.0, 0.0, 5.0, 0.0, 522.0, 34.0, 0.0, 0.0, 56.0, 0.0, 6.0, 0.0, 100.0]),
        ("Fundamental Frequency", [0.0, 1.0, 5.0, 2.0, 420.0, 95.0, 0.0, 0.0, 0.0, 1.0, 9.0, 0.0, 50.0]),
        ("Gadget Kick", [50.0, 1.0, 0.0, 0.0, 180.0, 30.0, 0.0, 0.0, 30.0, 0.0, 0.0, 1.0, 50.0]),
        ("Grade A", [50.0, 1.0, 3.0, 1.0, 880.0, 50.0, 0.0, 2.0, 50.0, 0.0, 0.0, 1.0, 50.0]),
        ("Lowest Fidelity", [70.0, 0.0, 3.0, 2.0, 1549.0, 54.0, 0.0, 0.0, 55.0, 0.0, 6.0, 1.0, 100.0]),
        ("Metal Screamer", [0.0, 1.0, 2.0, 0.0, 20000.0, 0.0, 0.0, 2.0, 100.0, 0.0, 4.0, 0.0, 100.0]),
        ("Mix-n-Mojo", [100.0, 0.0, 1.0, 0.0, 6000.0, 30.0, 0.0, 0.0, 33.0, 0.0, 7.0, 0.0, 50.0]),
        ("Rez Box", [63.0, 0.0, 0.0, 0.0, 4593.0, 78.0, 0.0, 0.0, 46.0, 0.0, 1.0, 0.0, 100.0]),
        ("Ridiculous Resonance", [100.0, 0.0, 0.0, 0.0, 1876.0, 100.0, 0.0, 0.0, 69.0, 0.0, 9.0, 0.0, 100.0]),
        ("Slightly Burned", [0.0, 1.0, 1.0, 0.0, 20000.0, 48.0, 0.0, 1.0, 100.0, 0.0, 6.0, 1.0, 100.0]),
        ("Spasm", [50.0, 1.0, 6.0, 1.0, 1870.0, 100.0, 0.0, 2.0, 10.0, 0.0, 2.0, 0.0, 50.0]),
        ("Supermarket Speakers", [100.0, 0.0, 1.0, 1.0, 1876.0, 47.0, 0.0, 0.0, 44.0, 0.0, 9.0, 0.0, 89.0]),
        ("The Old School", [100.0, 0.0, 1.0, 2.0, 766.0, 0.0, 0.0, 2.0, 100.0, 0.0, 6.0, 1.0, 100.0]),
        ("Tin Can Telephony", [61.0, 0.0, 1.0, 2.0, 2800.0, 85.0, 0.0, 1.0, 0.0, 1.0, 2.0, 0.0, 50.0]),
    ];
    for (name, v) in list {
        out.push((name, v.to_vec()));
    }
}

/// Appends factory presets for the chorus/flanger effect.
pub(in crate::effects::factory_presets) fn chorus_flanger(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Mode (0 Chorus, 1 Flanger), Speed, Width, Intensity, Transience.
    for (name, mode, speed, width, intensity, transience) in [
        ("Aggressive Flange", 1.0, 2.7, 86.0, 87.0, 52.0),
        ("Heavy Chorus", 0.0, 3.9, 16.0, 100.0, 81.0),
        ("High Voice", 0.0, 2.2, 33.0, 59.0, 0.0),
        ("Metallic Vibrato", 1.0, 10.0, 17.0, 100.0, 0.0),
        ("Mild Tension", 0.0, 1.4, 76.0, 69.0, 66.0),
        ("Smooth Chorus", 0.0, 0.1, 100.0, 83.0, 30.0),
        ("Springy Flanger", 1.0, 5.1, 83.0, 33.0, 20.0),
        ("Subtle Flanger", 1.0, 2.1, 17.0, 33.0, 0.0),
        ("Swirl Pool", 0.0, 0.1, 100.0, 89.0, 70.0),
        ("Thick Chorus", 0.0, 6.0, 47.0, 100.0, 0.0),
        ("Vocal Thickening", 0.0, 2.0, 100.0, 37.0, 0.0),
        ("Water Flange", 1.0, 0.9, 58.0, 73.0, 86.0),
    ] {
        out.push(preset(e, name, &[("mode", mode), ("speed", speed), ("width", width), ("intensity", intensity), ("transience", transience)]));
    }
}
