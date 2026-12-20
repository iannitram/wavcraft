/// Gain applied to centre and surround channels during 5.1-to-stereo downmix (-3 dB, `1/sqrt(2)`).
pub const MIX_GAIN: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Normalization scalar `1 / (1 + sqrt(2))` so full-scale signals on all active channels stay at 1.0.
pub const NORMALISE_GAIN: f32 = 1.0 / (1.0 + std::f32::consts::SQRT_2);

/// Downmixes one 5.1 frame in WAV channel order `[L, R, C, LFE, Ls, Rs]` to stereo without normalization.
/// Centre and both surrounds are mixed at [`MIX_GAIN`] (-3 dB); LFE is dropped.
pub fn downmix_51_to_stereo_raw(frame: &[f32; 6]) -> [f32; 2] {
    let [l, r, c, _lfe, ls, rs] = *frame;
    [l + MIX_GAIN * c + MIX_GAIN * ls, r + MIX_GAIN * c + MIX_GAIN * rs]
}

/// Downmixes one 5.1 frame in WAV channel order `[L, R, C, LFE, Ls, Rs]` to stereo with peak normalization.
/// Multiplies the output of [`downmix_51_to_stereo_raw`] by [`NORMALISE_GAIN`] so all-ones input maps to `[1.0, 1.0]`.
pub fn downmix_51_to_stereo(frame: &[f32; 6]) -> [f32; 2] {
    let raw = downmix_51_to_stereo_raw(frame);
    [raw[0] * NORMALISE_GAIN, raw[1] * NORMALISE_GAIN]
}
