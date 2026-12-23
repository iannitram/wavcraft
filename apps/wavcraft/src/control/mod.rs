//! A small control channel for scripted checks (the golden task): loopback only, one line per
//! request, one line per answer, no dependencies. Off unless `WAVCRAFT_CONTROL_PORT` is set.
//!
//! The first line on every connection must be `TOKEN <token>`, the contents of the file named
//! by `WAVCRAFT_CONTROL_TOKEN_FILE` (made owner-only with a CSPRNG token when missing; an
//! existing one must be owner-only, not a link, 64+ hex digits; see `token`). Then:
//!
//! - `STATE` → `OK frames=<n> channels=<n> rate=<hz> selection=<a>-<b> steps=<n> cursor=<i> busy=<0|1> progress=<0-100> unsaved=<0|1> playing=<0|1> position=<frame> device=<name> reopens=<n> tool=<name> right_click=<menu|extend> view=<a>-<b> time_display=<format> selection_text=<range> snap_frames=<0|1> snap=<0|1> snapzero=<0|1> snaprc=<0|1> snaprf=<0|1> snapedges=<0|1> enabled=<one 0|1 per channel> cursor_frame=<frame> cursor_text=<time in the format> clipboard=<1-5> clip_frames=<n> labels=<a,b,..> active=<0-based,..> undo=<label> redo=<label> band=<lo-hi|none> path=<the document's own path>` (`band=` is after `redo=`, not last: a parser must split on it)`
//! - `HOVER <x_px> <y_px>` (from the editor's top-left corner) → `OK pane=wave|spectrum|ruler|outside channel=<n|-> frame=<n> time=<m:ss.mmm>` plus `amp= dbfs= sample=` over a waveform or `hz=` over the spectrogram; `HOVER` alone → the editor's size and view
//! - `STATE` also carries `last_op=<label> last_op_ms=<n>` (the last open, save or edit and how long it took; spaces as `_`)
//!   (`path=` is last: it may hold spaces; Save Selection As and Export do not change it)
//! - `PLAY <from> <to>` (frames) → `OK`; `PLAY` alone plays from the selection (as Space) → `OK playing=<0|1>`; `PLAYBACK` → see below
//! - `DEVICE_CHANGED` → `OK` (simulate the system's default output device changing: the output is reopened at the same place, `reopens` counts it; f48)
//! - `CHANNELS all|<0-based channel>,..` → `OK` (which channels edits act on; `ERR` for none or out of range)
//! - `OPEN <path>` → `OK` (the open runs in the background; poll `STATE` until `busy=0`)
//! - `OPEN_PICK <path> [...]` → `OK queued=<n> prompt=<0|1>` (what Ctrl+O and a dropped file do: with unsaved edits in the open document the files wait behind the Save / Don't Save / Cancel prompt, and `prompt=1`)
//! - `OPEN_ANSWER save|discard|cancel` → `OK prompt=<0|1>` (answers that prompt: save first, drop the edits, or drop the files; `ERR` when no prompt is up)
//! - `SELECT <start> <end>` (frames) → `OK selection=<a>-<b>`
//! - `GESTURE marquee <frame0> <frame1> <hz0> <hz1>` / `GESTURE marquee_move <dframes> <dhz>` → `OK selection=<a>-<b> band=<lo-hi>` (the Marquee tool: a time range and a frequency band; a plain selection change clears the band)
//! - `GESTURE lasso <frame0>,<hz0> <frame1>,<hz1> <frame2>,<hz2> [...]` → `OK selection=<a>-<b> band=lasso:<lo>-<hi> points=<n>` (the Lasso tool: a closed outline on the spectral display; sets selection to its time extent)
//! - `GESTURE right_click <frame>` → `OK selection=<a>-<b> moved=<0|1>` (Select tool, `right_click = extend`: the nearest edge moves; the menu setting turns it off)
//! - `GESTURE shift_click <frame> | double_click | triple_click | edge_drag <from> <to> | shift_left|shift_right [frames] | shift_home | shift_end` → `OK selection=<a>-<b>` (the editor's selection gestures)
//! - `GESTURE channel_drag <y_fraction> <start> <end>` → `OK selection=<a>-<b> selch=<L|R|LR|…>` (a drag from a height of the waveform area, 0 top to 1 bottom; with context-sensitive channel editing on, a stereo file's top quarter picks L, the bottom quarter R, the middle both)
//! - `ACTION <name>` (an action table name, `edit.delete`, or an effect, `effect.invert`; the snapping switches `view.snap.toggle`, `view.snap.zero.toggle`, `view.snap.ruler_coarse.toggle`, `view.snap.ruler_fine.toggle`, `view.snap.edges.toggle`; `channel.toggle.<n>` with n from 0) → `OK selection=<a>-<b> changed=<0|1>`
//! - `TRANSCRIPT run|cancel|confirm yes|no|state|click <i>|select <i> <j>` → start/cancel transcription or answer the model-download confirmation; state reports `[confirm=<0|1>] running=<0|1> words=<n> [first=<start>-<end>] [current=<i|->]` (`confirm` is present once a download prompt has been shown; `current` is the word under the playhead, `-` in a gap, left out until the first frame has tracked it); click puts the cursor at the start of word `<i>` and leaves playback alone; `select <i> <j>` sets the time selection to the words' `range_of` (the first word's start to the last word's end, the indices in either order) so Delete and Cut run on it as the ordinary edits (L3.5)
//! - `TRANSCRIPT find <text>` → `OK matches=<n>` (L5.5: the number of the query's matches in the open transcript, and the panel's query set to it, so the matches are highlighted and the chosen match cleared; the text runs to the line's end, so a phrase can hold spaces)
//! - `TRANSCRIPT export txt|srt <path>` → write the document's transcript as plain text or SubRip subtitles to `path`, atomically (L5.6)
//! - `TRANSCRIPT lane` → `OK width=<px> boxes=<n> [first=<x0>-<x1>]` (the transcript lane under the waveform: the lane width in pixels used for the last layout, the word boxes the visible frames give, and the first box's pixel span, left out when there are no boxes) (L2.6)
//! - `CHECK run|cancel|state|list|summary|click <row>|fix <row>|ab before|after|pin <row>|verify <mp3>` → start/cancel Episode Check; state reports `running=<0|1> progress=<0-100> findings=<n> stale=<0|1>`; list gives one `i,kind,start,end` row per finding; summary reports `lufs=<l> target=<t> peak=<p> left=<n> mp3=<spec>`; click and pin select and play that row's range; fix <row> (K4.8) runs the row's suggested fix as a background job and answers a plain `OK` at once (the step and the refreshed list land when the job ends; poll `STATE` or `CHECK state`), or `ERR ...` (no such row, no fix for it, a job or scan running, a stale list); ab before|after (K4.9) swaps what the player plays between the step before the last fix and the fixed step (a Delete fix restarts at the range start) and answers `OK source=before|after`; verify measures an exported MP3's integrated loudness and true peak and reports whether it passes
//! - `FILLERS list|remove all|<i,j>|shorten <ms>` → `OK fillers=<n> pauses=<n>` / `OK removed=<n>` /
//!   `OK removed_frames=<n>` (the open transcript's fillers and 1.5 s+ pauses; Remove Fillers and
//!   Shorten Pauses each one undo step; indices are 0-based into the filler list)
//! - `PARAM <amplify.db|normalize.db> <number>` → `OK` (amplify.db: the gain Effects › Amplify uses; normalize.db: only the internal one-shot `ActionId::Normalize`, which has no action name or menu entry; Effects › Normalize is the registry effect: `EFFECT normalize unit=dB db=<n>`)
//! - `KEY <chord>` (`Ctrl+Z`, `Cmd+Shift+Z`, `Space`, `F3`; Ctrl and Cmd mean the same) → `OK command=<name> selection=<a>-<b> changed=<0|1>` (runs what the shortcut table binds the chord to, as the key would; `ERR` when none)
//! - `ACTION window.toggle.<panel>` (also `window.show.<panel>`, `window.hide.<panel>`; ids in `wavcraft_core::panels::REGISTRY`) → `OK selection=<a>-<b> changed=0 <panel>=<0|1> …`
//! - `PANELS` →`OK editor=<0|1> waveform=<0|1> spectral=<0|1> rack=<0|1> history=<0|1> selection=<0|1> freq=<0|1> playlist=<0|1> properties=<0|1> transport=<0|1> time=<0|1> zoom=<0|1> tools=<0|1> files=<0|1> markers=<0|1> match=<0|1> findings=<0|1> transcript=<0|1> levels=<0|1> zone.left=<ids|-> zone.right=… zone.bottom=… zone.center=… size.left=<pts> size.right=… size.bottom=… front.left=<id|-> front.right=… front.bottom=… maximized=<id|-> floating=<ids|-> [float.<id>=x,y,w,h floatmon.<id>=<monitor>]… [float_window=<id>]` (which panels are shown, in registry order; then the shown tabs of each dock zone in order, the zone sizes in points, the front tab of each zone, the maximised panel, and the floating panels with their windows)
//! - `PANEL move <id> <left|right|bottom>` | `PANEL maximize <id>` (again restores) | `PANEL close <id>` | `PANEL activate <id>` → the same line as `PANELS`; the layout is saved in the settings file
//! - `PANELMENU <panel> list` → `OK items=close,maximize,… maximized=<id|none>`; `PANELMENU <panel> run <item>` → `OK maximized=<id|none> confirm_clear_history=<0|1> <panel>=<0|1> …` (a panel's ≡ menu)
//!
//! Additional editor, diagnostics, and session commands are documented in `protocol_editor`
//! and `protocol_session`.

mod protocol_editor;
mod protocol_session;
mod server;
mod token;

#[cfg(test)]
mod tests;

pub use server::{Request, start_from_env};
