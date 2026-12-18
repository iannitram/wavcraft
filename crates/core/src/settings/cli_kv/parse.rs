//! Primitive preference value parsers, marker naming, and unknown-key errors.

use super::super::schema::{KEYS, MAX_JKL_SPEED, MAX_JKL_STEPS, MAX_ROLL_S, MIN_JKL_SPEED};
use crate::freq_axis::{FreqAxis, Scale};

pub(crate) fn parse_bool(key: &str, v: &str) -> Result<bool, String> {
    match v {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("{key} is true or false")),
    }
}

/// A snap switch's value: 1/0, on/off, true/false, yes/no. Anything else is no value (the default stays).
pub(crate) fn parse_flag(value: &str) -> Option<bool> {
    parse_on_off("snap", value).ok()
}

/// An on/off preference: `on`/`off` (also `true`/`false`, `yes`/`no`, `1`/`0`).
pub(super) fn parse_on_off(key: &str, v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Ok(true),
        "0" | "false" | "off" | "no" => Ok(false),
        _ => Err(format!("{key} is on or off, not {v:?}")),
    }
}

/// A whole number in `range`, or an error saying what is allowed.
pub(super) fn parse_in<T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy>(
    key: &str,
    v: &str,
    range: &std::ops::RangeInclusive<T>,
) -> Result<T, String> {
    let n: T = v.parse().map_err(|_| format!("{key} wants a whole number, not {v:?}"))?;
    if range.contains(&n) { Ok(n) } else { Err(format!("{key} must be from {} to {}", range.start(), range.end())) }
}

pub(super) fn choose<T>(key: &str, v: &str, from: fn(&str) -> Option<T>, names: &str) -> Result<T, String> {
    from(v).ok_or_else(|| format!("{key} is one of {}", names.trim_end_matches(", ")))
}

pub(super) fn parse_range(key: &str, v: &str, lo: f32, hi: f32, unit: &str) -> Result<f32, String> {
    match v.parse::<f32>() {
        Ok(n) if n.is_finite() && (lo..=hi).contains(&n) => Ok(n),
        _ => Err(format!("{key} is a number, {lo} to {hi} {unit}")),
    }
}

pub(super) fn parse_roll(key: &str, v: &str) -> Result<f32, String> {
    match v.parse::<f32>() {
        Ok(n) if n.is_finite() && (0.0..=MAX_ROLL_S).contains(&n) => Ok(n),
        _ => Err(format!("{key} is a number of seconds, 0 to {MAX_ROLL_S}")),
    }
}

pub(super) fn parse_steps(key: &str, v: &str) -> Result<Vec<f32>, String> {
    let why = || format!("{key} is 1 to {MAX_JKL_STEPS} speeds, {MIN_JKL_SPEED} to {MAX_JKL_SPEED}, slowest first, comma separated");
    let steps: Vec<f32> = v.split(',').map(|p| p.trim().parse::<f32>().map_err(|_| why())).collect::<Result<_, _>>()?;
    let ok = !steps.is_empty()
        && steps.len() <= MAX_JKL_STEPS
        && steps.iter().all(|s| s.is_finite() && (MIN_JKL_SPEED..=MAX_JKL_SPEED).contains(s))
        && steps.windows(2).all(|w| w[0] < w[1]);
    if ok { Ok(steps) } else { Err(why()) }
}

/// Marker name `n` from `pattern`: `{n}` becomes the number; a pattern without it gets " n" appended.
pub fn marker_name(pattern: &str, n: u32) -> String {
    if pattern.contains("{n}") { pattern.replace("{n}", &n.to_string()) } else { format!("{pattern} {n}") }
}

pub(crate) fn unknown_key(key: &str) -> String {
    format!("unknown preference {key:?}; the keys are {}", KEYS.join(", "))
}

/// `<lo> <hi> [lin|log_partial|log]`: a band that is finite and has a low end below its high end.
pub(crate) fn parse_view(value: &str) -> Option<FreqAxis> {
    let mut it = value.split_whitespace();
    let lo: f32 = it.next()?.parse().ok()?;
    let hi: f32 = it.next()?.parse().ok()?;
    let scale = match it.next() {
        None => Scale::LogFull,
        Some(word) => Scale::parse(word)?,
    };
    (lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo).then_some(FreqAxis {
        min_hz: lo,
        max_hz: hi,
        log: scale != Scale::Linear,
        partial: scale == Scale::LogPartial,
    })
}
