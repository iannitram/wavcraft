//! The status bar and the rulers: a failed open says why, a job has a progress bar, marker
//! names are not printed over, and the amplitude ruler's centre marks do not collide.

use egui::{Rangef, Shape};

use super::ux_probe_tests::{Scratch, at, settle, texts, window, with_tone};
use super::*;

#[test]
fn a_failed_open_names_the_file_first_and_keeps_the_path_for_the_hover() {
    let scratch = Scratch::new("status-open");
    let mut app = window(&scratch);
    let ctx = app.ctx.clone();
    let missing = scratch.0.join("a-long-folder-name".repeat(8)).join("take.wav");
    app.open(missing.clone(), &ctx);
    while app.opening.is_some() {
        app.finish_opening();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    app.pump_open_queue(&ctx);
    let full = app.error.clone().expect("an error");
    assert!(full.starts_with(&missing.display().to_string()), "the whole error is kept: {full}");
    let drawn = texts(&settle(&mut app));
    assert!(drawn.iter().any(|(t, ..)| t.starts_with("take.wav: ")), "{drawn:?}");
    assert!(!drawn.iter().any(|(t, ..)| t == &full), "the path is for the hover");
}

#[test]
fn a_running_job_has_a_progress_bar() {
    let scratch = Scratch::new("status-job");
    let mut app = with_tone(&scratch);
    let bars = |shapes: &[egui::epaint::ClippedShape]| {
        let width = theme::metrics().progress_width;
        shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if (r.rect.width() - width).abs() < 0.5)).count()
    };
    let idle = bars(&settle(&mut app));
    let ctx = app.ctx.clone();
    app.start_test_job(60_000, &ctx).expect("a job");
    assert!(bars(&settle(&mut app)) > idle);
    if let Some(job) = &app.running {
        job.job.cancel();
    }
}

#[test]
fn a_marker_name_takes_the_tick_s_label_but_not_its_neighbours() {
    let scratch = Scratch::new("ruler-marker");
    let mut app = with_tone(&scratch);
    let before = texts(&settle(&mut app));
    let ruler = at(&before, "0:02.000");
    let ctx = app.ctx.clone();
    assert!(app.control_request("ACTION marker.add", &ctx).starts_with("OK"));
    assert!(app.control_request("MARKER move 0 96000", &ctx).starts_with("OK"));
    let after = texts(&settle(&mut app));
    assert!(after.iter().any(|(t, ..)| t == "Marker 01"), "the marker is drawn");
    assert!(!after.iter().any(|(t, r, _)| t == "0:02.000" && (r.left() - ruler.left()).abs() < 1.0), "left out: {after:?}");
    assert_eq!(at(&after, "0:03.000"), at(&before, "0:03.000"), "the next one stays");

    let spans = [Rangef::new(10.0, 60.0)];
    assert!(ruler_labels::meets(&spans, Rangef::new(50.0, 90.0)));
    assert!(!ruler_labels::meets(&spans, Rangef::new(60.0, 90.0)));
}

#[test]
fn amplitude_marks_that_would_print_over_each_other_are_left_out() {
    assert!(ruler_labels::amp_label_fits(0.0, 0.0, 10.0, true), "the centre's own");
    assert!(!ruler_labels::amp_label_fits(0.02, 4.0, 10.0, false), "8 points apart");
    assert!(ruler_labels::amp_label_fits(0.02, 6.0, 10.0, false));
    assert!(!ruler_labels::amp_label_fits(0.02, 6.0, 10.0, true), "over the centre's number");
    assert!(ruler_labels::amp_label_fits(0.5, 40.0, 10.0, true));
}

#[test]
fn the_amplitude_ruler_prints_no_number_over_another() {
    let ctx = egui::Context::default();
    for height in [60.0, 90.0, 140.0, 300.0, 700.0] {
        let lane = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(60.0, height));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            draw_amp_ruler(&ui.ctx().layer_painter(egui::LayerId::background()), lane, AmpScale::default(), AmpZoom::default());
        });
        out.textures_delta.clear();
        let drawn = texts(&out.shapes);
        assert!(!drawn.is_empty(), "{height}: no numbers");
        for (i, (a, ra, _)) in drawn.iter().enumerate() {
            for (b, rb, _) in drawn.iter().skip(i + 1) {
                let over = ra.intersect(*rb);
                // A text box is 2 points taller than its 10 point digits.
                assert!(over.width() <= 0.0 || over.height() <= 2.0, "{height}: {a:?} {ra:?} over {b:?} {rb:?}");
            }
        }
    }
}

fn fills(shape: &Shape, out: &mut Vec<Color32>) {
    match shape {
        Shape::Rect(r) => out.push(r.fill),
        Shape::Vec(v) => v.iter().for_each(|s| fills(s, out)),
        _ => {}
    }
}

#[test]
fn channel_tags_are_darkened_on_the_light_ground() {
    let scratch = Scratch::new("status-wave");
    let mut app = with_tone(&scratch);
    app.settings.theme = settings::Theme::Light;
    let mut drawn = Vec::new();
    settle(&mut app).iter().for_each(|s| fills(&s.shape, &mut drawn));
    assert_eq!(theme::active_set(), theme::ThemeSet::Light);
    let core = wavcraft_core::channel_color(0);
    let [r, g, b] = theme::wave_on(theme::pal().background, core);
    assert!(drawn.contains(&Color32::from_rgb(r, g, b)), "the darkened colour is used");
    assert!(!drawn.contains(&Color32::from_rgb(core[0], core[1], core[2])), "not the core's own");
}

#[test]
fn the_empty_editor_s_hint_reads_on_the_classic_canvas() {
    let scratch = Scratch::new("status-empty");
    let mut app = window(&scratch);
    app.settings.theme = settings::Theme::Classic;
    let drawn = texts(&settle(&mut app));
    assert_eq!(theme::active_set(), theme::ThemeSet::Classic);
    let hint = drawn.iter().find(|(t, ..)| t.starts_with("Open or drop an audio file here,")).expect("the hint");
    let ratio = theme::contrast_ratio(hint.2, theme::pal().background);
    assert!(ratio >= 4.5, "{ratio:.2}:1");
}
