//! macOS microphone permission hints and input open error messages.

/// What to do about a microphone that macOS blocks (the privacy setting).
const MIC_PERMISSION: &str =
    "macOS may be blocking the microphone. Allow WavCraft in System Settings > Privacy & Security > Microphone, then record again.";

/// The hint for a take that is silent on macOS, where the microphone is often blocked by the
/// privacy setting. `frames` and `rate` say how much audio has arrived and `peak_so_far` is the
/// loudest sample so far. Returns the hint once at least two seconds have arrived and every
/// sample has been exact zero; otherwise `None`. A rate of 0 is never a hint.
pub fn mic_blocked_hint(os: &str, frames: u64, rate: u32, peak_so_far: f32) -> Option<String> {
    if os != "macos" || rate == 0 || frames < 2 * u64::from(rate) || peak_so_far != 0.0 {
        return None;
    }
    Some(format!("No sound is coming in. {MIC_PERMISSION}"))
}

/// The text of an error from opening the input. On macOS the permission is named after it, since
/// a blocked microphone often fails to open; elsewhere the error is returned unchanged.
pub fn open_error_text(os: &str, err: &str) -> String {
    if os != "macos" {
        return err.to_string();
    }
    format!("{err}. {MIC_PERMISSION}")
}
