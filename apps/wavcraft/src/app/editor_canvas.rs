//! Waveform and Spectral editor canvas rendering, gesture handling, and panel header helpers.

mod freq_zoom_gestures;
mod geometry;
mod overlays_menus;
mod panel_helpers;
mod ruler_layout;
mod selection_gestures;
mod spectral_draw;
mod spectral_gestures;
mod waveform_controls;
mod waveform_draw;
mod wheel;

pub(in crate::app) use self::geometry::EditorCtx;
pub(in crate::app) use self::panel_helpers::{panel_body_width, panel_menu_button};
