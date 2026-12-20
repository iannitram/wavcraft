use std::time::SystemTime;

use super::{Choice, Recovery};

impl Recovery {
    /// Drop an offer that was recovered or discarded.
    pub fn remove(&mut self, index: usize) {
        if index < self.offers.len() {
            self.offers.remove(index);
        }
        self.confirming = None;
    }

    /// Drop a take that was recovered or discarded.
    pub fn remove_take(&mut self, index: usize) {
        if index < self.takes.len() {
            self.takes.remove(index);
        }
        self.confirming_take = None;
    }

    /// The recovery window, while there is anything to offer. What the owner chose, if anything.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Choice> {
        if self.dismissed || (self.offers.is_empty() && self.takes.is_empty()) {
            return None;
        }
        let mut choice = None;
        let mut later = false;
        egui::Window::new("Recover unsaved work").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(
            ctx,
            |ui| {
                ui.label("WavCraft ended without closing last time. This work was kept:");
                for (i, t) in self.takes.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Recover take {}, {}", t.title(), wavcraft_core::format_time(t.frames as usize, t.fmt.rate)));
                        if ui.button("Recover").clicked() {
                            choice = Some(Choice::RecoverTake(i));
                        }
                        if self.confirming_take == Some(i) {
                            ui.label("Delete this take for good?");
                            if ui.button("Delete for good").clicked() {
                                choice = Some(Choice::DiscardTake(i));
                            }
                            if ui.button("Keep").clicked() {
                                self.confirming_take = None;
                            }
                        } else if ui.button("Discard…").clicked() {
                            self.confirming_take = Some(i);
                        }
                    });
                }
                ui.add_space(crate::theme::metrics().space_6);
                for (i, o) in self.offers.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        match &o.info {
                            Ok(info) => {
                                let name = info.source_path.file_name().map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned());
                                ui.label(format!(
                                    "{name}: {} steps, {}, {}",
                                    info.labels.len().saturating_sub(1),
                                    wavcraft_core::format_time(info.frames as usize, info.sample_rate),
                                    ago(o.saved_at)
                                ));
                                if ui.button("Recover").clicked() {
                                    choice = Some(Choice::Recover(i));
                                }
                            }
                            Err(why) => {
                                ui.label(format!("Unreadable recovery data ({why}). It is kept, not deleted."));
                            }
                        }
                        if self.confirming == Some(i) {
                            if ui.button("Discard for good").clicked() {
                                choice = Some(Choice::Discard(i));
                            }
                            if ui.button("Keep").clicked() {
                                self.confirming = None;
                            }
                        } else if ui.button("Discard…").clicked() {
                            self.confirming = Some(i);
                        }
                    });
                }
                ui.add_space(crate::theme::metrics().space_6);
                if ui.button("Later").clicked() {
                    later = true;
                }
            },
        );
        self.dismissed |= later;
        choice
    }
}

/// "5 minutes ago" for a time the journal was written.
fn ago(t: Option<SystemTime>) -> String {
    let Some(secs) = t.and_then(|t| t.elapsed().ok()).map(|d| d.as_secs()) else { return "saved at an unknown time".to_string() };
    match secs {
        0..=59 => "saved moments ago".to_string(),
        60..=3599 => format!("saved {} min ago", secs / 60),
        3600..=86_399 => format!("saved {} h ago", secs / 3600),
        _ => format!("saved {} days ago", secs / 86_400),
    }
}
