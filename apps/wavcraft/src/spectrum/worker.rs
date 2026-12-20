//! Background worker loop and per-document overview cache for the spectral display.

use std::sync::mpsc::{Receiver, Sender};

use egui::{Color32, ColorImage};
use wavcraft_core::document::StoreChannel;
use wavcraft_core::spectrogram::{self, Overview};
use wavcraft_core::{DocState, SpectrogramParams};

use super::{Job, Picture};
use crate::theme;

/// One overview per channel of one file, for one FFT length, window and dB scale.
#[derive(Clone)]
struct Overviews {
    generation: usize,
    params: SpectrogramParams,
    channels: Vec<Overview>,
    state: DocState,
}

impl Overviews {
    /// Whether these were built from `job`'s file with its analysis. The frequency axis may differ.
    fn serve(&self, job: &Job) -> bool {
        // Compared as bits, so a scale that is not a number is built for once, not for every picture.
        let analysis = |p: &SpectrogramParams| (p.fft_size, p.window, p.floor_db.to_bits(), p.ceil_db.to_bits());
        analysis(&self.params) == analysis(&job.params)
    }
}

/// Whether two history states have the same piece table: every channel is the same `Channel`
/// (so the same pieces, in the same order), and the same length. Undo and redo keep the pieces.
fn same_table(a: &DocState, b: &DocState) -> bool {
    a.channel_count() == b.channel_count()
        && a.len_frames() == b.len_frames()
        && (0..a.channel_count()).all(|ch| matches!((a.channel(ch), b.channel(ch)), (Some(x), Some(y)) if std::sync::Arc::ptr_eq(x, y)))
}

/// Worker thread loop: processes render requests, updates cached overviews, and sends finished pictures.
pub(super) fn run(inbox: Receiver<Option<(Job, DocState)>>, outbox: Sender<Picture>, ctx: egui::Context, palette: Vec<Color32>) {
    let mut overviews: Option<Overviews> = None;
    // The overview of the step before the current one, kept for an undo or redo straight back.
    let mut retired: Option<Overviews> = None;
    while let Ok(first) = inbox.recv() {
        // The view moved on while the last picture was being made: only the newest counts.
        let request = newest(first, inbox.try_iter(), || {
            overviews = None;
            retired = None;
        });
        let Some((job, state)) = request else {
            overviews = None;
            retired = None;
            continue;
        };
        let sources: Vec<StoreChannel> = (0..state.channel_count()).map(|ch| StoreChannel::new(&state, ch)).collect();
        // An undo or redo straight back to the state the retired overview was made for: re-install it.
        let back = retired.take().filter(|r| r.serve(&job) && r.channels.len() == state.channel_count() && same_table(&r.state, &state));
        if let Some(mut back) = back {
            back.generation = job.generation;
            if let Some(current) = overviews.replace(back) {
                retired = Some(current);
            }
        }
        if !overviews.as_ref().is_some_and(|o| o.serve(&job) && o.channels.len() == state.channel_count()) {
            // Drop the last file's before building this one's.
            drop(overviews.take());
            let channels = sources.iter().map(|samples| Overview::build_from(samples, &job.params)).collect();
            overviews = Some(Overviews { generation: job.generation, params: job.params, channels, state: state.clone() });
        }
        if let Some(overviews) = &mut overviews {
            if overviews.generation != job.generation {
                // Keep this step's overview (one generation) for an undo back to it, then move on.
                retired = Some(overviews.clone());
                let span = wavcraft_core::doc::span::EditSpan::between(&overviews.state, &state);
                for overview in &mut overviews.channels {
                    overview.after_step(span, state.len_frames() as usize);
                }
                overviews.state = state.clone();
                overviews.generation = job.generation;
            }
            for (overview, samples) in overviews.channels.iter_mut().zip(&sources) {
                overview.refresh_visible(samples, &job.params, job.columns);
            }
        }
        let cols = job.columns.cols;
        let images = sources.iter().enumerate().map(|(ch, samples)| {
            let overview = overviews.as_ref().and_then(|o| o.channels.get(ch));
            let levels = spectrogram::render_columns_from(samples, state.sample_rate(), job.columns, job.rows, &job.params, overview);
            let pixels: Vec<Color32> = levels.iter().map(|l| palette.get(usize::from(*l)).copied().unwrap_or(theme::pal().black)).collect();
            // `render_columns` clamps what it is asked for; an image must be exactly its stated size.
            if pixels.len() == cols * job.rows { ColorImage::new([cols, job.rows], pixels) } else { ColorImage::filled([1, 1], theme::pal().black) }
        });
        if outbox.send(Picture { job, images: images.collect() }).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

/// The request to act on now: the last of `first` and what has `queued` up since. A `None` (a
/// document closed: drop what is held for it) is never skipped over: `forget` runs before the
/// request that follows it replaces it, and a final `None` is the caller's to act on.
pub(super) fn newest<T>(first: Option<T>, queued: impl Iterator<Item = Option<T>>, mut forget: impl FnMut()) -> Option<T> {
    let mut request = first;
    for newer in queued {
        if request.is_none() {
            forget();
        }
        request = newer;
    }
    request
}
