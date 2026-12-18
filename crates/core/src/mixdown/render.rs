//! Streamed offline mixdown into a session store, with optional peak normalization.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use soundcraft_mix::{RangeRender, main_channels};
use soundcraft_model::Session;

use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::multitrack::MtError;
use crate::store::{BLOCK_FRAMES, Store};

use super::prepare::{MixdownOptions, RENDER_BLOCK, fail, prepare};

fn io_err(e: std::io::Error) -> MtError {
    MtError(format!("writing the mixdown failed: {e}"))
}

/// Render `session` (as the mix engine plays it: faders, pans, mute and solo) to a new document
/// in a new store under `sessions_root`. `progress` gets 0 to 1; `cancel` stops it early.
pub fn mixdown(
    session: &Session,
    opts: &MixdownOptions,
    sessions_root: Option<&Path>,
    progress: &mut dyn FnMut(f64),
    cancel: &AtomicBool,
) -> Result<DocState, MtError> {
    let (s, span) = prepare(session, opts)?;
    let nch = main_channels(&s);
    if nch == 0 {
        return fail("the session has no output channels");
    }
    let rate = s.sample_rate.hz();
    let store =
        Store::create_session(sessions_root, opts.store.clone()).map_err(|e| MtError(format!("cannot make the mixdown's session folder: {e}")))?;

    let end = span.len().max(1);
    let mut render = RangeRender::new(&s, None, span, RENDER_BLOCK);
    let mut channels: Vec<Channel> = (0..nch).map(|_| Channel::new()).collect();
    let mut planes: Vec<Vec<f32>> = vec![Vec::with_capacity(BLOCK_FRAMES); nch];
    let mut peak = 0.0_f32;
    let mut done = 0_u64;
    while let Some((chunk, n)) = render.next_block(&s) {
        if cancel.load(Ordering::Relaxed) {
            return fail("the mixdown was cancelled");
        }
        for (plane, c) in planes.iter_mut().zip(chunk) {
            let part = c.get(..n).unwrap_or_default();
            peak = part.iter().fold(peak, |m, x| m.max(x.abs()));
            plane.extend_from_slice(part);
        }
        done += n as u64;
        if planes[0].len() >= BLOCK_FRAMES {
            flush(&store, &mut planes, &mut channels).map_err(io_err)?;
        }
        progress((done as f64 / end as f64).min(1.0) * if opts.normalize_db.is_some() { 0.8 } else { 1.0 });
    }
    flush(&store, &mut planes, &mut channels).map_err(io_err)?;
    if channels[0].is_empty() {
        return fail("the mix is empty");
    }

    if let Some(db) = opts.normalize_db
        && peak > 0.0
    {
        let gain = 10f32.powf(db / 20.0) / peak;
        channels = normalize_channels(&store, &channels, gain, progress, cancel)?;
    }
    store.flush().map_err(io_err)?;
    progress(1.0);
    let src = SourceFormat::synthetic(rate, u16::try_from(nch).unwrap_or(2));
    DocState::new(store, channels, rate, src).map_err(|e| MtError(e.to_string()))
}

fn normalize_channels(
    store: &Store,
    channels: &[Channel],
    gain: f32,
    progress: &mut dyn FnMut(f64),
    cancel: &AtomicBool,
) -> Result<Vec<Channel>, MtError> {
    let nch = channels.len();
    let mut scaled = Vec::with_capacity(nch);
    let total: u64 = channels[0].len();
    let mut buf = vec![0.0_f32; BLOCK_FRAMES];
    for ch in channels {
        let mut out = Channel::new();
        let mut at = 0_u64;
        while at < total {
            if cancel.load(Ordering::Relaxed) {
                return fail("the mixdown was cancelled");
            }
            let n = ((total - at) as usize).min(BLOCK_FRAMES);
            let got = ch.read(store, at, &mut buf[..n]).map_err(io_err)?;
            if got == 0 {
                break;
            }
            for x in &mut buf[..got] {
                *x *= gain;
            }
            if let Some(p) = Piece::whole(store.append(&buf[..got]).map_err(io_err)?) {
                out.push(p);
            }
            at += got as u64;
        }
        scaled.push(out);
        progress(0.8 + 0.2 * scaled.len() as f64 / nch as f64);
    }
    Ok(scaled)
}

fn flush(store: &Store, planes: &mut [Vec<f32>], channels: &mut [Channel]) -> std::io::Result<()> {
    for (plane, ch) in planes.iter_mut().zip(channels.iter_mut()) {
        if plane.is_empty() {
            continue;
        }
        if let Some(p) = Piece::whole(store.append(plane)?) {
            ch.push(p);
        }
        plane.clear();
    }
    Ok(())
}
