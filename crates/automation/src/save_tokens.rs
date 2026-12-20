//! Token parsers for trailing `SAVE` option arguments.

use wavcraft_core::mp3_options::MP3_BITRATES;
use wavcraft_core::save::{AiffKind, SampleType};

/// `quality=<-1..10>` (Ogg Vorbis VBR) out of `SAVE`'s arguments, if given (the window's
/// `take_quality`). [`parse_save_args`] skips that token.
pub(crate) fn take_quality(rest: &str) -> Result<Option<f32>, String> {
    let mut quality = None;
    for tok in rest.split_whitespace() {
        if let Some(v) = tok.strip_prefix("quality=") {
            let q: f32 = v.parse().ok().filter(|q: &f32| (-1.0..=10.0).contains(q)).ok_or_else(|| format!("quality=<-1..10>, not {v}"))?;
            quality = Some(q);
        }
    }
    Ok(quality)
}

/// `bitrate=<kbps>` (MP3) out of `SAVE`'s arguments, if given: one of `MP3_BITRATES`.
/// [`parse_save_args`] skips that token.
pub(crate) fn take_bitrate(rest: &str) -> Result<Option<u32>, String> {
    let mut bitrate = None;
    for tok in rest.split_whitespace() {
        if let Some(v) = tok.strip_prefix("bitrate=") {
            let b: u32 = v
                .parse()
                .ok()
                .filter(|b| MP3_BITRATES.contains(b))
                .ok_or_else(|| format!("bitrate=<32|40|48|56|64|80|96|112|128|160|192|224|256|320>, not {v}"))?;
            bitrate = Some(b);
        }
    }
    Ok(bitrate)
}

/// `channels=<1|2>` (MP3) out of `SAVE`'s arguments, if given. [`parse_save_args`] skips that token.
pub(crate) fn take_channels(rest: &str) -> Result<Option<u16>, String> {
    let mut channels = None;
    for tok in rest.split_whitespace() {
        if let Some(v) = tok.strip_prefix("channels=") {
            channels = Some(match v {
                "1" => 1,
                "2" => 2,
                _ => return Err(format!("channels=<1|2>, not {v}")),
            });
        }
    }
    Ok(channels)
}

/// `meta=<0|1>` out of `SAVE`'s arguments, if given (the window's `take_meta`).
pub(crate) fn take_meta(rest: &str) -> Result<Option<bool>, String> {
    let mut meta = None;
    for tok in rest.split_whitespace() {
        if let Some(v) = tok.strip_prefix("meta=") {
            meta = Some(match v {
                "0" => false,
                "1" => true,
                _ => return Err(format!("meta=<0|1>, not {v}")),
            });
        }
    }
    Ok(meta)
}

/// `SAVE`'s path and the trailing `bits=`, `float=` and `aiff=` options (the window's
/// `parse_save_args`): options are read from the end of the line until a token is not one.
pub(crate) fn parse_save_args(rest: &str) -> Result<(&str, Option<SampleType>, Option<AiffKind>), String> {
    let (mut path, mut bits, mut float, mut aiff) = (rest.trim(), None, None, None);
    while let Some((head, last)) = path.rsplit_once(char::is_whitespace).or(if path.contains('=') { Some(("", path)) } else { None }) {
        if let Some(v) = last.strip_prefix("bits=") {
            bits = Some(v.parse::<u32>().map_err(|_| format!("bits=<16|24|32>, not {v}"))?);
        } else if let Some(v) = last.strip_prefix("aiff=") {
            aiff = Some(AiffKind::parse(v).ok_or_else(|| format!("aiff=<aiff|aifc|sowt>, not {v}"))?);
        } else if let Some(v) = last.strip_prefix("float=") {
            float = Some(match v {
                "0" => false,
                "1" => true,
                _ => return Err(format!("float=<0|1>, not {v}")),
            });
        } else if last.starts_with("quality=") || last.starts_with("meta=") || last.starts_with("bitrate=") || last.starts_with("channels=") {
            // Read by `take_quality`, `take_meta`, `take_bitrate` and `take_channels`.
        } else {
            break;
        }
        path = head.trim();
    }
    let ty = match (bits, float) {
        (None, None) => None,
        (Some(16), None | Some(false)) => Some(SampleType::Int16),
        (Some(24), None | Some(false)) => Some(SampleType::Int24),
        (Some(32), None | Some(false)) => Some(SampleType::Int32),
        (None | Some(32), Some(true)) => Some(SampleType::Float32),
        (None, Some(false)) => None,
        (b, f) => return Err(format!("no sample type for bits={b:?} float={f:?}: 16, 24, 32 bit integer or float=1 (32 bit)")),
    };
    Ok((path, ty, aiff))
}
