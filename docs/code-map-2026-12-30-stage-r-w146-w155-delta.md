# WavCraft Code Map Delta — 2026-12-30 (Stage R Waves 146–155, `R1.175`–`R1.195`)

Decomposition of `apps/wavcraft/src/app.rs` across two stacked PR trains (`train/2026-12-30-w146-w150` and `train/2026-12-30-w151-w155`), reducing `app.rs` from **`18,119` lines** to **`2,881` lines** (`137,333` bytes, Train 1) and **`1,911` lines** (`85,249` bytes, Train 2 — **`89.45%` reduction**).

## Post-Wave-155 Workspace Scorecard

| Metric | Pre-Wave-146 (`main`) | Post-Wave-155 |
|---|---:|---:|
| Total `.rs` files | `2,306` | **`2,517`** (`+211` new `.rs` files) |
| Total `.rs` lines | — | **`216,102`** |
| Files `<= 160` lines | `2,302` (`99.83%`) | **`2,513` (`99.84%`)** |
| Files `> 160` lines | `4` | **`4`** |
| `apps/wavcraft/src/app.rs` | `18,119` lines | **`1,911` lines** (`85,249` B; `-89.45%`) |
| Max new extracted `.rs` file | — | **`143` lines** (`0` files `> 160`L) |
| Non-test `crates/*` `> 160`L | `0` (`100.00%`) | **`0` (`100.00%`)** |
| Forbidden-token net delta | baseline | **`+0`** (`.unwrap(`, `.expect(`, `panic!`, `todo!`, `unimplemented!`, `unsafe`, `std::fs::read`) |

Remaining `> 160`-line `.rs` files (`4`):
1. `apps/wavcraft/src/app.rs` (`1,911`L) — irreducible pinned scanner & context-menu shell (see below)
2. `crates/core/tests/noise.rs` (`299`L) — single-test integration suite
3. `apps/wavcraft/src/win_acl.rs` (`177`L) — Windows-only ACL module
4. `qwen/briefs/b058-b.tests.rs` (`175`L) — brief test fixture

## Train 1 (`train/2026-12-30-w146-w150`, Waves 146–150, `R1.175`–`R1.193`)

Adds **`194` new `.rs` files** (`<= 143`L each, line-1 `//!`, `///` on every non-`#[test]` `fn`) and shrinks `app.rs` to **`2,881` lines (`137,333` B)**:

- **Pass-1 subsystem trees (`106` `.rs` files, `12` modules)**: `doc_io`, `doc_lifecycle`, `editor_view`, `menu_bar`, `panels_host`, `preferences_ui`, `recording_ui`, `startup`, `transcript_ui`, `transport_shuttle`, `window_actions`, `workbench`.
- **Pass-2 Train-1 subsystem trees (`88` `.rs` files, `8` module trees + `4` extracted test modules)**:
  - `app/control_dispatch/` (`23` files) — `control_request` command dispatcher groups (`group_01`–`group_22`).
  - `app/app_helpers/`, `app/doc_open_helpers/`, `app/core_tests/` (`33` files incl. `amplitude_hud_layout_tests.rs`, `look_tests.rs`, `reset_tests.rs`, `step_name_tests.rs`) — free helpers, unpinned `WaveApp`/`eframe::App::logic` methods, and inline test modules.
  - `app/state_types/`, `app/preferences_pages/`, `app/files_ui/`, `app/editor_canvas/` (`32` files) — top-of-file helper types, Preferences pages, Files panel table/footer, Waveform/Spectral canvas rendering & gestures, and `ScriptBackend`.

## Train 2 (`train/2026-12-30-w151-w155`, Waves 151–155, `R1.194`–`R1.195`)

Stacked on Train 1; adds **`17` new `.rs` files** and shrinks `app.rs` to **`1,911` lines (`85,249` B)**:

- `app/top_menu/` — top menu bar sections (`window_help`, etc.).
- `app/frame_ui/` — status bar fields/jobs, dialogs, drag-and-drop, pre/post-frame hooks, and `studio_chrome`.
- Refreshes `docs/code-map-2026-12-30-stage-r-w146-w155-delta.md`, `docs/roadmap-stage-r.md`, `handoff.md`, and `CHANGELOG.md`.

## Irreducible Pinned Shell Kept in `apps/wavcraft/src/app.rs` (`1,911`L)

Preserves all static source-scanning test assertions verbatim:
- **`.context_menu(` (`9/9` sites)**: required in `app.rs` by `surface_tests/scan.rs`.
- **`snap_playhead_drag(` (exact count `2`: def + call)**: required by `c3_playhead_snap_tests.rs`.
- **`"SCRUB" => { ... self.scrub_to(frame);` (`<= 400`B)**: required by `c3_playhead_snap_tests.rs`.
- **`ui.label("Record offset:");`**: required by `issue1000_tests.rs`.
- **`offered::editor_choice(v1::RELEASE)`, `WAVEFORM_EDITOR.label()`, `MIXER_PANEL.offered_in(v1::RELEASE)`, `if self.show_mixer && v1::offered(Feature::Multitrack) {`**: required by `v1/unit_tests.rs`.
- **`else if let Some(o) = &self.opening`, `ui.spinner()`, `ui.button("Cancel")`, `cancel_open = true`, `if cancel_open { self.cancel_opening(); }` (`<= 60`B)**: required by `a1_open_cancel_tests.rs`.
- **`self.request_open(vec![path]);` + `pick_file` / `request_open` / `open_prompt_dialog`**: required by `issue366_tests.rs`.
- **`start_play`, `finish_rebuild`, `finish_opening`, `switch_doc`, `remove_current`, `pub struct WaveApp`, and `mod *_tests;` declarations**: pinned by `issue377_tests.rs`, check `1008`, and `super::` test imports.
