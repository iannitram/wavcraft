//! State types, layout constants, and drag/dialog structs for the Multitrack editor view.

mod defaults;
mod interaction;
mod layout;
mod view;

pub use interaction::{MtTool, NewDialog};
pub use view::MtView;

pub(super) use interaction::{ClipDrag, MarqueeDrag, PropsForm, RightClipDrag, RightDropMenu, SlipDrag};
pub(super) use layout::{
    DIALOG_RATES, FrameActions, FrameMetrics, HEADER_ROW_H, HSCROLL_H, HeaderTab, MAX_ROW_H, MIN_ROW_H, PEAK_BINS_PER_SEC, SNAP_PX, header_w, note,
    row_h, ruler_h,
};
