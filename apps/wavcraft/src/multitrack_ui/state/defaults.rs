//! Default initialization for `MtView`.

use std::collections::HashMap;

use crate::mt_rack::MtRackState;

use super::super::transport::Transport;
use super::interaction::MtTool;
use super::layout::HeaderTab;
use super::view::MtView;

impl Default for MtView {
    fn default() -> Self {
        MtView {
            mt: None,
            saved_mark: None,
            replacing: None,
            close_answered: false,
            close_answer: None,
            show: false,
            dialog: None,
            selected: None,
            sel_clip: None,
            sel_clips: Vec::new(),
            props: None,
            rename: None,
            message: None,
            transport: Transport::default(),
            take_dir: std::env::temp_dir().join("wavcraft-takes"),
            recorder: None,
            arm_input: 1,
            edit_request: None,
            px_per_sec: 32.0,
            import_at: 0.0,
            sessions_made: 0,
            last_new_folder: None,
            last_new_format: (48_000, 32, false),
            ruler_drag: None,
            mix_normalize: false,
            lanes: HashMap::new(),
            dragging: None,
            session_gen: 0,
            peak_cache: HashMap::new(),
            clip_drag: None,
            clip_trim: None,
            scroll_x: 0.0,
            last_lane_width: 800.0,
            show_punch: false,
            last_rows: Vec::new(),
            last_canvas_rect: None,
            drop_hover_pos: None,
            header_tab: HeaderTab::Fx,
            track_heights: HashMap::new(),
            scroll_y: 0.0,
            last_ruler_rect: None,
            last_nav_rect: None,
            lane_drag: None,
            tool: MtTool::Move,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_gen: 0,
            clipboard: Vec::new(),
            suspend_groups: false,
            session_props: None,
            add_tracks: None,
            match_loudness: None,
            silence_insert: None,
            stretch_props: None,
            clip_color: None,
            inline_rename: None,
            inline_gain: None,
            slip_drag: None,
            right_drag: None,
            right_drop_menu: None,
            marquee_drag: None,
            snap_guide: None,
            last_open_files: Vec::new(),
            rack: MtRackState::default(),
            request: None,
        }
    }
}
