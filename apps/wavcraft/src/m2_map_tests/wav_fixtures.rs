//! Synthetic mono WAV fixture generators for Episode Map headless tests.

use std::path::Path;

/// A mono 16-bit 48 kHz WAV of 3 s: 1 s of digital silence, 1 s of a 1 kHz tone at -20 dBFS and
/// 1 s of a 1 kHz tone at -3 dBFS.
pub(super) fn write_three_second_wav(path: &Path) {
    const RATE: u32 = 48_000;
    let frames = 3 * RATE;
    let data = frames * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let db = match n / RATE {
            0 => None,
            1 => Some(-20.0_f64),
            _ => Some(-3.0_f64),
        };
        let sample = db.map_or(0.0, |db| {
            let phase = 2.0 * std::f64::consts::PI * 1_000.0 * f64::from(n) / f64::from(RATE);
            10f64.powf(db / 20.0) * phase.sin()
        });
        let v = (sample * 32_767.0).round() as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).expect("a WAV file");
}

/// A mono 16-bit 48 kHz WAV of 15 s. With `silence_5_to_10` the file is a 1 kHz tone at -20 dBFS
/// for 5 s, digital silence for 5 s and the tone again for 5 s; without it the tone runs throughout.
pub(super) fn write_fifteen_second_wav(path: &Path, silence_5_to_10: bool) {
    const RATE: u32 = 48_000;
    let frames = 15 * RATE;
    let data = frames * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let silent = silence_5_to_10 && (5 * RATE..10 * RATE).contains(&n);
        let sample = if silent {
            0.0
        } else {
            let phase = 2.0 * std::f64::consts::PI * 1_000.0 * f64::from(n) / f64::from(RATE);
            10f64.powf(-20.0 / 20.0) * phase.sin()
        };
        let v = (sample * 32_767.0).round() as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).expect("a WAV file");
}
