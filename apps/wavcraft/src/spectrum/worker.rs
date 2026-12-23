//! Background worker loop and per-document overview cache for the spectral display.

use std::sync::mpsc::{Receiver, Sender, TryRecvError};

use egui::{Color32, ColorImage};
use wavcraft_core::DocState;
use wavcraft_core::spectrogram;

use super::overviews::{Overviews, sources};
use super::{Job, Picture};
use crate::theme;

/// Worker thread loop: processes render requests, updates cached overviews, and sends finished
/// pictures. Between requests it refines what the last edit left provisional.
pub(super) fn run(inbox: Receiver<Option<(Job, DocState)>>, outbox: Sender<Picture>, ctx: egui::Context, palette: Vec<Color32>) {
    let mut overviews: Option<Overviews> = None;
    // The overview of the step before the current one, kept for an undo or redo straight back.
    let mut retired: Option<Overviews> = None;
    // The last request drawn, to draw again once its overviews are exact.
    let mut shown: Option<(Job, DocState)> = None;
    let send = |job: Job, state: &DocState, overviews: Option<&Overviews>| {
        let sent = outbox.send(draw(job, state, overviews, &palette)).is_ok();
        ctx.request_repaint();
        sent
    };
    loop {
        let first = match inbox.try_recv() {
            Ok(first) => first,
            Err(TryRecvError::Disconnected) => break,
            Err(TryRecvError::Empty) => match overviews.as_mut().filter(|o| o.is_provisional()) {
                // One chunk at a time, so a new request never waits for the whole file.
                Some(held) => {
                    if !held.refine()
                        && let Some((job, state)) = &shown
                        && !send(*job, state, overviews.as_ref())
                    {
                        break;
                    }
                    continue;
                }
                None => match inbox.recv() {
                    Ok(first) => first,
                    Err(_) => break,
                },
            },
        };
        // The view moved on while the last picture was being made: only the newest counts.
        let request = newest(first, inbox.try_iter(), || {
            overviews = None;
            retired = None;
        });
        let Some((job, state)) = request else {
            (overviews, retired, shown) = (None, None, None);
            continue;
        };
        // An undo or redo straight back to the state the retired overview was made for: re-install it.
        let back = retired.take().filter(|r| r.serve(&job, &state) && r.same_table(&state));
        if let Some(mut back) = back {
            back.generation = job.generation;
            if let Some(current) = overviews.replace(back) {
                retired = Some(current);
            }
        }
        if !overviews.as_ref().is_some_and(|o| o.serve(&job, &state)) {
            // Drop the last file's before building this one's.
            drop(overviews.take());
            overviews = Some(Overviews::build(&job, &state));
        }
        if let Some(overviews) = &mut overviews {
            if overviews.generation != job.generation {
                // Keep this step's overview (one generation) for an undo back to it, then move on.
                retired = Some(overviews.clone());
                overviews.follow(&state, job.generation);
            }
            for (overview, samples) in overviews.channels.iter_mut().zip(&sources(&state)) {
                overview.refresh_visible(samples, &job.params, job.columns);
            }
        }
        if !send(job, &state, overviews.as_ref()) {
            break;
        }
        shown = Some((job, state));
    }
}

/// The picture of `job`: one image per channel of `state`.
fn draw(job: Job, state: &DocState, overviews: Option<&Overviews>, palette: &[Color32]) -> Picture {
    let cols = job.columns.cols;
    let readers = sources(state);
    let images = readers.iter().enumerate().map(|(ch, samples)| {
        let overview = overviews.and_then(|o| o.channels.get(ch));
        let levels = spectrogram::render_columns_from(samples, state.sample_rate(), job.columns, job.rows, &job.params, overview);
        let pixels: Vec<Color32> = levels.iter().map(|l| palette.get(usize::from(*l)).copied().unwrap_or(theme::pal().black)).collect();
        // `render_columns` clamps what it is asked for; an image must be exactly its stated size.
        if pixels.len() == cols * job.rows { ColorImage::new([cols, job.rows], pixels) } else { ColorImage::filled([1, 1], theme::pal().black) }
    });
    let images = images.collect();
    Picture { job, images }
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
