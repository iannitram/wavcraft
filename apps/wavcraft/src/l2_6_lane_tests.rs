//! L2.6 (locked): the transcript lane under the waveform. `TRANSCRIPT lane` reports the lane width
//! used for the last layout and the pixel boxes the words get for the visible frames
//! (`wavcraft_core::transcript::lane_boxes`): `OK width=<px> boxes=<n> first=<x0>-<x1>`, with
//! `first` left out when there are no boxes. Driven through the real window's `control_request` on
//! eframe's headless context, the way l1_12_sidecar_tests.rs does it.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

use wavcraft_core::transcript::{self, Transcript, Word};

const RATE: u32 = 48_000;
/// 2.5 s at 48 kHz: enough for a view of frames 0..96000.
const FRAMES: u32 = 120_000;

/// A 16-bit, 48000 Hz, stereo WAV, `FRAMES` long, of a quiet ramp.
fn write_wav(path: &Path) {
    let data_len = FRAMES * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..FRAMES {
        let v = (100 * ((i % 100) + 1)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&(-v).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// The one word every test uses: it runs 48000..72000.
fn one_word() -> Transcript {
    Transcript::new(RATE, vec![Word { text: "hello".to_string(), start: 48_000, end: 72_000 }])
}

/// A scratch folder for one test, removed when it (and the window inside it) goes.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-l2-6-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window with no settings or recent-files file, its session folder under `scratch`.
fn window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Run frames until nothing is opening, saving or queued.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One control line, then frames until the window settles.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// Open `path`, and fail if the window reports an error.
fn open(app: &mut WaveApp, path: &Path) {
    assert_eq!(ask(app, &format!("OPEN {}", path.display())), "OK", "OPEN {}", path.display());
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", path.display());
}

/// The `width`, `boxes` count and optional `first=<x0>-<x1>` of a lane reply, or None when the
/// reply is not an `OK width=<px> boxes=<n> [first=<x0>-<x1>]` line.
#[allow(clippy::type_complexity)]
fn lane_reply(reply: &str) -> Option<(u32, u32, Option<(u32, u32)>)> {
    let rest = reply.strip_prefix("OK width=")?;
    let (width, rest) = rest.split_once(" boxes=")?;
    let width = width.parse::<u32>().ok()?;
    let (boxes, first) = match rest.split_once(' ') {
        Some((boxes, first)) => (boxes, Some(first)),
        None => (rest, None),
    };
    let boxes = boxes.parse::<u32>().ok()?;
    let first = match first {
        None => None,
        Some(field) => {
            let (x0, x1) = field.strip_prefix("first=")?.split_once('-')?;
            Some((x0.parse::<u32>().ok()?, x1.parse::<u32>().ok()?))
        }
    };
    Some((width, boxes, first))
}

/// The lane reply, or a failure naming the unexpected answer.
fn lane(app: &mut WaveApp) -> (u32, u32, Option<(u32, u32)>) {
    let reply = ask(app, "TRANSCRIPT lane");
    lane_reply(&reply).unwrap_or_else(|| panic!("TRANSCRIPT lane answered {reply:?}, not an `OK width=<px> boxes=<n>` line"))
}

#[test]
fn the_lane_reply_has_width_boxes_and_first() {
    let scratch = Scratch::new("first");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &one_word()).expect("write the sidecar");
    let mut app = window(&scratch);
    open(&mut app, &wav);
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");

    let (width, boxes, first) = lane(&mut app);
    assert!(width > 0, "the lane width is a positive number of pixels");
    assert_eq!(boxes, 1, "one word overlaps the view; width={width}, first={first:?}");
    let (x0, x1) = first.expect("boxes=1 carries first=<x0>-<x1>");
    // The word 48000..72000 covers half to three quarters of the view 0..96000.
    assert!((i64::from(x0) - i64::from(width / 2)).abs() <= 1, "x0 {x0} is half the width {width}");
    assert!((i64::from(x1) - i64::from(width * 3 / 4)).abs() <= 1, "x1 {x1} is three quarters of the width {width}");
}

#[test]
fn no_transcript_means_no_boxes() {
    let scratch = Scratch::new("none");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    let mut app = window(&scratch);
    open(&mut app, &wav);
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");

    let reply = ask(&mut app, "TRANSCRIPT lane");
    let (width, boxes, first) =
        lane_reply(&reply).unwrap_or_else(|| panic!("TRANSCRIPT lane answered {reply:?}, not an `OK width=<px> boxes=<n>` line"));
    assert!(width > 0, "the lane width is a positive number of pixels: {reply}");
    assert_eq!(boxes, 0, "a document with no transcript has no boxes: {reply}");
    assert!(first.is_none(), "boxes=0 leaves first= out: {reply}");
    assert!(!reply.contains("first="), "boxes=0 leaves first= out: {reply}");
}

#[test]
fn the_lane_ignores_words_outside_the_view() {
    let scratch = Scratch::new("outside");
    let wav = scratch.0.join("a.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &one_word()).expect("write the sidecar");
    let mut app = window(&scratch);
    open(&mut app, &wav);
    // The word is 48000..72000. A view of 0..96000 shows it, so the box below really comes and goes
    // with the view and not with a lane that always answers boxes=0.
    assert!(ask(&mut app, "NAV 0 96000").starts_with("OK"), "the view is set to frames 0..96000");
    let (_, shown, _) = lane(&mut app);
    assert_eq!(shown, 1, "the word is inside the view 0..96000");
    // A view of 0..40000 shows none of it.
    assert!(ask(&mut app, "NAV 0 40000").starts_with("OK"), "the view is set to frames 0..40000");

    let (width, boxes, first) = lane(&mut app);
    assert!(width > 0, "the lane width is a positive number of pixels");
    assert_eq!(boxes, 0, "a word outside the view gives no box; width={width}");
    assert!(first.is_none(), "boxes=0 leaves first= out; width={width}");
}
