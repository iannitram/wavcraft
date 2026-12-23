//! The size an undocked panel first opens at: large enough to show its controls.

const MIN_WIDTH: f32 = 360.0;
const SIDE_MARGIN: f32 = 20.0;
/// Room left around the window inside the main one, for its title bar and edges.
const SCREEN_MARGIN: f32 = 60.0;

/// The first size of panel `id`, whose body needs `body_width`, held inside a main window `screen`
/// points high.
pub(crate) fn float_size(id: &str, body_width: f32, screen: f32) -> [f32; 2] {
    let height: f32 = match id {
        "rack" => 640.0,
        "match" => 560.0,
        "files" | "history" | "markers" | "transcript" | "findings" | "playlist" => 480.0,
        _ => 380.0,
    };
    [(body_width + SIDE_MARGIN).max(MIN_WIDTH), height.min((screen - SCREEN_MARGIN).max(SCREEN_MARGIN))]
}
