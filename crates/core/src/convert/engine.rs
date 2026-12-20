//! Document conversion, sample-rate interpretation, and channel mapping plans.

mod stream;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use self::stream::stream;
use super::settings::{ConvertSettings, check_rate, format_for, unsupported};
use super::{CONVERT, INTERPRET};
use crate::doc::edit::{Change, Edit, EditError};
use crate::doc::{Channel, DocState, SourceFormat};

/// The channel mapping `settings` asks of a `src`-channel document: the weights of each source
/// channel in each working channel, plus how many copies of the working channels the result has.
pub(super) struct Plan {
    /// One row per working channel: the weight of each source channel.
    rows: Vec<Vec<f32>>,
    /// The result has this many channels; working channel `i` feeds result channel `i % rows.len()`.
    out_channels: usize,
}

/// Build the working-channel mix matrix for converting `src` channels according to `s`.
fn plan(src: usize, s: &ConvertSettings) -> Result<Plan, EditError> {
    let dst = usize::from(s.channels.unwrap_or(src as u16));
    if dst == 0 || dst > 64 {
        return Err(unsupported(format!("{dst} channels is not possible (1 to 64)")));
    }
    let identity = |n: usize| (0..n).map(|i| (0..n).map(|j| f32::from(u8::from(i == j))).collect()).collect::<Vec<Vec<f32>>>();
    if dst == src {
        return Ok(Plan { rows: identity(src), out_channels: dst });
    }
    if dst == 1 {
        let w: Vec<f32> = if s.mix_pct.is_empty() {
            vec![1.0 / src as f32; src]
        } else if s.mix_pct.len() == src {
            s.mix_pct.iter().map(|p| p / 100.0).collect()
        } else {
            return Err(unsupported(format!("the mix has {} percentages for {src} channels", s.mix_pct.len())));
        };
        if w.iter().any(|x| !x.is_finite()) {
            return Err(unsupported("a mix percentage is not a number"));
        }
        return Ok(Plan { rows: vec![w], out_channels: 1 });
    }
    if src == 1 {
        return Ok(Plan { rows: identity(1), out_channels: dst });
    }
    Err(unsupported(format!("converting {src} channels to {dst} is not supported (to 1 channel, or from 1 channel, is)")))
}

/// The settings change nothing about `doc`.
fn is_identity(doc: &DocState, s: &ConvertSettings) -> bool {
    let fmt_same = s.bits.is_none_or(|b| format_for(b) == doc.source().sample_format);
    let dither_same = s.dither.is_none_or(|d| d == doc.source().dither);
    s.rate.is_none_or(|r| r == doc.sample_rate()) && s.channels.is_none_or(|c| usize::from(c) == doc.channel_count()) && fmt_same && dither_same
}

/// Disk the result would take, for an up-front space check (4 bytes a sample, before the
/// store's own margin).
pub fn estimate_bytes(doc: &DocState, s: &ConvertSettings) -> u64 {
    let in_rate = u128::from(doc.sample_rate());
    let out_rate = u128::from(s.rate.unwrap_or(doc.sample_rate()));
    let frames = (u128::from(doc.len_frames()) * out_rate).div_ceil(in_rate) as u64;
    let work = match plan(doc.channel_count(), s) {
        Ok(p) => p.rows.len() as u64,
        Err(_) => doc.channel_count() as u64,
    };
    if s.rate.is_none_or(|r| r == doc.sample_rate()) && s.channels.is_none_or(|c| usize::from(c) == doc.channel_count()) {
        return 0;
    }
    frames * work * 4
}

/// Convert `doc` as `s` says, as one edit labelled [`CONVERT`]. `progress` gets 0 to 1;
/// `cancel` is checked before each block (then [`EditError::Cancelled`], nothing changed).
pub fn convert(doc: &DocState, s: &ConvertSettings, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Edit, EditError> {
    let in_rate = doc.sample_rate();
    let out_rate = s.rate.unwrap_or(in_rate);
    check_rate(out_rate)?;
    let plan = plan(doc.channel_count(), s)?;
    if is_identity(doc, s) {
        return Ok(Edit { state: doc.clone(), label: CONVERT.to_string(), change: Change::None, shifts: Vec::new() });
    }
    let src = doc.channel_count();
    let resample = out_rate != in_rate;
    let mixing =
        plan.rows.len() != src || plan.rows.iter().enumerate().any(|(i, r)| r.iter().enumerate().any(|(j, &w)| w != f32::from(u8::from(i == j))));
    let in_len = doc.len_frames();
    let out_len =
        if resample { ((u128::from(in_len) * u128::from(out_rate) + u128::from(in_rate) / 2) / u128::from(in_rate)) as u64 } else { in_len };

    // Working channels: shared as they are when only the label changes.
    let work: Vec<Arc<Channel>> = if !resample && !mixing {
        doc.channels().to_vec()
    } else {
        stream(doc, &plan, resample.then_some((in_rate, out_rate, s.quality)), out_len, cancel, progress)?
    };
    let channels: Vec<Arc<Channel>> = (0..plan.out_channels).map(|i| work[i % work.len()].clone()).collect();

    let mut source = doc.source().as_ref().clone();
    source.sample_rate = out_rate;
    source.channels = plan.out_channels as u16;
    if let Some(b) = s.bits {
        source.sample_format = format_for(b);
    }
    if let Some(d) = s.dither {
        source.dither = d;
    }
    // Everything else per-document (markers, ...) rides along; frame positions follow the rate.
    let mut state = doc.with_parts(channels, out_rate, Arc::new(source))?;
    state.rescale_positions(in_rate, out_rate);
    progress(1.0);
    Ok(Edit { state, label: CONVERT.to_string(), change: Change::LengthFrom { frame: 0 }, shifts: Vec::new() })
}

/// Relabel the sample rate without touching a sample (Interpret Sample Rate). No change when
/// the rate is the document's own.
pub fn interpret_rate(doc: &DocState, rate: u32) -> Result<Edit, EditError> {
    check_rate(rate)?;
    if rate == doc.sample_rate() {
        return Ok(Edit { state: doc.clone(), label: INTERPRET.to_string(), change: Change::None, shifts: Vec::new() });
    }
    let mut source: SourceFormat = doc.source().as_ref().clone();
    source.sample_rate = rate;
    // Interpret keeps frame positions as they are (markers stay on the same sample, so they move
    // in time with the audio): no rescale. Everything per-document is carried over.
    let state = doc.with_parts(doc.channels().to_vec(), rate, Arc::new(source))?;
    Ok(Edit { state, label: INTERPRET.to_string(), change: Change::LengthFrom { frame: 0 }, shifts: Vec::new() })
}
