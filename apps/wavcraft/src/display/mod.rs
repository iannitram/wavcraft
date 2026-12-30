//! Screen maths: drawing in physical pixels on high-DPI displays, and keeping the window on a
//! monitor that is still connected.
//!
//! egui lays out in points; a Retina or 150 % display has `pixels_per_point` of 2.0 or 1.5.
//! A column per *point* is then a half-resolution waveform with blurry edges, so the editor
//! asks for a column per *physical pixel* ([`physical_columns`]) and puts each on a pixel
//! centre ([`column_x`]) with a one-pixel line ([`hairline`]). The window rectangle is kept in
//! physical pixels (what the operating system and winit report) in a small text file.

mod dpi;
mod keeper;
mod rect;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub use dpi::hairline;
pub use dpi::{column_x, physical_columns, sane_scale};
pub use keeper::WindowKeeper;
pub use rect::PxRect;
#[cfg(test)]
pub use rect::{clamp_to_monitors, is_on_screen};
