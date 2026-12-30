//! Free helper functions, `RawDialog`, and frame-logic helpers for [`super::WaveApp`].

mod fade_markers;
mod frame_logic;
mod frame_logic_tail;
mod input_drop;
mod keyboard;
mod keyboard_pass;
mod lasso_parse;
mod misc_helpers;
mod pref_widgets;
mod prefs_raw;
mod preview_format;
mod ruler_drawing;
mod snap_labels;
mod theme_palette;
mod toolbar_widgets;

pub(in crate::app) use self::fade_markers::*;
pub(in crate::app) use self::input_drop::*;
pub(in crate::app) use self::keyboard::*;
pub(in crate::app) use self::keyboard_pass::*;
pub(in crate::app) use self::lasso_parse::*;
pub(in crate::app) use self::misc_helpers::*;
pub(in crate::app) use self::pref_widgets::*;
pub(in crate::app) use self::prefs_raw::*;
pub(in crate::app) use self::preview_format::*;
pub(in crate::app) use self::ruler_drawing::*;
pub(in crate::app) use self::snap_labels::*;
pub(in crate::app) use self::theme_palette::*;
pub(in crate::app) use self::toolbar_widgets::*;

pub(crate) use self::input_drop::wheel_input;
