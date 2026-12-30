//! Append picker, video attachment/sync, and playhead seconds helper.

use crate::app::*;

impl WaveApp {
    /// File › Open Append › To Current… / To New…
    pub(in crate::app) fn pick_append(&mut self, to_new: bool, ctx: &egui::Context) {
        if let Some(paths) = Self::audio_dialog().pick_files()
            && let Err(e) = self.start_append(to_new, paths, ctx)
        {
            self.error = Some(e);
        }
    }

    /// File › Session Folder…: pick a folder, check it, use it from the next open and save it.
    /// Show the movie at `path` in the Video panel (a Video track's clip, f129): attached again
    /// only when it is not the one already shown.
    pub(in crate::app) fn sync_session_video(&mut self, path: &str, ctx: &egui::Context) {
        if self.video.as_ref().is_none_or(|v| v.path != Path::new(path)) {
            self.video = Some(VideoPanel::attach(PathBuf::from(path), ctx));
        }
        self.show_video = true;
    }

    /// Associate a video file with the open document (Video › Attach Video File…).
    pub(in crate::app) fn attach_video(&mut self, path: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("open a file first: the video goes with the open document".to_string());
        }
        self.drop_video();
        self.video = Some(VideoPanel::attach(path, ctx));
        self.show_video = true;
        Ok(())
    }

    /// Detach the currently attached video.
    pub(in crate::app) fn drop_video(&mut self) {
        self.video_waiters.fail_all("ERR video detached");
        self.video = None;
    }

    /// Show a file picker for attaching a video.
    pub(in crate::app) fn pick_video(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Video", &["mov", "mp4", "m4v"]).pick_file()
            && let Err(e) = self.attach_video(path, ctx)
        {
            self.error = Some(e);
        }
    }

    /// Where the playhead is (or the cursor when stopped), in seconds.
    pub(in crate::app) fn playhead_secs(&self) -> Option<f64> {
        let rate = self.editor.as_ref()?.history.current().sample_rate();
        let frame = if self.playhead_live() { self.player.position() } else { self.selection.start() };
        (rate > 0).then(|| frame as f64 / f64::from(rate))
    }
}
