use std::ops::Range;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use wavcraft_core::DocState;
use wavcraft_core::doc::edit::ChannelMask;
use wavcraft_core::effects::Effect;
use wavcraft_core::effects::preview::Preview;
use wavcraft_core::record::MonitorRing;

use super::converter::Converter;

/// Frames per render call.
const BLOCK: usize = 1024;
/// The worker keeps at most this many frames waiting in the ring. The ring skips frames once
/// three quarters (3072) are waiting, so this keeps every frame and bounds the delay.
const TARGET_FILL_FRAMES: usize = 2048;

pub(super) enum Msg {
    Params(Vec<f64>),
    /// The dialog's Power button: `true` plays the selection dry.
    Bypass(bool),
    Stop,
}

/// What the worker writes to: the ring it fills, the channel it takes settings from, and the
/// slot it reports a failure in.
pub(super) struct Output {
    pub(super) ring: Arc<MonitorRing>,
    pub(super) rx: Receiver<Msg>,
    pub(super) error: Arc<Mutex<Option<String>>>,
    pub(super) out_rate: u32,
}

/// Record a failure in the slot; a poisoned slot is left as it is.
fn set_error(slot: &Mutex<Option<String>>, message: String) {
    if let Ok(mut current) = slot.lock() {
        *current = Some(message);
    }
}

/// Render one block into `bufs`; on failure record it and return `None`.
fn render_block(preview: &mut Preview, bufs: &mut [Vec<f32>], error: &Mutex<Option<String>>) -> Option<()> {
    let mut refs: Vec<&mut [f32]> = bufs.iter_mut().map(Vec::as_mut_slice).collect();
    match preview.render(&mut refs) {
        Ok(_) => Some(()),
        Err(err) => {
            set_error(error, err.to_string());
            None
        }
    }
}

/// Interleave per-channel blocks into `inter`.
fn interleave(bufs: &[Vec<f32>], inter: &mut [f32], channels: usize) {
    for (c, buf) in bufs.iter().enumerate() {
        for (f, &sample) in buf.iter().enumerate() {
            if let Some(slot) = inter.get_mut(f * channels + c) {
                *slot = sample;
            }
        }
    }
}

/// The worker's loop: take settings, then render one block into the ring when there is room.
pub(super) fn run(doc: DocState, effect: &dyn Effect, params: Vec<f64>, range: Range<u64>, channels: ChannelMask, output: Output) {
    let Output { ring, rx, error, out_rate } = output;
    let doc_channels = doc.channel_count();
    let mut preview = match Preview::new(effect, params, &doc, range, channels) {
        Ok(preview) => preview,
        Err(err) => {
            set_error(&error, err.to_string());
            return;
        }
    };
    let mut bufs: Vec<Vec<f32>> = (0..doc_channels).map(|_| vec![0.0; BLOCK]).collect();
    let mut inter: Vec<f32> = vec![0.0; BLOCK * doc_channels];
    let file_rate = doc.sample_rate();
    let mut conv = if out_rate == file_rate { None } else { Some(Converter::new(file_rate, out_rate, doc_channels)) };
    loop {
        loop {
            match rx.try_recv() {
                Ok(Msg::Params(new_params)) => {
                    if let Err(err) = preview.set_params(new_params) {
                        set_error(&error, err.to_string());
                    }
                }
                Ok(Msg::Bypass(on)) => preview.set_bypass(on),
                Ok(Msg::Stop) | Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => break,
            }
        }
        if ring.waiting_frames() + BLOCK <= TARGET_FILL_FRAMES {
            match conv.as_mut() {
                None => {
                    if render_block(&mut preview, &mut bufs, &error).is_none() {
                        return;
                    }
                    interleave(&bufs, &mut inter, doc_channels);
                }
                Some(conv) => {
                    while conv.have_until() < conv.need_until(BLOCK) {
                        if render_block(&mut preview, &mut bufs, &error).is_none() {
                            return;
                        }
                        conv.push_source(&bufs);
                    }
                    conv.make(BLOCK, &mut inter);
                }
            }
            ring.push(&inter);
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
}
