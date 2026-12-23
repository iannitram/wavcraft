//! The spectral display's pictures, rendered on a worker thread.
//!
//! Zoomed out, a picture of the audio alone analyses all of it that is on screen: about 140 ms
//! per channel for three hours, far longer than a frame. So the window asks for a picture and
//! goes on drawing the one it has until the new one arrives.
//!
//! The worker also keeps the open file's overviews (see `wavcraft_core::spectrogram::Overview`),
//! from which a far view takes a few milliseconds. It builds them before the file's first
//! picture: that picture shows the whole file, so it would run the same FFTs anyway.

mod overviews;
#[cfg(test)]
mod unit_tests;
mod worker;

use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Color32, ColorImage};
use wavcraft_core::spectrogram::Columns;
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

impl Renderer {
    /// Start the worker. It colours levels with `palette` and wakes `ctx` when a picture is ready.
    pub fn new(ctx: &egui::Context, palette: Vec<Color32>) -> Renderer {
        let (jobs, inbox) = channel::<Option<(Job, DocState)>>();
        let (outbox, pictures) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || worker::run(inbox, outbox, ctx, palette));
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
