//! Video panel UI state, texture updates, and control-channel waiters.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use egui::{ColorImage, TextureHandle, TextureOptions, vec2};

use super::decode::worker;
use super::types::{Msg, PictureScale, Req, Status, picture_size};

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

    /// Take the worker's results. Returns the control-channel answer for every picture that came.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<(u64, String)> {
        let mut answers = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(Msg::Opened(status)) => self.status = status,
                Ok(Msg::Frame { seq, result }) => {
                    self.outstanding.retain(|outstanding| *outstanding != seq);
                    if seq == self.auto_seq {
                        self.in_flight = false;
                    }
                    match result {
                        Ok(f) => {
                            answers.push((seq, format!("OK index={} size={}x{} time={:.4}", f.index, f.src_width, f.src_height, f.time)));
                            if seq >= self.shown_seq {
                                self.shown_seq = seq;
                                let image = ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
                                self.texture = Some(ctx.load_texture("video-frame", image, TextureOptions::LINEAR));
                                self.shown = Some((f.index, f.time, f.src_width, f.src_height));
                                self.last_error = None;
                            }
                        }
                        Err(e) => {
                            answers.push((seq, format!("ERR {e}")));
                            if seq >= self.shown_seq {
                                self.last_error = Some(e);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    answers.extend(self.outstanding.drain(..).map(|seq| (seq, "ERR video detached".to_string())));
                    if matches!(self.status, Status::Loading) {
                        self.status = Status::Failed("the decoder stopped unexpectedly".to_string());
                    }
                    break;
                }
            }
        }
        answers
    }

    /// Draw the panel body: the picture scaled to fit, or what is wrong with the file.
    pub fn ui(&self, ui: &mut egui::Ui) {
        ui.label(self.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
        ui.small(self.status.text());
        ui.horizontal(|ui| {
            if ui.small_button("Fit").clicked() {
                self.scale.set(PictureScale::Fit);
            }
            if ui.small_button("Best fit").clicked() {
                self.scale.set(PictureScale::BestFit);
            }
            if ui.small_button("Actual").clicked() {
                self.scale.set(PictureScale::Actual);
            }
            let full_screen_label = if self.full_screen.get() { "Windowed" } else { "Full screen" };
            if ui.small_button(full_screen_label).clicked() {
                self.full_screen.set(!self.full_screen.get());
            }
        });
        let avail = ui.available_size();
        match (&self.texture, &self.status) {
            (Some(tex), Status::Ready(_)) => {
                let t = tex.size_vec2();
                let body = if self.full_screen.get() { [avail.x, avail.y] } else { [avail.x, (avail.y - 40.0).max(40.0)] };
                let [w, h] = picture_size([t.x, t.y], body, self.scale.get());
                ui.image((tex.id(), vec2(w, h)));
                if let Some((index, time, ..)) = self.shown {
                    ui.small(format!("Frame {index}  {time:.3} s"));
                }
            }
            (None, Status::Ready(_) | Status::Loading) => {
                ui.small("Waiting for the first picture…");
            }
            _ => {}
        }
        if let Some(e) = &self.last_error {
            ui.small(e);
        }
    }
}

/// Control-channel bookkeeping: who is waiting for which picture.
#[derive(Default)]
pub struct Waiters(HashMap<u64, Sender<String>>);

impl Waiters {
    pub fn add(&mut self, seq: u64, reply: Sender<String>) {
        self.0.insert(seq, reply);
    }
    pub fn answer(&mut self, seq: u64, text: String) {
        if let Some(r) = self.0.remove(&seq) {
            let _ = r.send(text);
        }
    }
    pub fn fail_all(&mut self, text: &str) {
        for (_, r) in self.0.drain() {
            let _ = r.send(text.to_string());
        }
    }
}
