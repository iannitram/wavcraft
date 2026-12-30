//! Opening, closing, and resetting the Preferences dialog.

use crate::app::*;

impl WaveApp {
    /// Put every preference back to its default: the preference files are moved aside as
    /// `.reset-N` (see `reset_preference_files`), then the app reloads from them. The one reset for
    /// Preferences > Reset All, Shift at launch, File > Restore Preference Defaults and `PREF reset`.
    pub(in crate::app) fn reset_preferences(&mut self) -> Result<String, String> {
        let msg = match self.settings_path.as_deref().and_then(Path::parent) {
            Some(dir) => reset_preference_files(dir)?,
            None => "Preferences reset to their defaults".to_string(),
        };
        self.error = None;
        self.reload_settings();
        self.notice = Some(msg.clone());
        Ok(msg)
    }

    /// Edit › Preferences › `page`: the dialog opens on that page. Changes show at once; Cancel
    /// puts back the settings as they were when it opened, OK keeps them (Audition's behaviour).
    pub(in crate::app) fn open_preferences_at(&mut self, page: PrefPage) {
        self.devices_rx = Some(crate::player::list_devices_in_background(self.settings.audio_host.clone()));
        if self.prefs.is_none() {
            self.prefs_snapshot = Some(self.settings.to_text());
        }
        self.prefs = Some(page);
        self.prefs_usage = None;
        self.prefs_confirm_cleanup = false;
    }

    /// Edit › Preferences (Ctrl+,): the General page.
    pub(in crate::app) fn open_preferences(&mut self) {
        self.open_preferences_at(PrefPage::General);
    }

    /// Close Preferences; `keep` false (Cancel, Escape, the close box) puts the settings back.
    pub(in crate::app) fn close_preferences(&mut self, keep: bool) {
        self.prefs = None;
        self.prefs_usage = None;
        self.prefs_confirm_cleanup = false;
        let Some(before) = self.prefs_snapshot.take() else { return };
        if keep || before == self.settings.to_text() {
            return;
        }
        self.settings = Settings::parse(&before);
        if let Err(e) = self.save_settings() {
            self.error = Some(e);
        }
        // The look (theme, accent, brightness) follows on the next frame by itself.
        self.reload_settings();
    }
}
