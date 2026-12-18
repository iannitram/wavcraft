use egui::Color32;

/// The four channel colours of the frequency display (same across all sets).
pub const CHANNEL: [Color32; 4] =
    [Color32::from_rgb(64, 200, 140), Color32::from_rgb(90, 160, 235), Color32::from_rgb(235, 190, 80), Color32::from_rgb(220, 110, 200)];

/// A colour from user settings (track, marker, wave and ground colours) or computed channels.
pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A colour from channel bytes, with alpha (not premultiplied).
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The ground of a time selection in the waveform, as in Audition: near white, with the waveform
/// drawn dark on it (a light canvas gets a blue-grey so the selection still shows).
pub fn selection_ground(dark_canvas: bool) -> Color32 {
    if dark_canvas { Color32::from_rgb(232, 236, 244) } else { Color32::from_rgb(200, 212, 232) }
}

/// A light veil over a selected time range where the content keeps its own colours (the spectral
/// display, multitrack clips).
pub fn selection_veil() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 46)
}

/// The edge of a selected time range in the Multitrack Editor.
pub fn selection_edge() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 90)
}

/// `c` with its alpha replaced by `a` (not premultiplied).
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
