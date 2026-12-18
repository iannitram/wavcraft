use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wavcraft_core::DocState;
use wavcraft_core::check::{self, Kind};
use wavcraft_core::doc::{Channel, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

use super::list::{RowRects, draw_rows};
use super::{CheckRun, findings_list};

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
