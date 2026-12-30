//! Preview seeds, shortcut help rows, format/size labels, and metadata chunks.

use crate::app::*;

/// How much of a generator a dialog's Preview plays, in seconds, looped.
pub(in crate::app) const PREVIEW_SECONDS: f64 = 2.0;
/// Previews of noise are the same every time, so a changed setting is what you hear change.
pub(in crate::app) const PREVIEW_SEED: u64 = 0x5EED;

/// A seed for noise that differs between runs.
pub(in crate::app) fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// `seed=N` pulled out of a `GENERATE` argument string: the seed (the clock's when absent) and
/// the rest.
pub(in crate::app) fn split_seed(args: &str) -> (Result<u64, String>, String) {
    let mut seed = Ok(clock_seed());
    let rest: Vec<&str> = args
        .split_whitespace()
        .filter(|w| match w.strip_prefix("seed=") {
            Some(n) => {
                seed = n.parse::<u64>().map_err(|_| format!("seed={n}: a whole number"));
                false
            }
            None => true,
        })
        .collect();
    (seed, rest.join(" "))
}

/// The Help list's rows: the action table in menu order, one row per bound chord.
pub(in crate::app) fn shortcut_help_rows(mac: bool) -> Vec<(&'static str, &'static str, String)> {
    let keymap = Keymap::new();
    TABLE.iter().flat_map(|action| keymap.chords(Command::Action(action.id)).map(move |chord| (action.name, action.menu, chord.text(mac)))).collect()
}

/// Draw the Help list as a table, each label and each command's keys as their own text.
pub(in crate::app) fn shortcut_help_content(ui: &mut egui::Ui, mac: bool) {
    help_list::table(ui, &shortcut_help_rows(mac));
}

/// "AIFF-C, little-endian (sowt)" for an AIFF save, else the format's name.
pub(in crate::app) fn format_label(format: SaveFormat, aiff: AiffKind) -> &'static str {
    if format == SaveFormat::Aiff { aiff.describe() } else { format.name() }
}

/// The estimated size line of the export dialog. An MP3 estimate is the constant-bit-rate size
/// (A3.10); the FLAC estimate depends on the audio.
pub(in crate::app) fn format_size_label(e: &SizeEstimate, format: SaveFormat) -> String {
    let human = wavcraft_core::space::format_bytes(e.bytes);
    if e.exact {
        format!("File size: {human} ({} bytes)", e.bytes)
    } else if format == SaveFormat::Mp3 {
        format!("File size: about {human} (estimate: constant bit rate)")
    } else {
        format!("File size: about {human} (estimate: FLAC depends on the audio)")
    }
}

/// The extra chunks a save writes when "Include markers and other metadata" is on. This is
/// the one place the marker and metadata features add theirs. Test only: with
/// `WAVCRAFT_TEST_SAVE_CHUNK` set, a `TEST` chunk, so the switch can be checked on a file.
pub(in crate::app) fn metadata_chunks() -> Vec<ExtraChunk> {
    let mut chunks = Vec::new();
    if std::env::var_os("WAVCRAFT_TEST_SAVE_CHUNK").is_some() {
        chunks.push(ExtraChunk { id: *b"TEST", data: b"wavcraft test chunk".to_vec() });
    }
    chunks
}
