//! A3.10: the MP3 size estimate through the window. `SAVEOPTS estimate mp3 16` answers the
//! constant-bit-rate size at the default 192 kbps, and the Save As size line says so.
//! A3.6: `SAVE <path>.mp3 [bitrate=..] [channels=..]` writes an MP3 through the window.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "a3_mp3_tests.rs"] mod a3_mp3_tests;`

use super::*;

/// A folder for one test, removed when it ends. Declare it before the window.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-a3-mp3-{}-{name}", std::process::id()));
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

/// Two channels of `frames` deterministic 16-bit samples each (never -32768).
fn stereo_samples(frames: usize) -> Vec<Vec<i32>> {
    let l = (0..frames).map(|i| ((i * 7919) % 20_001) as i32 - 10_000).collect();
    let r = (0..frames).map(|i| ((i * 104_729) % 20_011) as i32 - 10_005).collect();
    vec![l, r]
}

/// A plain PCM WAV, 16-bit, 48 kHz, interleaved; the frame count is the channels' length.
fn write_wav(path: &Path, channels: &[Vec<i32>]) {
    let ch = channels.len() as u16;
    let frames = channels[0].len();
    let data_len = (frames * usize::from(ch) * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000 * u32::from(ch) * 2).to_le_bytes());
    out.extend_from_slice(&(ch * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for f in 0..frames {
        for c in channels {
            out.extend_from_slice(&(c[f] as i16).to_le_bytes());
        }
    }
    std::fs::write(path, out).expect("write the test WAV");
}

fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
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

#[test]
fn the_mp3_estimate_reaches_the_control_line() {
    let scratch = Scratch::new("estimate");
    let path = scratch.0.join("five.wav");
    // 5 s at 48 kHz, stereo: 192 kbps for 5 s is 120000 bytes.
    write_wav(&path, &stereo_samples(240_000));
    let mut app = a_window(&scratch);
    assert_eq!(ask(&mut app, &format!("OPEN {}", path.display())), "OK");
    settle(&mut app);
    let answer = ask(&mut app, "SAVEOPTS estimate mp3 16");
    assert!(answer.starts_with("OK bytes="), "{answer}");
    assert!(answer.ends_with(" exact=0"), "{answer}");
    let bytes = answer
        .strip_prefix("OK bytes=")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse::<u64>().ok())
        .expect("a byte count after bytes=");
    assert!((118_800..=121_200).contains(&bytes), "{answer}");
}

#[test]
fn the_size_line_says_constant_bit_rate() {
    let estimate = SizeEstimate { bytes: 120_000, exact: false };
    let mp3 = format_size_label(&estimate, SaveFormat::Mp3);
    assert!(mp3.contains("constant bit rate") && !mp3.contains("FLAC"), "{mp3}");
    let flac = format_size_label(&estimate, SaveFormat::Flac);
    assert!(flac.contains("FLAC"), "{flac}");
}

/// Open a WAV of `channels` in a fresh window.
fn open_wav(scratch: &Scratch, name: &str, channels: &[Vec<i32>]) -> WaveApp {
    let path = scratch.0.join(name);
    write_wav(&path, channels);
    let mut app = a_window(scratch);
    assert_eq!(ask(&mut app, &format!("OPEN {}", path.display())), "OK");
    settle(&mut app);
    app
}

fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).expect("the saved file").len()
}

#[test]
fn save_mp3_over_the_control_line() {
    let scratch = Scratch::new("save-line");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let out = scratch.0.join("out.mp3");
    assert_eq!(ask(&mut app, &format!("SAVE {} bitrate=128 channels=1", out.display())), "OK");
    settle(&mut app);
    assert!((78_400..=81_600).contains(&size_of(&out)), "{}", size_of(&out));
    assert_eq!(ask(&mut app, &format!("OPEN {}", out.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert!(state.contains("channels=1") && state.contains("rate=48000"), "{state}");
    let bad = scratch.0.join("bad.mp3");
    let answer = ask(&mut app, &format!("SAVE {} bitrate=100", bad.display()));
    assert!(answer.starts_with("ERR") && answer.contains("bitrate="), "{answer}");
    assert!(!bad.exists());
}

#[test]
fn a_plain_mp3_save_is_192_stereo() {
    let scratch = Scratch::new("plain");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let out = scratch.0.join("d.mp3");
    assert_eq!(ask(&mut app, &format!("SAVE {}", out.display())), "OK");
    settle(&mut app);
    assert!((119_000..=122_500).contains(&size_of(&out)), "{}", size_of(&out));
    assert_eq!(ask(&mut app, &format!("OPEN {}", out.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert!(state.contains("channels=2") && state.contains("rate=48000"), "{state}");
}

#[test]
fn a_mono_document_saves_as_mono_mp3() {
    let scratch = Scratch::new("mono");
    let mut app = open_wav(&scratch, "mono.wav", &stereo_samples(240_000)[..1]);
    let out = scratch.0.join("m.mp3");
    assert_eq!(ask(&mut app, &format!("SAVE {} bitrate=64", out.display())), "OK");
    settle(&mut app);
    assert!((39_000..=41_000).contains(&size_of(&out)), "{}", size_of(&out));
    assert_eq!(ask(&mut app, &format!("OPEN {}", out.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert!(state.contains("channels=1"), "{state}");
}

#[test]
fn an_unknown_extension_names_mp3() {
    let scratch = Scratch::new("unknown");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(4_800));
    let answer = ask(&mut app, &format!("SAVE {}", scratch.0.join("x.xyz").display()));
    assert!(answer.starts_with("ERR") && answer.contains(".mp3"), "{answer}");
}

#[test]
fn the_dialog_choice_reaches_the_file() {
    let scratch = Scratch::new("dialog");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    app.mp3_bitrate = 128;
    app.mp3_mono = true;
    let out = scratch.0.join("d.mp3");
    assert_eq!(ask(&mut app, &format!("SAVEOPTS dialog mp3 16 {}", out.display())), "OK");
    settle(&mut app);
    assert!((78_400..=81_600).contains(&size_of(&out)), "{}", size_of(&out));
    assert!(ask(&mut app, "SAVEOPTS show").contains("format=mp3"));
    assert_eq!(ask(&mut app, &format!("OPEN {}", out.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert!(state.contains("channels=1"), "{state}");
}

#[test]
fn the_size_line_follows_the_dialog_choice() {
    let scratch = Scratch::new("size-choice");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    assert!(ask(&mut app, "SAVEOPTS set mp3 16").starts_with("OK format=mp3"));
    app.mp3_bitrate = 128;
    app.mp3_mono = false;
    let estimate = app.export_estimate().and_then(Result::ok).expect("an MP3 estimate");
    assert!((79_200..=80_800).contains(&estimate.bytes) && !estimate.exact, "{estimate:?}");
    app.mp3_bitrate = 320;
    let estimate = app.export_estimate().and_then(Result::ok).expect("an MP3 estimate");
    assert!((198_000..=202_000).contains(&estimate.bytes) && !estimate.exact, "{estimate:?}");
    let answer = ask(&mut app, "SAVEOPTS estimate mp3 16");
    assert!(answer.starts_with("OK bytes="), "{answer}");
    let bytes = answer
        .strip_prefix("OK bytes=")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse::<u64>().ok())
        .expect("a byte count after bytes=");
    assert!((198_000..=202_000).contains(&bytes), "{answer}");
}

// A3.7: the Save As / Export window, drawn headless and read through the accessibility tree.
use egui::accesskit::{Node, Role, Toggled};

/// One frame of the Save As / Export window; the accessibility nodes it drew.
fn export_frame(app: &mut WaveApp, events: Vec<egui::Event>) -> Vec<Node> {
    let ctx = app.ctx.clone();
    ctx.enable_accesskit();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
    let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
    let mut output = ctx.run_ui(raw, |_ui| app.export_window(&ctx));
    output.textures_delta.clear();
    match output.platform_output.accesskit_update {
        Some(update) => update.nodes.into_iter().map(|(_, node)| node).collect(),
        None => Vec::new(),
    }
}

/// The window with MP3 chosen. A window sizes itself on its first frame and shows on its second.
fn mp3_window_nodes(app: &mut WaveApp) -> Vec<Node> {
    assert!(ask(app, "SAVEOPTS set mp3 16").starts_with("OK format=mp3"));
    app.export_open = true;
    export_frame(app, Vec::new());
    export_frame(app, Vec::new())
}

/// The widget whose label or value is exactly `text`.
fn named<'a>(nodes: &'a [Node], text: &str) -> &'a Node {
    nodes.iter().find(|n| n.label() == Some(text) || n.value() == Some(text)).unwrap_or_else(|| panic!("the window drew nothing named {text:?}"))
}

#[test]
fn the_save_as_window_shows_the_mp3_choices() {
    let scratch = Scratch::new("window-stereo");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let nodes = mp3_window_nodes(&mut app);
    // The format buttons include MP3, and it is the chosen one.
    for name in ["WAV", "AIFF", "FLAC", "MP3"] {
        named(&nodes, name);
    }
    assert_eq!(named(&nodes, "MP3").toggled(), Some(Toggled::True));
    // The bit-rate list: 14 values, 32 to 320, and 192 is the one selected.
    assert_eq!(MP3_BITRATES.len(), 14);
    assert_eq!((MP3_BITRATES[0], MP3_BITRATES[13]), (32, 320));
    assert_eq!(app.mp3_bitrate, 192);
    assert!(nodes.iter().any(|n| n.role() == Role::ComboBox && n.value() == Some("192 kbps")));
    // A stereo file: the Mono box is on offer. The sample-type row is greyed.
    assert!(!named(&nodes, "Mono").is_disabled());
    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
        assert!(named(&nodes, ty.describe()).is_disabled(), "{} should be greyed", ty.describe());
    }
    // The size line says constant bit rate, and the control line's dialog path still saves.
    let size = nodes.iter().filter_map(|n| n.value()).find(|v| v.starts_with("File size:")).expect("a size line");
    assert!(size.contains("constant bit rate"), "{size}");
    let out = scratch.0.join("w.mp3");
    assert_eq!(ask(&mut app, &format!("SAVEOPTS dialog mp3 16 {}", out.display())), "OK");
    settle(&mut app);
    assert!(out.exists());
}

#[test]
fn the_mono_box_is_greyed_for_a_mono_file() {
    let scratch = Scratch::new("window-mono");
    let mut app = open_wav(&scratch, "mono.wav", &stereo_samples(240_000)[..1]);
    let nodes = mp3_window_nodes(&mut app);
    assert!(named(&nodes, "Mono").is_disabled());
    assert!(named(&nodes, SampleType::Int16.describe()).is_disabled());
}

#[test]
fn the_bit_rate_list_has_the_14_rates() {
    let scratch = Scratch::new("window-list");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let nodes = mp3_window_nodes(&mut app);
    let b = nodes.iter().find(|n| n.role() == Role::ComboBox && n.value() == Some("192 kbps")).and_then(|n| n.bounds()).expect("the bit-rate box");
    let pos = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
    let click = |pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
        ]
    };
    export_frame(&mut app, click(true));
    export_frame(&mut app, click(false));
    export_frame(&mut app, Vec::new());
    let nodes = export_frame(&mut app, Vec::new());
    let mut shown: Vec<String> = nodes.iter().filter_map(|n| n.label().or(n.value())).filter(|t| t.ends_with(" kbps")).map(str::to_string).collect();
    shown.sort();
    shown.dedup();
    let mut want: Vec<String> = MP3_BITRATES.iter().map(|b| format!("{b} kbps")).collect();
    want.sort();
    assert_eq!(shown, want);
}
