use wavcraft_core::check;
use wavcraft_core::i18n::tr;

/// Width of the column at the right edge that holds a row's Fix button (K4.8). Every row reserves
/// it, with or without a button, so the severity text sits in the same place on all rows.
const FIX_COLUMN_WIDTH: f32 = 36.0;

/// The floor of the time column's width ("0:12.000" at 14 pt is about 54 pt). The column grows
/// past this to fit the widest time text the panel is about to show, so a long `m:ss.mmm` (hours
/// of audio) cannot reach the severity column.
const TIME_COLUMN_WIDTH: f32 = 56.0;

/// Slack around the widest time text so it never touches the column's edge.
const TIME_COLUMN_PAD: f32 = 2.0;

/// Width of the severity column ("Warning" at 14 pt).
const SEVERITY_COLUMN_WIDTH: f32 = 54.0;

/// Space between the kind, time and severity columns.
const COLUMN_GAP: f32 = 4.0;

/// Where the parts of one findings row go, worked out from the row's rectangle alone. The columns
/// are fixed: the kind takes what is left, and a kind label too long for it is cut with an ellipsis
/// (so no label can reach the time), then time, severity and the Fix button, which never overlap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RowLayout {
    pub(super) kind: egui::Rect,
    pub(super) time: egui::Rect,
    pub(super) severity: egui::Rect,
    pub(super) button: egui::Rect,
}

fn row_layout(rect: egui::Rect, space: f32, time_width: f32) -> RowLayout {
    let (top, bottom) = (rect.top(), rect.bottom());
    let column = |left: f32, right: f32| egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right.max(left), bottom));
    let button =
        egui::Rect::from_min_max(egui::pos2(rect.right() - space - FIX_COLUMN_WIDTH, top + 2.0), egui::pos2(rect.right() - space, bottom - 2.0));
    let severity = column(button.left() - space - SEVERITY_COLUMN_WIDTH, button.left() - space);
    let time = column(severity.left() - COLUMN_GAP - time_width, severity.left() - COLUMN_GAP);
    let kind = column(rect.left() + space, time.left() - COLUMN_GAP);
    RowLayout { kind, time, severity, button }
}

/// The time column's width: wide enough for the widest `time` among `rows`, never below
/// [`TIME_COLUMN_WIDTH`]. The panel's other columns shrink (and the kind is ellipsised) instead of
/// the time text spilling into the gaps or the severity column.
fn time_column_width(ui: &egui::Ui, rows: &[check::list::Row]) -> f32 {
    let font = egui::FontId::proportional(crate::theme::metrics().text_14);
    let color = ui.visuals().text_color();
    let widest = rows.iter().map(|r| ui.painter().layout_no_wrap(r.time.clone(), font.clone(), color).size().x).fold(0.0_f32, f32::max);
    (widest + TIME_COLUMN_PAD).max(TIME_COLUMN_WIDTH)
}

/// Where a drawn row put its pieces (read by the tests).
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct RowRects {
    pub(super) row: egui::Rect,
    pub(super) kind: egui::Rect,
    pub(super) time: egui::Rect,
    pub(super) severity: egui::Rect,
    pub(super) columns: RowLayout,
    pub(super) button: Option<egui::Rect>,
}

/// `text` on one line, cut with an ellipsis to fit `width`.
fn fitted(ui: &egui::Ui, text: &str, font: egui::FontId, color: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    ui.painter().layout_job(job)
}

/// Draw one selectable row per finding, with a small Fix button on each row whose entry in `fixes`
/// is a label (K4.8); the button is disabled unless `can_fix`. Returns (clicked row, row whose Fix
/// was clicked).
pub fn findings_list(
    ui: &mut egui::Ui,
    rows: &[check::list::Row],
    current: Option<usize>,
    fixes: &[Option<&'static str>],
    can_fix: bool,
) -> (Option<usize>, Option<usize>) {
    draw_rows(ui, rows, current, fixes, can_fix).0
}

pub(super) fn draw_rows(
    ui: &mut egui::Ui,
    rows: &[check::list::Row],
    current: Option<usize>,
    fixes: &[Option<&'static str>],
    can_fix: bool,
) -> ((Option<usize>, Option<usize>), Vec<RowRects>) {
    let m = crate::theme::metrics();
    let time_width = time_column_width(ui, rows);
    let mut clicked = None;
    let mut fix_clicked = None;
    let mut rects = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        // The whole row is allocated here, so every row is as tall as `finding_row_height`.
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), m.finding_row_height), egui::Sense::click());
        if current == Some(index) {
            ui.painter().rect_filled(rect, 0.0, ui.visuals().selection.bg_fill);
        }
        let color = ui.visuals().text_color();
        let at = row_layout(rect, m.space_m, time_width);
        let center_y = rect.center().y;
        let font = egui::FontId::proportional(m.text_14);
        let kind_galley = fitted(ui, row.kind, font.clone(), color, at.kind.width());
        let kind_pos = egui::pos2(at.kind.left(), center_y - kind_galley.size().y / 2.0);
        let kind = egui::Rect::from_min_size(kind_pos, kind_galley.size());
        ui.painter().galley(kind_pos, kind_galley, color);
        let time_at = egui::pos2(at.time.center().x, center_y);
        let time = ui.painter().text(time_at, egui::Align2::CENTER_CENTER, &row.time, font.clone(), color);
        let severity_at = egui::pos2(at.severity.right(), center_y);
        let severity = ui.painter().text(severity_at, egui::Align2::RIGHT_CENTER, row.severity, font, color);
        let mut fix_hit = false;
        let mut button = None;
        if let Some(Some(label)) = fixes.get(index) {
            // A child Ui at the button's rectangle: it does not move the list's cursor.
            let mut child =
                ui.new_child(egui::UiBuilder::new().max_rect(at.button).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)));
            let fix = child.add_enabled(can_fix, egui::Button::new("Fix").small()).on_hover_text(*label);
            fix_hit = ui.rect_contains_pointer(at.button);
            if can_fix && fix.clicked() {
                fix_clicked = Some(index);
            }
            button = Some(at.button);
        }
        if response.clicked() && !fix_hit && fix_clicked != Some(index) {
            clicked = Some(index);
        }
        rects.push(RowRects { row: rect, kind, time, severity, columns: at, button });
    }
    ((clicked, fix_clicked), rects)
}

/// Draw the "Ready to publish" summary block at the bottom of the Findings panel (K5.3 + K5.4).
pub fn summary_box(ui: &mut egui::Ui, summary: &check::summary::Summary) {
    ui.separator();
    if summary.ready() {
        ui.strong(tr("check.ready"));
    } else {
        ui.label(egui::RichText::new(tr("check.not_ready")).strong().color(crate::theme::pal().caution));
    }
    for line in &summary.lines {
        ui.label(line);
    }
}
