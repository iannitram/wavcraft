use std::time::{Duration, Instant};

use egui::Color32;
use wavcraft_core::spectrogram::{self, Columns};
use wavcraft_core::{AudioBuffer, DocState, Document, SpectrogramParams};

use super::worker::newest;
use super::{Job, Picture, Renderer};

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

#[test]
fn the_picture_after_a_delete_comes_from_the_moved_blocks_and_is_then_made_exact() {
    let rate = 8_000;
    // Short loud bursts over near silence, so a block that reaches into its neighbour shows.
    let wave: Vec<f32> = (0..900_000u32).map(|i| if i % 7_919 < 300 { (i as f32 * 0.9).sin() } else { 0.001 * (i as f32 * 0.37).sin() }).collect();
    let before = Document::from_buffer(AudioBuffer { sample_rate: rate, channels: vec![wave] }).unwrap().state;
    // Eleven hops and a bit: no whole number of hops or blocks.
    let after = wavcraft_core::doc::edit::delete(
        &before,
        100_000..101_443,
        wavcraft_core::doc::edit::ChannelMask::ALL,
        wavcraft_core::doc::edit::Crossfades::NONE,
    )
    .unwrap()
    .state;
    let palette: Vec<Color32> = (0..=255).map(Color32::from_gray).collect();
    let mut renderer = Renderer::new(&egui::Context::default(), palette);
    let params = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
    let job = |generation, state: &DocState| Job {
        generation,
        columns: Columns::covering(0.0, state.len_frames() as f64, 4_096.0, &params),
        rows: 48,
        params,
    };
    picture(&mut renderer, job(1, &before), &before);

    let second = job(2, &after);
    let mut audio = vec![0.0; after.len_frames() as usize];
    after.read(0, 0, &mut audio).unwrap();
    let c = second.columns;
    let alone = spectrogram::render(&audio, rate, c.start, c.end, c.cols, 48, &params);
    let exact = |p: &Picture| p.images[0].pixels.iter().zip(&alone).all(|(px, l)| *px == Color32::from_gray(*l));
    // One picture at a time, in the order sent: `take` keeps only the newest, which could already
    // be the refined one. The time limit only ends a hung test.
    renderer.ask(second, &after);
    let next = || renderer.pictures.recv_timeout(Duration::from_secs(60)).expect("the worker sends a picture");
    let first = next();
    assert!(first.job == second && !exact(&first), "the first picture reuses the moved blocks");
    while !exact(&next()) {}
}
