//! Multiband compressor factory presets.

mod table;

use super::super::super::{Effect, compressors};
use super::super::preset;

/// Append all factory presets for the multiband compressor to `out`.
pub(in super::super) fn multiband_compressor(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for &(name, xo, bands, limit, brickwall, solo) in table::PRESETS {
        let (_, mut v) = preset(e, name, &[]);
        v[..3].copy_from_slice(&xo);
        for (b, band) in bands.iter().enumerate() {
            let at = compressors::multiband::BAND + b * compressors::multiband::STRIDE;
            v[at..at + 5].copy_from_slice(band);
            v[at + 5] = if solo[b] { 1.0 } else { 0.0 };
        }
        v[compressors::multiband::LIMIT_THRESHOLD..compressors::multiband::LIMIT_THRESHOLD + 4].copy_from_slice(&limit);
        v[compressors::multiband::BRICKWALL] = if brickwall { 1.0 } else { 0.0 };
        out.push((name, v));
    }
}
