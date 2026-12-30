//! Context-menu hit testing, spectral selection state, band formatting, and gestures.

use crate::app::*;

impl WaveApp {
    /// Right-click in the waveform (the Select tool, menu setting off): the edge nearest `frame`
    /// moves there (Audition's default), so the selection grows or shrinks to the click. Returns
    /// whether the selection moved.
    pub(in crate::app) fn right_click_at(&mut self, frame: usize, total: usize) -> bool {
        if self.settings.right_click_menu || !self.tool.selects_time() {
            return false;
        }
        self.selection = self.selection.extend_nearest_to(frame, total);
        true
    }

    /// The band, while the time range it was made on is still the selection.
    pub(in crate::app) fn live_band(&self) -> Option<Band> {
        self.band.filter(|(_, at)| *at == self.selection).map(|(band, _)| band)
    }

    /// The Lasso outline, while its time extent is still the selection (C4.7).
    pub(in crate::app) fn live_lasso(&self) -> Option<&LassoSelection> {
        self.lasso.as_ref().filter(|(_, at)| *at == self.selection).map(|(lasso, _)| lasso)
    }

    /// The spectral selection now: the time selection with the band, if there is a live one.
    pub(in crate::app) fn spectral(&self) -> Option<SpectralSelection> {
        let rate = self.doc.as_ref()?.sample_rate();
        self.live_band().map(|band| SpectralSelection { time: self.selection, band, rate })
    }

    /// Set the band on the current time range, or clear it.
    pub(in crate::app) fn set_band(&mut self, band: Option<Band>) {
        if band.is_some() {
            self.lasso = None;
        }
        self.band = band.map(|b| (b, self.selection));
    }

    /// Set the Lasso outline on the current time selection, or clear it (C4.7).
    pub(in crate::app) fn set_lasso(&mut self, lasso: Option<LassoSelection>) {
        if lasso.is_some() {
            self.band = None;
        }
        self.lasso = lasso.map(|l| (l, self.selection));
    }

    /// `lo-hi` in Hz, `lasso:<lo>-<hi>`, or `none`, for STATE and the control channel.
    pub(in crate::app) fn band_text(&self) -> String {
        if let Some(b) = self.live_band() {
            return b.to_string();
        }
        if let Some(l) = self.live_lasso()
            && let Some((lo, hi)) = l.freq_bounds()
        {
            return format!("lasso:{}-{}", lo.round() as u32, hi.round() as u32);
        }
        "none".to_string()
    }

    /// The control channel's pointer gestures without a pointer: `marquee <frame0> <frame1> <hz0>
    /// <hz1>`, `marquee_move <dframes> <dhz>`, `lasso <f0>,<h0> <f1>,<h1> <f2>,<h2> [...]` and
    /// `right_click <frame>`. `None` for any other gesture.
    pub(in crate::app) fn pointer_gesture(&mut self, rest: &str) -> Option<String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let (total, rate) = self.doc.as_ref().map_or((0, 0), |d| (d.frames(), d.sample_rate()));
        let nyquist = rate as f32 / 2.0;
        let answer = |s: &Self| format!("OK selection={}-{} band={}", s.selection.start(), s.selection.end(), s.band_text());
        match words.as_slice() {
            ["marquee", f0, f1, h0, h1] => {
                let usage = "ERR GESTURE marquee <frame0> <frame1> <hz0> <hz1>".to_string();
                if self.editor.is_none() {
                    return Some("ERR no file is open".to_string());
                }
                let (Ok(f0), Ok(f1), Ok(h0), Ok(h1)) = (f0.parse::<usize>(), f1.parse::<usize>(), h0.parse::<f32>(), h1.parse::<f32>()) else {
                    return Some(usage);
                };
                if !h0.is_finite() || !h1.is_finite() {
                    return Some(usage);
                }
                self.tool = Tool::Marquee;
                self.selection = Selection { anchor: f0.min(total), head: f1.min(total) };
                let band = Band { feather_hz: self.feather_hz, feather_ms: self.feather_ms, ..Band::new(h0, h1, nyquist) };
                self.set_band(Some(band));
                Some(answer(self))
            }
            ["marquee_move", df, dh] => {
                let (Ok(df), Ok(dh)) = (df.parse::<i64>(), dh.parse::<f32>()) else {
                    return Some("ERR GESTURE marquee_move <dframes> <dhz>".to_string());
                };
                let Some(spectral) = self.spectral() else {
                    return Some("ERR no spectral selection to move".to_string());
                };
                let moved = spectral.moved(df, dh, total, nyquist);
                self.selection = moved.time;
                self.set_band(Some(moved.band));
                Some(answer(self))
            }
            ["lasso", rest @ ..] => {
                let usage = "ERR GESTURE lasso <frame0>,<hz0> <frame1>,<hz1> <frame2>,<hz2> [...]".to_string();
                if self.editor.is_none() {
                    return Some("ERR no file is open".to_string());
                }
                let Some(points) = parse_lasso_points(rest, total) else {
                    return Some(usage);
                };
                let lasso = LassoSelection::new(&points, nyquist, self.feather_hz, self.feather_ms, rate);
                let Some(extent) = lasso.time_range() else {
                    return Some(usage);
                };
                self.tool = Tool::Lasso;
                self.selection = extent;
                let count = lasso.points.len();
                self.set_lasso(Some(lasso));
                Some(format!("{} points={count}", answer(self)))
            }
            ["right_click", frame] => {
                let Ok(frame) = frame.parse::<usize>() else {
                    return Some("ERR GESTURE right_click <frame>".to_string());
                };
                if self.editor.is_none() {
                    return Some("ERR no file is open".to_string());
                }
                let moved = self.right_click_at(frame, total);
                Some(format!("{} moved={}", answer(self), u8::from(moved)))
            }
            ["marquee" | "marquee_move" | "right_click", ..] => {
                Some("ERR GESTURE right_click <frame> | marquee <frame0> <frame1> <hz0> <hz1> | marquee_move <dframes> <dhz> | lasso <f0>,<h0> <f1>,<h1> <f2>,<h2> [...]".to_string())
            }
            _ => None,
        }
    }
}
