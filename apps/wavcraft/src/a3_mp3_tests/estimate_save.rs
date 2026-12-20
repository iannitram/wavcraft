//! MP3 size-estimate and control-line save tests for `a3_mp3_tests`.

use super::*;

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
