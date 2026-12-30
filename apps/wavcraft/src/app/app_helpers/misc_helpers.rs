//! Block delay, drop notice, marker drag predicate, one-shot lookup, and meter source.

use crate::app::*;

/// Test only: `WAVCRAFT_TEST_SAVE_DELAY_MS` slows a save down per 64 K-frame block.
pub(in crate::app) fn test_block_delay() -> std::time::Duration {
    let ms = std::env::var("WAVCRAFT_TEST_SAVE_DELAY_MS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    std::time::Duration::from_millis(ms)
}

/// The History panel's notice for steps the byte cap removed since `seen` was last shown: the same
/// `history.dropped` text as the panel line, or `None` unless the dropped count has risen.
pub(in crate::app) fn drop_notice(seen: u64, now: u64, cap_bytes: u64) -> Option<String> {
    (now > seen).then(|| {
        let (n, gb) = ((now - seen).to_string(), format!("{:.1}", cap_bytes as f64 / 1e9));
        tr_args("history.dropped", &[&n, &gb])
    })
}

/// Whether a drag that starts on a marker flag may grab the marker: the primary button only, and not
/// with the Hand or Zoom tool (their drags scroll and zoom; right and middle drags do those too).
pub(in crate::app) fn marker_drag_may_start(button: egui::PointerButton, tool: Tool) -> bool {
    button == egui::PointerButton::Primary && !matches!(tool, Tool::Hand | Tool::Zoom)
}

/// The one-shot effect (`actions::ONE_SHOT`: reverse, the fades) named `name` without its
/// `effect.` prefix, for the `EFFECT` control verb (#935).
pub(in crate::app) fn one_shot_effect(name: &str) -> Option<ActionId> {
    wavcraft_core::actions::ONE_SHOT.iter().find(|a| a.name.strip_prefix("effect.") == Some(name)).map(|a| a.id)
}

/// The bars' peaks and whether they show the input: the take's peak while recording, else the
/// input's while it is open and nothing plays, else the player's.
pub(in crate::app) fn bars_source(take_peak: Option<f32>, input_open: bool, playing: bool, input: [f32; 2], output: [f32; 2]) -> ([f32; 2], bool) {
    if let Some(p) = take_peak {
        ([p, p], true)
    } else if input_open && !playing {
        (input, true)
    } else {
        (output, false)
    }
}
