//! Control-channel request dispatcher split across cohesive domain submodules.

mod group_01_transcript;
mod group_02_check;
mod group_03_face;
mod group_04_state;
mod group_05_osclip;
mod group_06_hover;
mod group_07_nav;
mod group_08_action;
mod group_09_selbox;
mod group_10_keyjkl;
mod group_11_declip;
mod group_12_generate_dialog;
mod group_13_stretch;
mod group_14_delete_silence;
mod group_15_cache;
mod group_16_xmp;
mod group_17_session;
mod group_18_pref;
mod group_19_audioprofile;
mod group_20_docs;
mod group_21_match;
mod group_22_record;

use crate::app::*;

impl WaveApp {
    /// Route non-`SCRUB` control-channel requests to their domain handler submodule.
    pub(in crate::app) fn control_dispatch_all(&mut self, cmd: &str, rest: &str, line: &str, ctx: &egui::Context) -> String {
        match cmd {
            "TRANSCRIPT" => self.control_dispatch_group_01_transcript(rest, ctx),
            "CHECK" | "FILLERS" | "UI" | "RUN_SCRIPT" | "EPISODEMAP" => self.control_dispatch_group_02_check(cmd, rest, ctx),
            "FACE" | "STEP" | "STEPTOOL" => self.control_dispatch_group_03_face(cmd, rest, ctx),
            "STATE" => self.control_dispatch_group_04_state(ctx),
            "OSCLIP" | "MARKERS" | "MARKER" | "PLAYLIST" | "FRAMETIMES" | "PEAKCACHE" | "PROPERTIES" | "PLAY" | "DEVICE_CHANGED" | "METRONOME" => {
                self.control_dispatch_group_05_osclip(cmd, rest)
            }
            "HOVER" | "HOLD_BUSY" | "OPEN" | "IMPORT_RAW" | "INSERT_FILE" | "PLAYBACK" | "CHANNELS" => {
                self.control_dispatch_group_06_hover(cmd, rest, line, ctx)
            }
            "NAV" | "AMPSCALE" | "ZOOMPRESET" | "CHANNEL" | "OPEN_MANY" | "APPEND" | "LASTERROR" | "SELECT" => {
                self.control_dispatch_group_07_nav(cmd, rest, line, ctx)
            }
            "ACTION" if rest.starts_with("window.") => self.control_dispatch_group_08_action(cmd, rest),
            "PANELMENU" | "METADATA" | "PANELS" | "GESTURE" | "SNAP" | "SNAP_FRAME" | "SELECT_TIME" => {
                self.control_dispatch_group_08_action(cmd, rest)
            }
            "SELBOX" | "MONITORS" | "WORKSPACES" | "WORKSPACE" | "PANEL" | "FREQ" | "DIVIDER" | "ACTION" | "KEY" => {
                self.control_dispatch_group_09_selbox(cmd, rest, line, ctx)
            }
            "KEYJKL" | "CONTEXTMENU" | "TOOLBAR" | "SHORTCUTS" | "SHORTCUT" | "SHORTCUTSETS" | "SHORTCUTSET" | "KEYBOARD" | "WINDOW" | "SETTINGS"
            | "ABOUT" | "HELP" | "NOISE_PRINT" | "EFFECT" => self.control_dispatch_group_10_keyjkl(cmd, rest, line, ctx),
            "DECLIP" | "DECLICK" | "DIAG" | "AUTOCLICK" | "EFFECT_DIALOG" | "GENERATE" => self.control_dispatch_group_11_declip(cmd, rest, ctx),
            "GENERATE_DIALOG" | "SCSOURCE" | "RACK" | "VST3" | "CONVPRESET" | "PRESET" | "CONVERT" | "INTERPRET" | "PARAM" => {
                self.control_dispatch_group_12_generate_dialog(cmd, rest, ctx)
            }
            "STRETCH" | "PITCHDETECT" | "MIXPASTE" | "INSERT_SILENCE" | "INSERT_SILENCE_FMT" | "GOTO" => {
                self.control_dispatch_group_13_stretch(cmd, rest, ctx)
            }
            "DELETE_SILENCE" | "STATS" | "AUTOSAVE" | "RECOVERTAKE" | "DISCARDTAKE" | "RECOVER" | "DISCARD_RECOVERY" => {
                self.control_dispatch_group_14_delete_silence(cmd, rest, line, ctx)
            }
            "CACHE" | "HISTORY" | "VIDEO" | "HISTORY_DELETE" | "HISTORY_CLEAR" | "HISTORY_KEY" => {
                self.control_dispatch_group_15_cache(cmd, rest, ctx)
            }
            "CLIP" if rest.starts_with("edit") => self.control_dispatch_group_16_xmp(cmd, rest, ctx),
            "SESSION" if rest.trim() == "return" => self.control_dispatch_group_16_xmp(cmd, rest, ctx),
            "XMP" | "META" | "METASET" | "CHNAME" => self.control_dispatch_group_16_xmp(cmd, rest, ctx),
            "SESSION" | "TRACK" | "CLIP" | "CLIPTYPE" | "CLIPPROP" | "VIEW" | "SMARKER" | "SPLAY" | "SSTOP" | "SREC" | "PUNCH" | "MASTER"
            | "AUTO" | "CD" | "MIXER" | "METERS" | "LOUDNESS" => self.control_dispatch_group_17_session(cmd, rest, line),
            "PREF" | "APPEARANCE" | "AUDIOINFO" | "CHANMAP" => self.control_dispatch_group_18_pref(cmd, rest),
            "AUDIOPROFILE" | "DEVICES" | "JOB" | "MIXDOWN" | "SAVE_CANCEL" | "OPEN_CANCEL" | "EXPORT_RANGES" | "BATCH" | "SPECTRAL" | "STATUSBAR" => {
                self.control_dispatch_group_19_audioprofile(cmd, rest, ctx)
            }
            "DOCS" | "NEWDOC" | "FILES" | "RECENT" | "IMPORT" | "SWITCH" | "CLOSE" | "VIEWPORT" => {
                self.control_dispatch_group_20_docs(cmd, rest, ctx)
            }
            "MATCH" | "SAVE" | "SAVE_SELECTION" | "EXPORT" | "SAVEOPTS" | "EXPORTPRESET" => {
                self.control_dispatch_group_21_match(cmd, rest, line, ctx)
            }
            "RECORD" | "I18N" | "QUIT" => self.control_dispatch_group_22_record(cmd, rest, ctx),
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
