//! The spectral display's pictures, rendered on a worker thread.
//!
//! Zoomed out, a picture of the audio alone analyses all of it that is on screen: about 140 ms
//! per channel for three hours, far longer than a frame. So the window asks for a picture and
//! goes on drawing the one it has until the new one arrives.
//!
//! The worker also keeps the open file's overviews (see `wavcraft_core::spectrogram::Overview`),
//! from which a far view takes a few milliseconds. It builds them before the file's first
//! picture: that picture shows the whole file, so it would run the same FFTs anyway.

use crate::theme;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Color32, ColorImage};
use wavcraft_core::document::StoreChannel;
use wavcraft_core::spectrogram::{self, Columns, Overview};
use wavcraft_core::{DocState, SpectrogramParams};

/// Which picture: of which file, which columns of it, how tall, analysed how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Job {
    /// The open file's number (see `WaveApp::generation`).
    pub generation: usize,
    pub columns: Columns,
    pub rows: usize,
    pub params: SpectrogramParams,
}

/// A finished job: one image per channel.
pub struct Picture {
    pub job: Job,
    pub images: Vec<ColorImage>,
}

pub struct Renderer {
    jobs: Sender<Option<(Job, DocState)>>,
    pictures: Receiver<Picture>,
    /// The job last sent, so each one is asked for once.
    asked: Option<Job>,
}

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

impl Renderer {
    /// Start the worker. It colours levels with `palette` and wakes `ctx` when a picture is ready.
    pub fn new(ctx: &egui::Context, palette: Vec<Color32>) -> Renderer {
        let (jobs, inbox) = channel::<Option<(Job, DocState)>>();
        let (outbox, pictures) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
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
                    if pixels.len() == cols * job.rows {
                        ColorImage::new([cols, job.rows], pixels)
                    } else {
                        ColorImage::filled([1, 1], theme::pal().black)
                    }
                });
                if outbox.send(Picture { job, images: images.collect() }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Renderer { jobs, pictures, asked: None }
    }

    /// Ask for `job`'s picture of `state` (the worker reads it from the store, a window at a
    /// time), unless it is the one already asked for.
    pub fn ask(&mut self, job: Job, state: &DocState) {
        if self.asked != Some(job) && job.columns.cols > 0 && job.rows > 0 && self.jobs.send(Some((job, state.clone()))).is_ok() {
            self.asked = Some(job);
        }
    }

    /// Drop any cached overviews and document state held by the worker (when a document closes).
    pub fn clear(&mut self) {
        self.asked = None;
        let _ = self.jobs.send(None);
    }

    /// The newest picture finished since the last call, if any.
    pub fn take(&mut self) -> Option<Picture> {
        self.pictures.try_iter().last()
    }
}

/// The request to act on now: the last of `first` and what has `queued` up since. A `None` (a
/// document closed: drop what is held for it) is never skipped over: `forget` runs before the
/// request that follows it replaces it, and a final `None` is the caller's to act on.
fn newest<T>(first: Option<T>, queued: impl Iterator<Item = Option<T>>, mut forget: impl FnMut()) -> Option<T> {
    let mut request = first;
    for newer in queued {
        if request.is_none() {
            forget();
        }
        request = newer;
    }
    request
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use wavcraft_core::{AudioBuffer, Document};

    /// Ask for `job` and wait for its picture.
    fn picture(renderer: &mut Renderer, job: Job, state: &DocState) -> Picture {
        renderer.ask(job, state);
        let asked = Instant::now();
        loop {
            match renderer.take() {
                Some(picture) if picture.job == job => return picture,
                _ => assert!(asked.elapsed() < Duration::from_secs(60), "no picture of {job:?}"),
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_close_is_never_coalesced_into_a_later_render() {
        for (first, queued, request, forgets) in [
            (None, vec![Some(2)], Some(2), 1),
            (Some(1), vec![None, Some(2)], Some(2), 1),
            (Some(1), vec![None, Some(2), None, Some(3)], Some(3), 2),
            (Some(1), vec![Some(2)], Some(2), 0),
            // A close that is last stays the request: the worker forgets when it acts on it.
            (Some(1), vec![None], None, 0),
        ] {
            let mut forgot = 0;
            assert_eq!(newest(first, queued.clone().into_iter(), || forgot += 1), request, "{first:?} {queued:?}");
            assert_eq!(forgot, forgets, "{first:?} {queued:?}");
        }
    }

    #[test]
    fn closing_while_a_picture_is_being_made_releases_the_closed_document() {
        let rate = 8_000;
        let file = |frames: u32| {
            let wave: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.37).sin()).collect();
            Document::from_buffer(AudioBuffer { sample_rate: rate, channels: vec![wave] }).unwrap().state
        };
        let palette: Vec<Color32> = (0..=255).map(Color32::from_gray).collect();
        let mut renderer = Renderer::new(&egui::Context::default(), palette);
        let params = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
        let job = |generation, end: f64, per_col| Job { generation, columns: Columns::covering(0.0, end, per_col, &params), rows: 48, params };

        let (a, b) = (file(600_000), file(600_000));
        let held = std::sync::Arc::downgrade(a.channel(0).unwrap());
        picture(&mut renderer, job(1, 600_000.0, 4_700.0), &a);
        // One more picture of A, A closed, B asked for, all before the worker can look again.
        renderer.ask(job(1, 600_000.0, 700.0), &a);
        renderer.clear();
        renderer.ask(job(2, 600_000.0, 4_700.0), &b);
        drop(a);
        picture(&mut renderer, job(2, 600_000.0, 4_700.0), &b);
        assert_eq!(held.strong_count(), 0, "the worker still holds the closed document");
    }

    #[test]
    fn the_worker_draws_each_file_as_the_audio_alone_would() {
        let rate = 8_000;
        // Two files of the same length: an overview kept from the first would be wrong for the second.
        let file = |seed: u32| {
            let wave = |ch: u32| (0..600_000u32).map(|i| ((i / (997 + 131 * ch + seed) % 7) as f32 / 7.0 - 0.4) * (i as f32 * 0.37).sin()).collect();
            AudioBuffer { sample_rate: rate, channels: vec![wave(0), wave(1)] }
        };
        let palette: Vec<Color32> = (0..=255).map(Color32::from_gray).collect();
        let mut renderer = Renderer::new(&egui::Context::default(), palette);
        let params = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
        for (generation, audio) in [(1, file(0)), (2, file(40))] {
            let state = Document::from_buffer(audio.clone()).unwrap().state;
            // The whole file (37 FFTs a column), a closer view, the other frequency axis, one FFT a column.
            for (start, end, per_col, log_freq) in [
                (0.0, 600_000.0, 4_700.0, true),
                (250_000.0, 400_000.0, 1_100.0, true),
                (0.0, 600_000.0, 4_700.0, false),
                (300_000.0, 310_000.0, 50.0, true),
            ] {
                let params = SpectrogramParams { log_freq, ..params };
                let columns = Columns::covering(start, end, per_col, &params);
                let got = picture(&mut renderer, Job { generation, columns, rows: 48, params }, &state);
                assert_eq!(got.images.len(), 2);
                for (samples, image) in audio.channels.iter().zip(&got.images) {
                    let alone = spectrogram::render(samples, rate, columns.start, columns.end, columns.cols, 48, &params);
                    assert!(alone.iter().any(|l| *l > 100), "there is something to see");
                    assert_eq!(image.size, [columns.cols, 48]);
                    assert!(image.pixels.iter().zip(&alone).all(|(px, l)| *px == Color32::from_gray(*l)), "file {generation}, view from {start}");
                }
            }
        }
    }
}
