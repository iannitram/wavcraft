//! Integration tests for [`stats::scan_with`] and compatibility with [`stats::scan`].

use super::*;

/// Temporary directory removed automatically when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-rms-settings-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds a document in `dir` chunked by `block` frames per piece.
fn doc(dir: &TempDir, data: &[Vec<f32>], block: usize) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(block).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Left alternates 0.75 / 0.25 (mean 0.5), right is a constant 0.5, 200_000 frames each.
fn kit() -> Vec<Vec<f32>> {
    let n = 200_000;
    let l: Vec<f32> = (0..n).map(|i| if i % 2 == 0 { 0.75 } else { 0.25 }).collect();
    vec![l, vec![0.5f32; n]]
}

#[test]
fn scan_with_the_default_settings_equals_scan() {
    let dir = TempDir::new("default");
    let d = doc(&dir, &kit(), 10_007);
    let old = stats::scan(&d, 0..d.len_frames(), 50, &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap();
    let new = stats::scan_with(&d, 0..d.len_frames(), &RmsSettings::default(), &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap();
    assert_eq!(old, new);
    assert_eq!(new.window_frames, 2400);
    assert!(close(new.channels[0].rms_total, 0.5590169943749475));
    assert!(close(new.channels[1].rms_total, 0.5));
}

#[test]
fn scan_with_threads_the_window_and_the_dc_option_into_the_scan() {
    let dir = TempDir::new("dc");
    let d = doc(&dir, &kit(), 4096);
    let settings = RmsSettings { window_ms: 25, account_for_dc: true, reference: RmsReference::Sine };
    let st = stats::scan_with(&d, 0..d.len_frames(), &settings, &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap();
    assert_eq!(st.window_frames, 1200, "25 ms at 48 kHz");
    let (l, r) = (&st.channels[0], &st.channels[1]);
    assert_eq!(l.windows, 166, "200_000 / 1200, the part-window is ignored");
    for v in [l.rms_min, l.rms_max, l.rms_avg, l.rms_total] {
        assert!(close(v, 0.25), "{v}");
    }
    assert_eq!(l.dc_offset, 0.5);
    for v in [r.rms_min, r.rms_max, r.rms_avg, r.rms_total] {
        assert_eq!(v, 0.0, "a constant is all DC");
    }
    // The same window without the option keeps the plain RMS.
    let plain = RmsSettings { account_for_dc: false, ..settings };
    let st = stats::scan_with(&d, 0..d.len_frames(), &plain, &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap();
    assert_eq!(st.window_frames, 1200);
    assert!(close(st.channels[0].rms_total, 0.5590169943749475));
    assert!(close(st.channels[1].rms_max, 0.5));
}

#[test]
fn scan_with_cancels_like_scan() {
    let dir = TempDir::new("cancel");
    let d = doc(&dir, &kit(), 4096);
    let out = stats::scan_with(&d, 0..d.len_frames(), &RmsSettings::default(), &mut |_| {}, &AtomicBool::new(true)).unwrap();
    assert!(out.is_none());
}

#[test]
fn scan_still_takes_its_own_window_and_leaves_the_mean_in() {
    let dir = TempDir::new("scanwin");
    let d = doc(&dir, &kit(), 4096);
    let st = stats::scan(&d, 0..d.len_frames(), 25, &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap();
    assert_eq!(st.window_frames, 1200);
    assert!(close(st.channels[0].rms_total, 0.5590169943749475), "scan keeps the DC in");
    let same =
        stats::scan_with(&d, 0..d.len_frames(), &RmsSettings { window_ms: 25, ..RmsSettings::default() }, &mut |_| {}, &AtomicBool::new(false))
            .unwrap()
            .unwrap();
    assert_eq!(st, same);
}
