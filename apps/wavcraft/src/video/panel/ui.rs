//! Video panel texture polling and egui rendering.

use std::sync::mpsc::TryRecvError;

use egui::{ColorImage, TextureOptions, vec2};

use super::super::types::{Msg, PictureScale, Status, picture_size};
use super::VideoPanel;

impl VideoPanel {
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
