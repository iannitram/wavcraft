//! Video file probing, frame decoding, and the background decode worker thread.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use soundcraft_video::{Movie, VideoError};

use super::types::{Info, Msg, Req, Shown, Status, frame_index};

/// Decoded frames the worker keeps (a 1080p frame is 8 MB).
pub const CACHE_FRAMES: usize = 3;
/// The largest picture sent to the window.
pub const MAX_W: u32 = 960;
pub const MAX_H: u32 = 540;

/// Open the file and describe it, or say why it cannot be shown.
pub(super) fn open_movie(path: &Path) -> Result<(Movie, Info), Status> {
    let file = std::fs::File::open(path).map_err(|e| Status::Failed(e.to_string()))?;
    let mut movie = match Movie::open_source(Arc::new(file)) {
        Ok(m) => m,
        Err(VideoError::NoVideoTrack) => return Err(Status::NoVideo),
        Err(e) => return Err(Status::Failed(e.to_string())),
    };
    let i = movie.info().clone();
    if !i.decodable {
        return Err(Status::Unsupported(i.codec_detail));
    }
    movie.set_cache_frames(CACHE_FRAMES);
    let info = Info { width: i.width, height: i.height, fps: i.frame_rate, frames: i.frame_count, duration: i.duration, codec: i.codec_detail };
    Ok((movie, info))
}

/// What a movie file is, for putting it on a Video track (f129): opens it, reads its header only.
pub fn probe(path: &Path) -> Result<Info, String> {
    open_movie(path).map(|(_, info)| info).map_err(|s| s.text())
}

/// Decode the frame shown at `secs` and scale it for the window.
pub(super) fn decode(movie: &mut Movie, info: &Info, secs: f64) -> Result<Shown, String> {
    let index =
        movie.frame_index_at(secs).or_else(|| frame_index(secs, info.fps, info.frames)).ok_or_else(|| "no picture at that time".to_string())?;
    let frame = movie.frame(index).map_err(|e| e.to_string())?;
    let fitted = frame.fit(MAX_W, MAX_H);
    Ok(Shown {
        index: frame.index,
        time: frame.time,
        src_width: frame.width,
        src_height: frame.height,
        width: fitted.width,
        height: fitted.height,
        rgba: fitted.rgba,
    })
}

pub(super) fn worker(path: &Path, rx: &Receiver<Req>, tx: &Sender<Msg>, ctx: &egui::Context) {
    let (mut movie, problem) = match open_movie(path) {
        Ok((m, info)) => {
            let _ = tx.send(Msg::Opened(Status::Ready(info.clone())));
            (Some((m, info)), String::new())
        }
        Err(status) => {
            let why = status.text();
            let _ = tx.send(Msg::Opened(status));
            (None, why)
        }
    };
    ctx.request_repaint();
    while let Ok(first) = rx.recv() {
        // Everything waiting: of the playhead's requests only the newest is worth decoding.
        let mut batch = vec![first];
        while let Ok(r) = rx.try_recv() {
            batch.push(r);
        }
        let last_auto = batch.iter().rposition(|Req::Show { must, .. }| !must);
        for (i, Req::Show { seq, secs, must }) in batch.into_iter().enumerate() {
            if !must && Some(i) != last_auto {
                continue;
            }
            let result = match &mut movie {
                Some((m, info)) => decode(m, info, secs),
                None => Err(problem.clone()),
            };
            if tx.send(Msg::Frame { seq, result }).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    }
}
