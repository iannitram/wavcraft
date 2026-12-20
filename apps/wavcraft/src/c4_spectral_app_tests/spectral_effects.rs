//! Spectral marquee/lasso effect routing and Effects Rack panel tests.

use super::*;

/// In-place radix-2 Cooley-Tukey FFT.
fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f64::consts::TAU / len as f64;
        let (wlen_r, wlen_i) = (ang.cos(), ang.sin());
        let half = len / 2;
        for i in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0, 0.0);
            for k in 0..half {
                let (ur, ui) = (re[i + k], im[i + k]);
                let (vr, vi) = (re[i + k + half] * wr - im[i + k + half] * wi, re[i + k + half] * wi + im[i + k + half] * wr);
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + half] = ur - vr;
                im[i + k + half] = ui - vi;
                let nwr = wr * wlen_r - wi * wlen_i;
                wi = wr * wlen_i + wi * wlen_r;
                wr = nwr;
            }
        }
        len <<= 1;
    }
}

/// Compute summed Hann-windowed FFT power within `[lo_hz, hi_hz]` across the middle region.
fn band_power(sig: &[f32], lo_hz: f32, hi_hz: f32) -> f64 {
    const N: usize = 4096;
    let win: Vec<f64> = (0..N).map(|i| 0.5 * (1.0 - (std::f64::consts::TAU * i as f64 / N as f64).cos())).collect();
    let mut re = vec![0.0f64; N];
    let mut im = vec![0.0f64; N];
    let mut sum = 0.0f64;
    for s in (105_600..134_400).step_by(N) {
        for i in 0..N {
            re[i] = f64::from(sig[s + i]) * win[i];
            im[i] = 0.0;
        }
        fft_radix2(&mut re, &mut im);
        for b in 0..=N / 2 {
            let hz = b as f32 * RATE as f32 / N as f32;
            if (lo_hz..=hi_hz).contains(&hz) {
                sum += re[b] * re[b] + im[b] * im[b];
            }
        }
    }
    sum
}

#[test]
fn c4_4_marquee_routes_effect_verb_and_dialog_through_band() {
    let scratch = Scratch::new("c4-4-marquee");
    let mut app = a_window(&scratch);
    let before = tone_in_pink();
    load_tone(&mut app, before.clone());

    assert_eq!(ask(&mut app, "GESTURE marquee 96000 144000 900 1100"), "OK selection=96000-144000 band=900-1100");
    let reply = ask(&mut app, "EFFECT amplify left_db=-20");
    assert!(reply.starts_with("OK ") && reply.contains("changed=1"), "{reply}");

    let after = read_all(&app);
    let drop_1k = 10.0 * (band_power(&after, 900.0, 1100.0) / band_power(&before, 900.0, 1100.0)).log10();
    let delta_hi = 10.0 * (band_power(&after, 2000.0, 8000.0) / band_power(&before, 2000.0, 8000.0)).log10();
    assert!((drop_1k + 20.0).abs() <= 1.0, "1 kHz changed {drop_1k} dB");
    assert!(delta_hi.abs() <= 0.5, "2-8 kHz noise changed {delta_hi} dB");
    assert!(after[..91_200].iter().zip(&before[..91_200]).all(|(a, b)| a.to_bits() == b.to_bits()));

    // Undo and confirm EFFECT_DIALOG OK also routes through the live band.
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK "));
    assert_eq!(ask(&mut app, "GESTURE marquee 96000 144000 900 1100"), "OK selection=96000-144000 band=900-1100");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-20"), "OK");
    let ok = ask(&mut app, "EFFECT_DIALOG OK");
    assert!(ok.starts_with("OK ") && ok.contains("changed=1"), "{ok}");
    let after_dlg = read_all(&app);
    let dlg_drop_1k = 10.0 * (band_power(&after_dlg, 900.0, 1100.0) / band_power(&before, 900.0, 1100.0)).log10();
    let dlg_delta_hi = 10.0 * (band_power(&after_dlg, 2000.0, 8000.0) / band_power(&before, 2000.0, 8000.0)).log10();
    assert!((dlg_drop_1k + 20.0).abs() <= 1.0, "dialog 1 kHz changed {dlg_drop_1k} dB");
    assert!(dlg_delta_hi.abs() <= 0.5, "dialog 2-8 kHz noise changed {dlg_delta_hi} dB");
}

#[test]
fn c4_7_gesture_lasso_sets_extent_and_routes_effect_through_lasso_mask() {
    let scratch = Scratch::new("c4-7-lasso");
    let mut app = a_window(&scratch);
    let before = tone_in_pink();
    load_tone(&mut app, before.clone());

    assert!(ask(&mut app, "GESTURE lasso 96000,900 144000,900").starts_with("ERR"), "fewer than 3 points refused");
    let ans = ask(&mut app, "GESTURE lasso 96000,900 144000,900 144000,1100 96000,1100");
    assert_eq!(ans, "OK selection=96000-144000 band=lasso:900-1100 points=4");
    assert_eq!(app.tool, Tool::Lasso);
    assert!(app.live_lasso().is_some());
    assert!(app.live_band().is_none());

    let reply = ask(&mut app, "EFFECT amplify left_db=-20");
    assert!(reply.starts_with("OK ") && reply.contains("changed=1"), "{reply}");

    let after = read_all(&app);
    let drop_1k = 10.0 * (band_power(&after, 900.0, 1100.0) / band_power(&before, 900.0, 1100.0)).log10();
    let delta_hi = 10.0 * (band_power(&after, 2000.0, 8000.0) / band_power(&before, 2000.0, 8000.0)).log10();
    assert!((drop_1k + 20.0).abs() <= 1.0, "lasso 1 kHz changed {drop_1k} dB");
    assert!(delta_hi.abs() <= 0.5, "lasso 2-8 kHz noise changed {delta_hi} dB");
    assert!(after[..91_200].iter().zip(&before[..91_200]).all(|(a, b)| a.to_bits() == b.to_bits()));

    // A plain selection change drops the lasso, just as it drops a marquee band.
    assert!(ask(&mut app, "SELECT 0 1000").starts_with("OK "));
    assert!(app.live_lasso().is_none());
    assert_eq!(app.band_text(), "none");
}

#[test]
fn i1_3_panels_lists_rack_first_on_right_and_closes_it() {
    let scratch = Scratch::new("i1-3-rack");
    let mut app = a_window(&scratch);
    let before = ask(&mut app, "PANELS");
    assert!(before.starts_with("OK "), "{before}");
    assert!(before.split_whitespace().any(|t| t == "rack=1"), "expected rack=1 in {before}");
    assert!(
        before.split_whitespace().any(|t| t.starts_with("zone.right=rack,") || t == "zone.right=rack"),
        "expected rack first in zone.right: {before}"
    );

    let closed = ask(&mut app, "PANEL close rack");
    assert!(closed.starts_with("OK "), "{closed}");
    assert!(closed.split_whitespace().any(|t| t == "rack=0"), "expected rack=0 after close: {closed}");
    let after = ask(&mut app, "PANELS");
    assert!(after.split_whitespace().any(|t| t == "rack=0"), "expected rack=0 in PANELS: {after}");
}
