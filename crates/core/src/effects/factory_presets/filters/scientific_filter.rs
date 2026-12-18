//! Scientific Filter factory presets.

pub(in super::super) fn scientific_filter(out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Type, Mode, Cutoff, High Cutoff, set by (0 Order, 1 Transition), Order, Transition
    // Bandwidth, Stop Attn, Pass ripple, Gain, High width. Presets set by order show both
    // widths as an eighth of their cutoff.
    for (name, values) in [
        ("60Hz Hum Notch Filter", [0.0, 3.0, 59.0, 61.0, 0.0, 3.0, 7.37, 10.0, 0.0, 0.0, 7.625]),
        ("Drop Off Below 250Hz", [1.0, 1.0, 250.0, 16000.01, 0.0, 10.0, 31.25, 10.0, 0.0, 0.0, 2000.0]),
        ("Hiss Cut (above 10kHz)", [2.0, 0.0, 9999.98, 2646.0, 0.0, 10.0, 1250.0, 10.0, 0.0, 0.0, 330.75]),
        ("Leave the Bass (10Hz to 400Hz)", [2.0, 2.0, 10.0, 400.0, 0.0, 3.0, 1.25, 10.0, 1.0, 0.0, 50.0]),
        ("Notch around 1kHz by 6dB", [2.0, 3.0, 950.0, 1050.0, 1.0, 12.0, 10.0, 6.0, 0.01, 0.0, 80.0]),
        ("Remove Subsonic Rumble", [1.0, 1.0, 28.0, 5000.01, 0.0, 30.0, 3.5, 10.0, 0.0, 0.0, 625.0]),
        ("Strictly 1kHz", [1.0, 2.0, 500.0, 1500.0, 1.0, 66.0, 62.5, 15.0, 0.0, 3.0, 187.5]),
    ] {
        out.push((name, values.to_vec()));
    }
}
