/// A level in dBFS; `None` for silence (minus infinity).
pub fn dbfs(amplitude: f32) -> Option<f32> {
    let a = amplitude.abs();
    (a.is_finite() && a > 0.0).then(|| 20.0 * a.log10())
}

/// "-6.02 dBFS", or "-inf dBFS" for silence.
pub fn dbfs_text(amplitude: f32) -> String {
    match dbfs(amplitude) {
        Some(db) => format!("{db:.2} dBFS"),
        None => "-inf dBFS".to_string(),
    }
}

/// "440 Hz", "1.50 kHz".
pub fn hz_text(hz: f32) -> String {
    if hz >= 1000.0 { format!("{:.2} kHz", hz / 1000.0) } else { format!("{hz:.0} Hz") }
}

/// "0.35 s", "2.1 s", "1 min 5 s": how long an operation took.
pub fn duration_text(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{:.1} s", ms as f64 / 1000.0)
    } else {
        format!("{} min {} s", ms / 60_000, ms / 1000 % 60)
    }
}
