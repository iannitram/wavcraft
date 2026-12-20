//! Video panel worker lifecycle, request tracking, and control-channel waiters.

mod ui;
mod waiters;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::TextureHandle;

use super::decode::worker;
use super::types::{Msg, PictureScale, Req, Status};
pub use waiters::Waiters;

/// The panel: a worker, the newest picture as a texture, and the file's status.
pub struct VideoPanel {
    pub path: PathBuf,
    pub status: Status,
    pub(super) tx: Sender<Req>,
    pub(super) rx: Receiver<Msg>,
    pub(super) seq: u64,
    pub(super) outstanding: Vec<u64>,
    /// The newest request sent for the playhead, and whether its picture is still to come.
    pub(super) auto_seq: u64,
    pub(super) in_flight: bool,
    /// The time last asked for from the playhead (frames are asked for again only on a change).
    pub(super) last_asked: Option<f64>,
    pub(super) shown_seq: u64,
    pub(super) texture: Option<TextureHandle>,
    /// The index, time and size of the picture on screen.
    pub shown: Option<(usize, f64, u32, u32)>,
    /// The last decode error (a time that has no picture, say), shown under the picture.
    pub last_error: Option<String>,
    pub(super) scale: Cell<PictureScale>,
    pub(super) full_screen: Cell<bool>,
}

impl VideoPanel {
    /// Attach `path`: a worker opens it and answers requests. Never blocks.
    pub fn attach(path: PathBuf, ctx: &egui::Context) -> VideoPanel {
        let (req_tx, req_rx) = channel();
        let (msg_tx, msg_rx) = channel();
        let (wp, wctx) = (path.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("video decode".into()).spawn(move || worker(&wp, &req_rx, &msg_tx, &wctx));
        let status = if spawned.is_ok() { Status::Loading } else { Status::Failed("could not start the decoder".to_string()) };
        VideoPanel {
            path,
            status,
            tx: req_tx,
            rx: msg_rx,
            seq: 0,
            outstanding: Vec::new(),
            auto_seq: 0,
            in_flight: false,
            last_asked: None,
            shown_seq: 0,
            texture: None,
            shown: None,
            last_error: None,
            scale: Cell::new(PictureScale::default()),
            full_screen: Cell::new(false),
        }
    }

    /// Ask for the picture at `secs`. `must` requests are always answered.
    pub fn request(&mut self, secs: f64, must: bool) -> u64 {
        self.seq += 1;
        if !must {
            self.auto_seq = self.seq;
            self.in_flight = true;
            self.last_asked = Some(secs);
        }
        self.outstanding.push(self.seq);
        let _ = self.tx.send(Req::Show { seq: self.seq, secs, must });
        self.seq
    }

    /// Follow the playhead: ask for its picture when it moved and the last ask is answered.
    pub fn follow(&mut self, secs: f64) {
        if !self.in_flight && self.last_asked != Some(secs) && matches!(self.status, Status::Ready(_) | Status::Loading) {
            self.request(secs, false);
        }
    }
}
