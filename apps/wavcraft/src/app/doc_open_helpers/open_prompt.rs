//! Answering the save-before-opening prompt.

use crate::app::*;

impl WaveApp {
    /// Answer the open prompt: `save` saves the current document first (then the files open),
    /// `discard` drops its edits, `cancel` drops the files. An error when no prompt is up.
    pub(in crate::app) fn answer_open_prompt(&mut self, answer: &str, ctx: &egui::Context) -> Result<(), String> {
        if !self.open_prompt {
            return Err("no open prompt is up".to_string());
        }
        // "Don't Save" closes the document, which would cancel an effect started under the prompt.
        if answer != "cancel"
            && let Some(why) = self.open_blocked()
        {
            return Err(why);
        }
        self.open_prompt = false;
        match answer {
            "save" => match self.save(ctx, false, None, false) {
                // A save is running: the files open when it has finished, unless it failed.
                Ok(()) if self.saving.is_some() => self.open_after_save = true,
                // The file dialog was cancelled (nothing was saved): the open is cancelled too.
                Ok(()) => self.open_queue.clear(),
                Err(e) => {
                    self.open_queue.clear();
                    return Err(e);
                }
            },
            // Drops the current document's edits (as Close does); the files open after it.
            "discard" => {
                if let Some(why) = self.close_blocked() {
                    self.open_queue.clear();
                    return Err(why);
                }
                self.remove_current();
            }
            "cancel" => self.open_queue.clear(),
            _ => {
                self.open_prompt = true;
                return Err("OPEN_ANSWER save|discard|cancel".to_string());
            }
        }
        Ok(())
    }
}
