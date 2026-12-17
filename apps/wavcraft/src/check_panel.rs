//! Effects › Run Episode Check (K1): the scan runs on a worker thread, streamed from the
//! document's store (never the whole file in memory), with progress and Cancel. The detectors are
//! in `wavcraft_core::check`. The window drives a [`CheckRun`] the way it drives the Sample
//! Statistics scan in statspanel.rs.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::check::{self, Report};
use wavcraft_core::loudness::{self, Loudness};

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
struct RowLayout {
    kind: egui::Rect,
    time: egui::Rect,
    severity: egui::Rect,
    button: egui::Rect,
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
struct RowRects {
    row: egui::Rect,
    kind: egui::Rect,
    time: egui::Rect,
    severity: egui::Rect,
    columns: RowLayout,
    button: Option<egui::Rect>,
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

fn draw_rows(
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
    ui.strong("Ready to publish");
    for line in &summary.lines {
        ui.label(line);
    }
}

/// Progress is kept in thousandths.
const STEPS: u32 = 1000;

struct Job {
    result: Receiver<Result<Option<(Report, Loudness)>, String>>,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    state: Arc<DocState>,
}

/// A finished check, with the document step it scanned and its measured loudness.
pub struct Checked {
    pub state: Arc<DocState>,
    pub report: Report,
    pub loudness: Loudness,
}

/// The Episode Check run: at most one scan at a time, and the last report.
#[derive(Default)]
pub struct CheckRun {
    job: Option<Job>,
    checked: Option<Checked>,
    error: Option<String>,
    refresh: Option<Refresh>,
    /// The step the report's rows match after `CHECK fix` (K4.8); `None` means the scanned step.
    adopted: Option<Arc<DocState>>,
}

/// The summary's loudness re-measured on a worker for a step after the checked one (K5.3).
struct Refresh {
    state: Arc<DocState>,
    rx: Receiver<Loudness>,
    cancel: Arc<AtomicBool>,
    shown: Loudness,
}

impl CheckRun {
    /// Start a scan of the whole of `state` on a worker thread. A running scan is cancelled and
    /// the last report is dropped: the new run replaces it.
    pub fn start(&mut self, state: Arc<DocState>, ctx: &egui::Context) {
        self.cancel();
        self.checked = None;
        self.adopted = None;
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (s, p, c, ctx) = (state.clone(), progress.clone(), cancel.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("episode check".into()).spawn(move || {
            let mut report = |f: f64| {
                let step = (f.clamp(0.0, 1.0) * f64::from(STEPS)) as u32;
                // The passes report once per short window: repaint only when the bar would move.
                if p.swap(step, Ordering::Relaxed) != step {
                    ctx.request_repaint();
                }
            };
            let out = check::scan_doc(&s, &c, &mut report).map_err(|e| e.to_string()).and_then(|opt| match opt {
                None => Ok(None),
                Some(rep) => match loudness::measure(&s, 0..s.len_frames(), &c, &mut |_| {}) {
                    Ok(loud) => Ok(Some((rep, loud))),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted || c.load(Ordering::Relaxed) => Ok(None),
                    Err(e) => Err(e.to_string()),
                },
            });
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                self.error = None;
                self.job = Some(Job { result: rx, progress, cancel, state });
            }
            Err(e) => self.error = Some(format!("could not start Episode Check: {e}")),
        }
    }

    /// Stop the running scan, if any. Its result is never taken: the run keeps no report.
    pub fn cancel(&mut self) {
        if let Some(j) = self.job.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Drop any running scan and any finished report (when a document closes).
    pub fn forget(&mut self) {
        self.cancel();
        if let Some(r) = self.refresh.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
        self.checked = None;
        self.adopted = None;
        self.error = None;
    }

    /// True when a report exists whose rows no longer match `current` (history moved by anything
    /// but a fix from the list).
    pub fn is_stale(&self, current: Option<&Arc<DocState>>) -> bool {
        self.checked.as_ref().is_some_and(|c| current.is_none_or(|cur| !Arc::ptr_eq(cur, self.adopted.as_ref().unwrap_or(&c.state))))
    }

    /// After a fix: the list is `report` and its rows match `state`.
    pub fn adopt(&mut self, state: Arc<DocState>, report: Report) {
        if let Some(c) = self.checked.as_mut() {
            c.report = report;
            self.adopted = Some(state);
        }
    }

    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// How far the running scan is, 0 to 1 (0 when none runs).
    pub fn progress(&self) -> f32 {
        self.job
            .as_ref()
            .map_or_else(|| if self.checked.is_some() { 1.0 } else { 0.0 }, |j| j.progress.load(Ordering::Relaxed).min(STEPS) as f32 / STEPS as f32)
    }

    /// Take a finished scan's result (call every frame). True when a run ended this call.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        match job.result.try_recv() {
            Ok(Ok(Some((report, loudness)))) => {
                if let Some(j) = self.job.take() {
                    log::info!(target: "wavcraft", "episode check: {} findings{}", report.findings.len(), if report.truncated { " (truncated)" } else { "" });
                    self.checked = Some(Checked { state: j.state, report, loudness });
                }
            }
            Ok(Ok(None)) => self.job = None,
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("Episode Check: {e}"));
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("Episode Check: the scan stopped unexpectedly".to_string());
            }
        }
        true
    }

    /// The last finished check.
    pub fn checked(&self) -> Option<&Checked> {
        self.checked.as_ref()
    }

    /// The summary's loudness for `current` (K5.3: it refreshes after each fix): the check's own
    /// measurement on the step it scanned, otherwise one re-measured on a worker, the last value
    /// shown until it lands.
    pub fn summary_loudness(&mut self, current: &Arc<DocState>, ctx: &egui::Context) -> Option<Loudness> {
        let checked = self.checked.as_ref()?;
        if Arc::ptr_eq(current, &checked.state) {
            return Some(checked.loudness);
        }
        let last = self.refresh.as_ref().map_or(checked.loudness, |r| r.shown);
        if let Some(r) = self.refresh.as_mut().filter(|r| Arc::ptr_eq(&r.state, current)) {
            if let Ok(l) = r.rx.try_recv() {
                r.shown = l;
            }
            return Some(r.shown);
        }
        if let Some(old) = self.refresh.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (s, c, ctx) = (current.clone(), cancel.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("check-summary".into()).spawn(move || {
            if let Ok(l) = loudness::measure(&s, 0..s.len_frames(), &c, &mut |_| {}) {
                let _ = tx.send(l);
                ctx.request_repaint();
            }
        });
        self.refresh = Some(Refresh { state: current.clone(), rx, cancel, shown: last });
        Some(last)
    }

    /// The last finished check's report.
    pub fn report(&self) -> Option<&Report> {
        self.checked.as_ref().map(|c| &c.report)
    }

    /// Why the last run failed, if it did.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl Drop for CheckRun {
    /// A run dropped with the window or the document stops its worker instead of scanning on.
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use wavcraft_core::check::Kind;
    use wavcraft_core::doc::{Channel, Piece, SourceFormat};
    use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

    const RATE: u32 = 48_000;

    #[test]
    fn clicking_a_row_returns_its_index() {
        let ctx = egui::Context::default();
        let rows = vec![
            check::list::Row { kind: "Clipping", time: "0:03.000".to_string(), severity: "Error", range: 144_000..144_480 },
            check::list::Row { kind: "True peak", time: "0:09.000".to_string(), severity: "Error", range: 432_000..432_480 },
        ];
        let mut origin = egui::Pos2::ZERO;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            origin = ui.available_rect_before_wrap().min;
            findings_list(ui, &rows, Some(0), &[], false);
        });
        output.textures_delta.clear();
        let pos = egui::pos2(origin.x + 12.0, origin.y + 42.0);
        let mut clicked = None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
                ],
                ..Default::default()
            },
            |ui| clicked = findings_list(ui, &rows, Some(0), &[], false).0,
        );
        output.textures_delta.clear();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
                ],
                ..Default::default()
            },
            |ui| clicked = findings_list(ui, &rows, Some(0), &[], false).0,
        );
        output.textures_delta.clear();
        // Catches: clicking the second finding's row rectangle returns its list index.
        assert_eq!(clicked, Some(1));
    }

    fn two_rows() -> Vec<check::list::Row> {
        vec![
            check::list::Row { kind: "DC offset", time: "0:12.000".to_string(), severity: "Warning", range: 576_000..672_000 },
            check::list::Row { kind: "Clipping", time: "0:06.000".to_string(), severity: "Error", range: 288_000..288_480 },
        ]
    }

    /// Press and release at `pos` over `rows` (three frames); the result of the releasing frame.
    fn click_at(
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
    fn rects_at_default_width(ctx: &egui::Context, fixes: &[Option<&'static str>]) -> Vec<RowRects> {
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

    #[test]
    fn the_fix_button_clears_the_severity_text_and_every_row_is_as_tall() {
        let ctx = egui::Context::default();
        let with = rects_at_default_width(&ctx, &[Some("Remove DC offset"), None]);
        let m = crate::theme::metrics();
        // Catches: a button laid over the severity label or outside the row, or a row with a button
        // taller or shorter than one without (the old ui.put left the cursor 2 px short).
        let button = with[0].button.expect("row 0 has a Fix button");
        assert!(with[1].button.is_none());
        assert!(!button.intersects(with[0].severity), "{button:?} overlaps {:?}", with[0].severity);
        assert!(!with[0].time.intersects(with[0].severity), "time overlaps severity");
        assert!(with[0].row.contains_rect(button), "{button:?} leaves the row {:?}", with[0].row);
        assert!(with[0].severity.left() >= with[0].time.right(), "{:?} {:?}", with[0].time, with[0].severity);
        assert_eq!(with[0].row.height(), m.finding_row_height);
        assert_eq!(with[1].row.height(), with[0].row.height());
        let gap = with[1].row.top() - with[0].row.top();
        let without = rects_at_default_width(&ctx, &[None, None]);
        assert_eq!(gap, without[1].row.top() - without[0].row.top(), "the second row sits at the same place with and without a button");
        // The severity text is in the same column on rows with and without a Fix button.
        assert_eq!(with[0].severity.right(), with[1].severity.right());
    }

    /// How many finding kinds there are. Every kind gets its own index from [`kind_index`], so a
    /// new `Kind` is a compile error there until it is listed, and `all_kinds` is checked below.
    const KIND_COUNT: usize = 7;

    /// The index of `kind`, 0 to [`KIND_COUNT`] - 1: an exhaustive match, so a new `Kind` does not
    /// compile until it is given an index here.
    fn kind_index(kind: Kind) -> usize {
        match kind {
            Kind::LoudnessDrift => 0,
            Kind::DeadAir => 1,
            Kind::MainsHum => 2,
            Kind::Plosive => 3,
            Kind::DcOffset => 4,
            Kind::Clipping => 5,
            Kind::TruePeak => 6,
        }
    }

    /// Every kind, one per [`kind_index`]. A kind added to `kind_index` but left out of the array
    /// (or listed twice) fails the checks here instead of silently leaving the test short.
    fn all_kinds() -> Vec<Kind> {
        let kinds = [Kind::LoudnessDrift, Kind::DeadAir, Kind::MainsHum, Kind::Plosive, Kind::DcOffset, Kind::Clipping, Kind::TruePeak];
        assert_eq!(kinds.len(), KIND_COUNT, "all_kinds lists one kind per kind_index");
        let mut seen = [false; KIND_COUNT];
        for kind in kinds {
            let i = kind_index(kind);
            assert!(!seen[i], "all_kinds lists {kind:?} twice");
            seen[i] = true;
        }
        assert!(seen.iter().all(|s| *s), "all_kinds is missing a kind");
        kinds.to_vec()
    }

    #[test]
    fn no_kind_label_overlaps_another_column_at_the_default_width() {
        let ctx = egui::Context::default();
        let width = 268.0 - 2.0 * crate::theme::metrics().space_m;
        let height = crate::theme::metrics().finding_row_height;
        // Hours of audio (up to 1000 minutes) must not spill the time text into the gaps or the
        // severity column: the time column grows to the widest text and the kind column shrinks
        // (and ellipsises) instead.
        for time in ["0:12.000", "10:00.000", "100:00.000", "1000:00.000"] {
            let rows: Vec<check::list::Row> = all_kinds()
                .into_iter()
                .map(|kind| check::list::Row {
                    kind: check::list::kind_label(kind),
                    time: time.to_string(),
                    severity: check::list::severity_label(check::Severity::Warning),
                    range: 0..1,
                })
                .collect();
            let fixes = vec![Some("Fix"); rows.len()];
            let mut rects = Vec::new();
            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.set_max_width(width);
                rects = draw_rows(ui, &rows, None, &fixes, true).1;
            });
            output.textures_delta.clear();
            assert_eq!(rects.len(), rows.len());
            for (row, r) in rows.iter().zip(&rects) {
                let c = r.columns;
                let button = r.button.expect("every kind has a button here");
                let parts = [("kind", c.kind), ("time", c.time), ("severity", c.severity), ("button", button)];
                for (i, (an, a)) in parts.iter().enumerate() {
                    for (bn, b) in &parts[i + 1..] {
                        assert!(!a.intersects(*b), "{time} {}: {an} {a:?} overlaps {bn} {b:?}", row.kind);
                    }
                }
                // Catches: a label wider than its column (drawn text outside the column rectangle).
                for (name, text, column) in [("kind", r.kind, c.kind), ("time", r.time, c.time), ("severity", r.severity, c.severity)] {
                    assert!(
                        text.left() >= column.left() - 0.01 && text.right() <= column.right() + 0.01,
                        "{time} {}: {name} text {text:?} leaves {column:?}",
                        row.kind
                    );
                }
                assert!(r.row.contains_rect(button), "{time} {}", row.kind);
                assert_eq!(r.row.height(), height, "{time} {}", row.kind);
            }
            assert!(rects.iter().all(|r| r.row.height() == rects[0].row.height()));
        }
    }

    #[test]
    fn a_fix_click_reports_the_fix_and_a_row_click_reports_the_row() {
        let ctx = egui::Context::default();
        let rows = two_rows();
        let fixes = [Some("Remove DC offset"), None];
        let rects = rects_at_default_width(&ctx, &fixes);
        // Rects are at the origin of an unpositioned frame, the same one `click_at` draws in.
        let button = rects[0].button.expect("button").center();
        // Catches: a Fix click that is also reported as a row click, or not reported at all.
        assert_eq!(click_at(&ctx, &rows, &fixes, true, button), (None, Some(0)));
        // A click on the row's name selects the row, not the fix.
        let name = egui::pos2(rects[0].row.left() + 12.0, rects[0].row.center().y);
        assert_eq!(click_at(&ctx, &rows, &fixes, true, name), (Some(0), None));
        // A row with no fix has no button: its right end is a row click.
        let plain = egui::pos2(rects[1].row.right() - 20.0, rects[1].row.center().y);
        assert_eq!(click_at(&ctx, &rows, &fixes, true, plain), (Some(1), None));
        // With fixing off the button does nothing and is not a row click either.
        assert_eq!(click_at(&ctx, &rows, &fixes, false, button), (None, None));
    }

    /// The rectangles in a frame that are filled with `fill`, looking inside shape groups too.
    fn rects_filled(shapes: &[egui::epaint::ClippedShape], fill: egui::Color32) -> Vec<egui::Rect> {
        fn walk(shape: &egui::epaint::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
            match shape {
                egui::epaint::Shape::Rect(rect) if rect.fill == fill => out.push(rect.rect),
                egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, fill, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            walk(&clipped.shape, fill, &mut out);
        }
        out
    }

    #[test]
    fn the_current_row_is_highlighted_and_no_other() {
        let ctx = egui::Context::default();
        let rows = vec![
            check::list::Row { kind: "Clipping", time: "0:03.000".to_string(), severity: "Error", range: 144_000..144_480 },
            check::list::Row { kind: "True peak", time: "0:09.000".to_string(), severity: "Error", range: 432_000..432_480 },
        ];
        let mut origin = egui::Pos2::ZERO;
        let mut fill = egui::Color32::TRANSPARENT;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            origin = ui.available_rect_before_wrap().min;
            fill = ui.visuals().selection.bg_fill;
            findings_list(ui, &rows, Some(1), &[], false);
        });
        output.textures_delta.clear();
        let highlighted = rects_filled(&output.shapes, fill);
        // Catches: removing the highlight from findings_list paints no rectangle in the selection colour, so this fails.
        assert_eq!(highlighted.len(), 1, "exactly one row is highlighted");
        // The second row sits below the first (28 pt tall, plus the spacing between rows).
        assert!(highlighted[0].min.y >= origin.y + 28.0, "the highlight is on the second row, not the first");
        assert!((highlighted[0].height() - 28.0).abs() < 0.01, "a highlight covers one 28 pt row");

        let mut output = ctx.run_ui(Default::default(), |ui| {
            findings_list(ui, &rows, None, &[], false);
        });
        output.textures_delta.clear();
        // Catches: a highlight drawn with no current row (current == None) makes this fail.
        assert!(rects_filled(&output.shapes, fill).is_empty(), "no row is highlighted when current is None");
    }

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("wavcraft-check-panel-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `seconds` of a quiet stereo 220 Hz tone, with 20 ms of full scale on the left from 3.0 s.
    fn clipped_doc(dir: &TempDir, seconds: usize) -> Arc<DocState> {
        let n = seconds * RATE as usize;
        let tone: Vec<f32> = (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * 220.0 * i as f64 / f64::from(RATE)).sin()) as f32).collect();
        let mut left = tone.clone();
        left[144_000..144_960].fill(1.0);
        let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
        let channels = [left, tone]
            .iter()
            .map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap())))
            .collect();
        Arc::new(DocState::new(store, channels, RATE, SourceFormat::synthetic(RATE, 2)).unwrap())
    }

    fn wait(run: &mut CheckRun) {
        let until = Instant::now() + Duration::from_secs(120);
        while !run.poll() {
            assert!(Instant::now() < until, "the check did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_run_ends_with_the_report() {
        let dir = TempDir::new("report");
        let state = clipped_doc(&dir, 20);
        let mut run = CheckRun::default();
        run.start(state.clone(), &egui::Context::default());
        assert!(run.running());
        wait(&mut run);
        assert!(!run.running());
        assert_eq!(run.error(), None);
        let report = run.report().unwrap();
        let clips: Vec<_> = report.findings.iter().filter(|f| f.kind == Kind::Clipping).collect();
        assert_eq!(clips.len(), 1, "{clips:?}");
        assert_eq!((clips[0].start, clips[0].channel), (144_000, Some(0)));
        assert!(run.checked().is_some_and(|c| Arc::ptr_eq(&c.state, &state)));
        let checked = run.checked().unwrap();
        assert!(checked.loudness.integrated_lufs.is_finite());
        assert!(checked.loudness.true_peak_dbtp.is_finite());
    }

    #[test]
    fn the_summary_loudness_refreshes_after_an_edit() {
        let (dir, other) = (TempDir::new("refresh"), TempDir::new("refresh-edited"));
        let (state, quieter) = (clipped_doc(&dir, 10), clipped_doc(&other, 5));
        let (mut run, ctx) = (CheckRun::default(), egui::Context::default());
        run.start(state.clone(), &ctx);
        wait(&mut run);
        let checked = run.checked().unwrap().loudness;
        assert_eq!(run.summary_loudness(&state, &ctx), Some(checked));
        // Catches: a summary that keeps the checked step's loudness after the document moved on.
        let until = Instant::now() + Duration::from_secs(60);
        while run.summary_loudness(&quieter, &ctx) == Some(checked) {
            assert!(Instant::now() < until, "the summary never re-measured the new step");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_cancelled_run_keeps_no_report() {
        let dir = TempDir::new("cancel");
        let state = clipped_doc(&dir, 20);
        let mut run = CheckRun::default();
        run.start(state, &egui::Context::default());
        run.cancel();
        assert!(!run.running());
        assert_eq!(run.progress(), 0.0);
        // Whatever the worker had done by then, its result never becomes the report.
        std::thread::sleep(Duration::from_millis(200));
        assert!(!run.poll());
        assert!(run.report().is_none());
        assert_eq!(run.error(), None);
    }
}
