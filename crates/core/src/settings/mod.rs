//! The app's few lasting settings, and where the session folder is.
//!
//! Settings live in a small text file, `settings.txt` in the system's config folder under
//! `wavcraft` (`%APPDATA%\wavcraft` on Windows, `~/Library/Application Support/wavcraft` on a
//! Mac, `~/.config/wavcraft` on Linux): one `key = value` per line, `#` for comments. Today it
//! holds `session_folder`, `recordings_folder`, `hidden_panels`, `dither`, `panel_layout`, `zone_sizes`, `workspace`, `status_fields` and `spectral_view`, and the preferences of the Preferences dialog (see
//! [`KEYS`]; `input_device` is one of them); a file from an older build, with fewer keys, loads
//! with the defaults for the rest, and an older build reading a newer file ignores the keys it
//! doesn't know.
//!
//! The **session folder** is where opening a file writes its session store (one subfolder per
//! open file). The first of these that is set wins: the `--session-dir` command-line flag, the
//! [`ENV_SESSION_DIR`] environment variable, the settings file, the default
//! ([`default_sessions_root`](crate::store::default_sessions_root)). A folder that can't be made
//! or written falls back to the default, with a message saying why.
//!
//! Preferences (A278, A281; older files without these keys keep working, each key missing gives
//! its default): `autosave_enabled` (default on), `autosave_interval_secs` (how often the journal
//! may be written, default 2), `autosave_keep_days` (how many days "Clean up old sessions" keeps
//! a session, default 30), and `cache_mb` (the block cache's RAM budget; empty: the default,
//! [`default_cache_bytes`](crate::store::default_cache_bytes)).

use std::sync::atomic::AtomicU64;

pub mod multitrack;
pub mod video;

mod cli_kv;
mod io;
mod schema;
mod session_dir;

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

pub use cli_kv::marker_name;
pub use schema::{
    AutoScroll, CACHE_MB_RANGE, DEFAULT_BRIGHTNESS, DEFAULT_CONTRAST, DEFAULT_CUT_JOIN_MS, DEFAULT_EDGE_MS, DEFAULT_INTERVAL_SECS, DEFAULT_JKL_STEPS,
    DEFAULT_KEEP_DAYS, DEFAULT_LOUDNESS_TARGET_LUFS, DEFAULT_MARKER_PATTERN, DEFAULT_ROLL_S, DEFAULT_SPEC_DB_RANGE, DEFAULT_SPEC_RESOLUTION,
    DEFAULT_SPEC_SPLIT_PCT, DEFAULT_TRUE_PEAK_DBTP, DEFAULT_ZOOM_FACTOR, DEVICE_DEFAULT, ENV_SESSION_DIR, ExtendSelection, Face, HOW_TO_CHANGE,
    INTERVAL_RANGE, KEEP_DAYS_RANGE, KEYS, LayoutStyle, MAX_BRIGHTNESS, MAX_BUFFER_FRAMES, MAX_CONTRAST, MAX_CROSSFADE_MS, MAX_JKL_SPEED,
    MAX_JKL_STEPS, MAX_LOUDNESS_TARGET_LUFS, MAX_MARKER_PATTERN_CHARS, MAX_RECORD_OFFSET_MS, MAX_ROLL_S, MAX_SPEC_DB_RANGE, MAX_SPEC_SPLIT_PCT,
    MAX_TRUE_PEAK_DBTP, MAX_ZOOM_FACTOR, MIN_BRIGHTNESS, MIN_CONTRAST, MIN_JKL_SPEED, MIN_LOUDNESS_TARGET_LUFS, MIN_SPEC_DB_RANGE,
    MIN_SPEC_SPLIT_PCT, MIN_TRUE_PEAK_DBTP, MIN_ZOOM_FACTOR, MarkerColumns, SPEC_RESOLUTIONS, SYSTEM_DEFAULT, Settings, SpecPalette, SpecWindow,
    SrcQuality, StartupView, Theme, UiAccent, WaveColour,
};
pub use session_dir::{FolderSource, SessionFolder, check_folder, resolve_session_folder};
