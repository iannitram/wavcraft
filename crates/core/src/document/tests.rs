//! Tests for `Document` opening, peak overviews, waveform columns, and edits.

use super::*;
use soundcraft_audio_io::{BitDepth, EncodeOptions};

mod edits;
mod open_props;
mod peaks;
mod zoom;

/// Build a linear ramp buffer with `frames` frames and `channels` channels at 48 kHz.
fn ramp(frames: usize, channels: usize) -> AudioBuffer {
    AudioBuffer {
        sample_rate: 48_000,
        channels: (0..channels).map(|c| (0..frames).map(|i| (i as f32 / frames as f32) * if c == 0 { 1.0 } else { -1.0 }).collect()).collect(),
    }
}

/// Two channels of a sine, noise and sparse spikes, so single samples and sharp peaks matter.
fn spiky(frames: usize) -> AudioBuffer {
    let mut seed = 0x2545_f491u32;
    let mut channels: Vec<Vec<f32>> = (0..2).map(|_| Vec::with_capacity(frames)).collect();
    for (c, out) in channels.iter_mut().enumerate() {
        for i in 0..frames {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
            let sine = 0.5 * (i as f32 * 0.002 * (c + 1) as f32).sin();
            let spike = if i % 99_991 == 1_234 * (c + 1) {
                0.99
            } else if i % 65_521 == 7 {
                -0.97
            } else {
                0.0
            };
            out.push((sine + 0.3 * noise + spike).clamp(-1.0, 1.0));
        }
    }
    AudioBuffer { sample_rate: 48_000, channels }
}
