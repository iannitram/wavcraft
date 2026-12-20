//! Pure video metadata, status, scaling, and worker channel message types.

/// The frame shown at `secs` for a clip of `frames` frames at a constant `fps`: the one whose
/// interval holds the time, so frame `i` is shown from `i / fps`. A time at or past the end shows
/// the last frame; a negative or non-finite time, or a clip without frames, shows none.
pub fn frame_index(secs: f64, fps: f64, frames: usize) -> Option<usize> {
    if frames == 0 || !secs.is_finite() || secs < 0.0 || !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    // A hair of slack so a time computed from a sample position (k / rate) does not fall just
    // under its frame's start.
    let i = (secs * fps + 1e-6).floor();
    Some(if i >= frames as f64 { frames - 1 } else { i as usize })
}

/// How a decoded picture is sized in the panel body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureScale {
    /// Scale to fill the body, keeping the aspect ratio (the current behaviour). The default.
    #[default]
    Fit,
    /// Like Fit, but never larger than the picture's own size.
    BestFit,
    /// The picture's own size, whatever the body is.
    Actual,
}

/// The size to draw a picture of `tex` (width, height in pixels) in a body of `body` points.
/// If a texture dimension is not finite or is <= 0, returns [0.0, 0.0]. A non-finite body
/// component counts as 0.0. Fit: s = min(bw / tw, bh / th).max(0.01). BestFit: s = min(s_fit, 1.0).
/// Actual: s = 1.0. Returns [tw * s, th * s].
pub fn picture_size(tex: [f32; 2], body: [f32; 2], scale: PictureScale) -> [f32; 2] {
    if !tex[0].is_finite() || tex[0] <= 0.0 || !tex[1].is_finite() || tex[1] <= 0.0 {
        return [0.0, 0.0];
    }
    let bw = if body[0].is_finite() { body[0] } else { 0.0 };
    let bh = if body[1].is_finite() { body[1] } else { 0.0 };
    let fit = (bw / tex[0]).min(bh / tex[1]).max(0.01);
    let s = match scale {
        PictureScale::Fit => fit,
        PictureScale::BestFit => fit.min(1.0),
        PictureScale::Actual => 1.0,
    };
    [tex[0] * s, tex[1] * s]
}

/// What the attached file is.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frames: usize,
    pub duration: f64,
    pub codec: String,
}

/// Where the attached file stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Loading,
    Ready(Info),
    NoVideo,
    Unsupported(String),
    Failed(String),
}

impl Status {
    /// The line the panel (and the control channel) shows.
    pub fn text(&self) -> String {
        match self {
            Status::Loading => "Opening the video…".to_string(),
            Status::Ready(i) => format!("{}x{} {} {:.3} fps, {} frames, {:.2} s", i.width, i.height, i.codec, i.fps, i.frames, i.duration),
            Status::NoVideo => "This file has no video track.".to_string(),
            Status::Unsupported(c) => format!("This video's codec is not supported ({c})."),
            Status::Failed(e) => format!("Could not open the video: {e}"),
        }
    }
}

/// One decoded picture, already scaled for the window.
pub struct Shown {
    pub index: usize,
    pub time: f64,
    pub src_width: u32,
    pub src_height: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub(super) enum Req {
    /// `must`: answer even when a newer request is waiting (a control-channel request).
    Show { seq: u64, secs: f64, must: bool },
}

pub(super) enum Msg {
    Opened(Status),
    Frame { seq: u64, result: Result<Shown, String> },
}
