//! Tests for the Episode Check panel: findings list layout, row selection, fix button clicks,
//! and asynchronous check run lifecycle.

pub(super) use std::path::PathBuf;
pub(super) use std::sync::Arc;
pub(super) use std::time::{Duration, Instant};

pub(super) use wavcraft_core::DocState;
pub(super) use wavcraft_core::check::{self, Kind};
pub(super) use wavcraft_core::doc::{Channel, Piece, SourceFormat};
pub(super) use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

pub(super) use super::list::{RowRects, draw_rows};
pub(super) use super::{CheckRun, findings_list};

/// Sample rate shared by synthetic check-panel test documents.
pub(super) const RATE: u32 = 48_000;

/// Two sample finding rows used to verify Fix button alignment and hit testing.
pub(super) fn two_rows() -> Vec<check::list::Row> {
    vec![
        check::list::Row { kind: "DC offset", time: "0:12.000".to_string(), severity: "Warning", range: 576_000..672_000 },
        check::list::Row { kind: "Clipping", time: "0:06.000".to_string(), severity: "Error", range: 288_000..288_480 },
    ]
}

/// Press and release at `pos` over `rows` (three frames); the result of the releasing frame.
pub(super) fn click_at(
    ctx: &egui::Context,
    rows: &[check::list::Row],
    fixes: &[Option<&'static str>],
    can_fix: bool,
    pos: egui::Pos2,
) -> (Option<usize>, Option<usize>) {
    let frame = |events: Vec<egui::Event>| {
        let mut got = (None, None);
        let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
            ui.set_max_width(268.0 - 2.0 * crate::theme::metrics().space_m);
            got = findings_list(ui, rows, None, fixes, can_fix);
        });
        output.textures_delta.clear();
        got
    };
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(vec![]);
    frame(vec![egui::Event::PointerMoved(pos), button(true)]);
    frame(vec![egui::Event::PointerMoved(pos), button(false)])
}

/// The rectangles of a frame drawn at the default workbench width (268 pt) less the panel margins.
pub(super) fn rects_at_default_width(ctx: &egui::Context, fixes: &[Option<&'static str>]) -> Vec<RowRects> {
    let rows = two_rows();
    let mut rects = Vec::new();
    let width = 268.0 - 2.0 * crate::theme::metrics().space_m;
    let mut output = ctx.run_ui(Default::default(), |ui| {
        ui.set_max_width(width);
        rects = draw_rows(ui, &rows, None, fixes, true).1;
    });
    output.textures_delta.clear();
    rects
}

#[path = "check_panel_tests/row_layout.rs"]
mod row_layout;
#[path = "check_panel_tests/run_lifecycle.rs"]
mod run_lifecycle;
#[path = "check_panel_tests/selection_and_click.rs"]
mod selection_and_click;
