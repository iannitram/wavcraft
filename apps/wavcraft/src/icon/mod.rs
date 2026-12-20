//! Runtime window icon and desktop application ID (`S5.3`).
//!
//! Renders the WavCraft rounded-square waveform icon in pure safe Rust so every build carries its
//! window/taskbar icon without adding an image-decoder build or runtime dependency, and exposes
//! [`APP_ID`] for Wayland/KDE taskbar matching (`app.wavcraft.WavCraft`).

mod geometry;
mod render;
#[cfg(test)]
mod unit_tests;

/// Reverse-DNS desktop & Wayland application ID (`app.wavcraft.WavCraft`).
pub const APP_ID: &str = "app.wavcraft.WavCraft";

pub use render::window_icon;
