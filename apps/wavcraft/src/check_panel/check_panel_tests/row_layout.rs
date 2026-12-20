//! Column layout, overlap checks, and Fix-button click routing for the Episode Check panel.

use super::*;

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
