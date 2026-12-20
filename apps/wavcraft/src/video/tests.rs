//! Unit tests for the video panel, frame indexing, and picture scaling.

mod decode_tests;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::channel;

pub(super) use super::decode::{decode, open_movie};
use super::panel::VideoPanel;
pub(super) use super::types::{PictureScale, Status, frame_index, picture_size};

#[test]
fn disconnect_answers_outstanding_requests_with_err() {
    let (request_tx, _request_rx) = channel();
    let (message_tx, message_rx) = channel();
    let mut panel = VideoPanel {
        path: PathBuf::new(),
        status: Status::Loading,
        tx: request_tx,
        rx: message_rx,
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
    };
    panel.request(0.0, true);
    drop(message_tx);

    assert!(panel.poll(&egui::Context::default()).contains(&(1, "ERR video detached".to_string())));
}

#[test]
fn frame_index_maps_time_through_the_frame_rate() {
    assert_eq!(frame_index(0.0, 24.0, 48), Some(0));
    assert_eq!(frame_index(0.5, 24.0, 48), Some(12));
    assert_eq!(frame_index(0.0416, 24.0, 48), Some(0), "just before frame 1 is still frame 0");
    assert_eq!(frame_index(1.0 / 24.0, 24.0, 48), Some(1));
    assert_eq!(frame_index(1.999, 24.0, 48), Some(47));
    assert_eq!(frame_index(2.0, 24.0, 48), Some(47), "the end shows the last frame");
    assert_eq!(frame_index(99.0, 24.0, 48), Some(47));
    assert_eq!(frame_index(0.5, 29.97, 60), Some(14));
    // A time worked out from a sample position (k / rate) must not fall under its frame.
    assert_eq!(frame_index(12.0 / 24.0, 24.0, 48), Some(12));
    assert_eq!(frame_index(36_000.0 / 48_000.0, 24.0, 48), Some(18));
}

#[test]
fn frame_index_refuses_what_has_no_picture() {
    assert_eq!(frame_index(-0.1, 24.0, 48), None);
    assert_eq!(frame_index(f64::NAN, 24.0, 48), None);
    assert_eq!(frame_index(f64::INFINITY, 24.0, 48), None);
    assert_eq!(frame_index(0.0, 24.0, 0), None);
    assert_eq!(frame_index(0.0, 0.0, 10), None);
    assert_eq!(frame_index(0.0, f64::NAN, 10), None);
}

#[test]
fn fit_scales_up_and_down_keeping_the_aspect() {
    let [w, h] = picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::Fit);
    assert!((w - 888.888_9).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
    let [w, h] = picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::Fit);
    assert!((w - 666.666_7).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
}

#[test]
fn best_fit_never_enlarges_the_picture() {
    assert_eq!(picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::BestFit), [320.0, 240.0]);
    let [w, h] = picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::BestFit);
    assert!((w - 888.888_9).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
}

#[test]
fn actual_is_the_native_size() {
    assert_eq!(picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::Actual), [320.0, 240.0]);
    assert_eq!(picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::Actual), [1920.0, 1080.0]);
}

#[test]
fn a_picture_without_a_size_has_no_size() {
    for scale in [PictureScale::Fit, PictureScale::BestFit, PictureScale::Actual] {
        assert_eq!(picture_size([0.0, 100.0], [960.0, 500.0], scale), [0.0, 0.0]);
        assert_eq!(picture_size([f32::NAN, 100.0], [960.0, 500.0], scale), [0.0, 0.0]);
    }
}
