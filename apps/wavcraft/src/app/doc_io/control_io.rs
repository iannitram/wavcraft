//! Control-channel handlers for save options, export presets, and transcript confirmation.

use crate::app::*;

impl WaveApp {
    /// `SAVEOPTS estimate|set <fmt> <bits> [aiff=<kind>]` and `SAVEOPTS show` (control channel).
    pub(in crate::app) fn control_saveopts(&mut self, ctx: &egui::Context, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        let verb = words.next().unwrap_or("");
        if verb == "show" {
            return format!("OK {}", self.export_choice.describe());
        }
        let (Some(f), Some(t)) = (words.next(), words.next()) else {
            return "ERR SAVEOPTS estimate|set <wav|aiff|flac> <16|24|32|float> [aiff=aiff|aifc|sowt]".to_string();
        };
        let (Some(format), Some(ty)) = (SaveFormat::parse(f), SampleType::parse(t)) else {
            return format!("ERR no format or sample type {f} {t}: wav|aiff|flac, 16|24|32|float");
        };
        let mut aiff = self.export_choice.aiff;
        let mut tail: Vec<&str> = words.collect();
        let words_last = if verb == "dialog" { tail.pop() } else { None };
        for w in tail {
            match w.strip_prefix("aiff=").and_then(AiffKind::parse) {
                Some(k) => aiff = k,
                None => return format!("ERR aiff=<aiff|aifc|sowt>, not {w}"),
            }
        }
        let choice = ExportChoice { format, ty, aiff };
        match verb {
            "set" if !format.accepts(ty) => format!("ERR {} cannot hold {} samples", format.name(), ty.describe()),
            "set" => {
                self.export_choice = choice;
                self.apply_export_choice();
                format!("OK {}", choice.describe())
            }
            // `SAVEOPTS dialog <fmt> <bits> [aiff=] cancel|<path>`: the Save As button with this
            // choice, the file dialog answered with the path or cancelled. Changes no saved option.
            "dialog" => {
                let Some(answer) = words_last else { return "ERR SAVEOPTS dialog <fmt> <bits> cancel|<path>".to_string() };
                self.export_choice = choice.fitted();
                self.scripted_pick = Some((answer != "cancel").then(|| PathBuf::from(answer)));
                let r = self.export_go(ctx);
                self.scripted_pick = None;
                match r {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                }
            }
            "estimate" => {
                let Some(editor) = &self.editor else { return "ERR no file is open".to_string() };
                let estimate = if format == SaveFormat::Mp3 {
                    estimate_mp3_size(editor.history.current(), Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono })
                } else {
                    estimate_size(editor.history.current(), format, ty, aiff)
                };
                match estimate {
                    Ok(e) => format!("OK bytes={} exact={}", e.bytes, u8::from(e.exact)),
                    Err(e) => format!("ERR {e}"),
                }
            }
            _ => "ERR SAVEOPTS estimate|set|show".to_string(),
        }
    }

    /// `EXPORTPRESET save|load|delete <name>` and `EXPORTPRESET list` (control channel).
    pub(in crate::app) fn control_export_preset(&mut self, rest: &str) -> String {
        let (verb, name) = rest.split_once(' ').unwrap_or((rest, ""));
        match verb {
            "list" => format!("OK {}", self.export_presets.presets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join("|")),
            "save" => match self.export_presets.set(name, self.export_choice).and_then(|()| self.store_presets()) {
                Ok(()) => format!("OK {}", self.export_choice.describe()),
                Err(e) => format!("ERR {e}"),
            },
            "load" => match self.export_presets.get(name) {
                Some(c) => {
                    self.export_choice = c;
                    self.apply_export_choice();
                    self.export_preset_name = name.trim().to_string();
                    format!("OK {}", c.describe())
                }
                None => format!("ERR no export preset named {:?}", name.trim()),
            },
            "delete" => {
                if !self.export_presets.remove(name) {
                    return format!("ERR no export preset named {:?}", name.trim());
                }
                match self.store_presets() {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                }
            }
            _ => "ERR EXPORTPRESET save|load|delete <name>, or list".to_string(),
        }
    }

    /// Ask before downloading the Whisper speech model (~140 MB) on first Transcribe (L1.13).
    pub(in crate::app) fn transcript_confirm_window(&mut self, ctx: &egui::Context) {
        if self.transcript_confirm != Some(true) {
            return;
        }
        let mut choice = None;
        let cancelled = Dialog::new("Download Speech Model").cancelable(ctx, |ui| {
            ui.label("Transcription needs the Whisper base speech model (~140 MB), downloaded once from Hugging Face.");
            choice = Buttons::default().confirm(tr("button.download_transcribe")).cancel(tr("button.cancel")).answer(ui);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                self.transcript_confirm = Some(false);
                if let Some(editor) = self.editor.as_ref() {
                    self.transcript_run.start_with_download(editor.history.current().clone(), self.doc_id, editor.history.current_id(), ctx);
                }
            }
            Some(false) => {
                self.transcript_confirm = Some(false);
            }
            None => {}
        }
    }
}
