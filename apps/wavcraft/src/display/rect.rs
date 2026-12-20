//! Physical pixel rectangles, text serialization, and monitor clamping.

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// How much of a window must lie on one monitor to count as on screen (enough to see and grab
/// the title bar).
const MIN_VISIBLE_W: i64 = 120;
const MIN_VISIBLE_H: i64 = 48;

impl PxRect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> PxRect {
        PxRect { x, y, w, h }
    }

    /// Width and height of the overlap with `o` (0 where they do not touch).
    fn overlap(&self, o: &PxRect) -> (i64, i64) {
        let w = (i64::from(self.x) + i64::from(self.w)).min(i64::from(o.x) + i64::from(o.w)) - i64::from(self.x).max(i64::from(o.x));
        let h = (i64::from(self.y) + i64::from(self.h)).min(i64::from(o.y) + i64::from(o.h)) - i64::from(self.y).max(i64::from(o.y));
        (w.max(0), h.max(0))
    }

    /// `x,y,w,h`
    pub fn to_text(self) -> String {
        format!("{},{},{},{}", self.x, self.y, self.w, self.h)
    }

    /// Parse `x,y,w,h` (what [`to_text`](Self::to_text) writes). A size at or below 0, or one
    /// beyond any real screen, is refused.
    pub fn parse(text: &str) -> Option<PxRect> {
        let mut it = text.trim().split(',').map(|p| p.trim().parse::<i32>());
        let (x, y, w, h) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
        if it.next().is_some() || !(1..=100_000).contains(&w) || !(1..=100_000).contains(&h) {
            return None;
        }
        Some(PxRect { x, y, w, h })
    }
}

/// Is enough of `win` on some monitor to be seen and grabbed?
pub fn is_on_screen(win: &PxRect, monitors: &[PxRect]) -> bool {
    monitors.iter().any(|m| {
        let (w, h) = win.overlap(m);
        w >= MIN_VISIBLE_W.min(i64::from(win.w)) && h >= MIN_VISIBLE_H.min(i64::from(win.h))
    })
}

/// `win` as it is when it is on a monitor already; otherwise (the monitor it was on is gone)
/// the same window centred on `monitors[primary]`, made smaller if it does not fit there.
/// With no monitors listed there is nothing to clamp to and `win` comes back unchanged.
pub fn clamp_to_monitors(win: PxRect, monitors: &[PxRect], primary: usize) -> PxRect {
    if monitors.is_empty() || is_on_screen(&win, monitors) {
        return win;
    }
    let p = monitors.get(primary).copied().unwrap_or(monitors[0]);
    let (w, h) = (win.w.min(p.w).max(1), win.h.min(p.h).max(1));
    PxRect { x: p.x + (p.w - w) / 2, y: p.y + (p.h - h) / 2, w, h }
}
