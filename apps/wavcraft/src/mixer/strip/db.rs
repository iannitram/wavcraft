//! Linear gain-to-dB conversion and dB readout formatting.

pub fn gain_to_db(g: f32) -> f32 {
    if g <= 1e-7 { -144.0 } else { 20.0 * g.log10() }
}

/// dB text for a fader or a meter: `-inf` at the floor.
pub fn db_text(db: f32) -> String {
    if db <= -143.0 { "-inf".to_string() } else { format!("{db:.1}") }
}
