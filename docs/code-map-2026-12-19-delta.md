# `docs/code-map.md` & `ROADMAP.md` 2026-12-19 Wave 1–60 Audit Delta (`main` at `d3c24c29`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `d3c24c29` (after merging the 22 green PRs `#2051`–`#2090`) plus the stacked **Waves 56–60** module-decomposition train (`R1.79`–`R1.88`, `R2.135`–`R2.144`):

1. **Workspace & Codemap Totals (at tip of Wave 60)**:
   - `630` total codemap rows (`378` in `Files by area` + `252` in `Tests`), covering `1,369 / 1,369` `.rs` files in `crates/` and `apps/` (`184,981` lines across 6 workspace crates), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`875` `.rs` files / `112,360` lines), `apps/wavcraft` (`426` `.rs` files / `62,531` lines), `crates/testkit` (`24` `.rs` files / `3,635` lines), `crates/craft-log` (`26` `.rs` files / `3,369` lines), `crates/automation` (`17` `.rs` files / `2,828` lines), `crates/craft-stage` (`1` `.rs` file / `258` lines).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.
2. **22 Merged Green PRs Reflected on `main` (`d3c24c29`)**:
   - **CI**: `#2090` (`#2089`) restored GitHub-hosted `macos-latest` runners across `.github/workflows/check.yml` and `.github/workflows/release.yml` (17/17 checks green).
   - **UI (`apps/wavcraft/src/`)**: `#2067` (`R1.76` `recording/monitor/`), `#2069` (`R1.77` `fade_drag/`), `#2081` (`R1.78` `notices/`).
   - **Workspace/Core (`crates/`)**: `#2051` (`R2.109` `store/packs/`), `#2052` (`R2.110` `record/format/`), `#2053` (`R2.111` `multitrack/media/`), `#2064` (`R2.112` `export/`), `#2065` (`R2.114` `transcript/models/`), `#2066` (`R2.115` `mixer_sections/`), `#2068` (`R2.120` `crates/automation/src/mcp/`), `#2070` (`R2.116` `settings/io/`), `#2072` (`R2.122` `save/headers/`), `#2074` (`R2.123` `doc/edit/piece_build/`), `#2075` (`R2.119` `crates/automation/src/headless/`), `#2076` (`R2.117` `doc/edit/ops/`), `#2077` (`R2.118` `doc/edit/types/`), `#2078` (`R2.125` `view/amplitude/`), `#2079` (`R2.126` `crates/craft-log/src/stall/`), `#2084` (`R2.130` `panels/registry/`), `#2087` (`R2.131` `spectral_dirty/`), `#2088` (`R2.134` `store/cache/`).
3. **Waves 56–60 Stacked Train Decompositions (`20` leaf `.rs` files → `84` focused submodules, all `<= 160` lines)**:
   - **Wave 56 (`train/2026-12-19-w56`)**:
     - `R1.79`: `apps/wavcraft/src/multitrack_ui/menu/dialogs.rs` (351L) → `dialogs/{mod,forms,session,clip_ops,appearance}.rs` (5 files, max 115L).
     - `R1.80`: `apps/wavcraft/src/multitrack_ui/clips/drag.rs` (320L) → `drag/{mod,marquee,move_slip,right_drop}.rs` (4 files, max 156L).
     - `R2.135`: `crates/core/src/statusbar/` (`statusbar.rs` 221L → `statusbar/{mod,field,set,size,tests}.rs`, 5 files, max 91L, 5 unit tests).
     - `R2.136`: `crates/core/src/stft/` (`stft.rs` 220L → `stft/{mod,engine,blend,io,tests}.rs`, 5 files, max 150L, 4 unit tests).
   - **Wave 57 (`train/2026-12-19-w57`)**:
     - `R1.81`: `apps/wavcraft/src/parametric_eq_ui/graph.rs` (295L) → `graph/{mod,coords,fader,grid,response,unit_tests}.rs` (6 files, max 143L, 2 unit tests).
     - `R1.82`: `apps/wavcraft/src/multitrack_ui/menu/edit_cmds.rs` (270L) → `edit_cmds/{mod,clipboard,clips,props}.rs` (4 files, max 133L).
     - `R2.137`: `crates/core/src/effects/echo/` (`echo.rs` 219L → `echo/{mod,params,eq,processor,tests}.rs`, 5 files, max 122L, 4 unit tests).
     - `R2.138`: `crates/core/src/effects/preview/` (`preview.rs` 217L → `preview/{mod,engine,render,tests}.rs`, 4 files, max 82L, 5 unit tests).
   - **Wave 58 (`train/2026-12-19-w58`)**:
     - `R1.83`: `apps/wavcraft/src/multitrack_ui/menu/context.rs` (270L) → `context/{mod,widgets,edit_sections,session_sections}.rs` (4 files, max 104L).
     - `R1.84`: `apps/wavcraft/src/multitrack_ui/clips/lane.rs` (261L) → `lane/{mod,trim,interact}.rs` (3 files, max 158L).
     - `R2.139`: `crates/core/src/dsp/flanger/` (`flanger.rs` 215L → `flanger/{mod,delay,engine,tests}.rs`, 4 files, max 132L, 13 unit tests).
     - `R2.140`: `crates/core/src/autosave/recover/` (`recover.rs` 215L → `recover/{mod,scan,error,restore,tests}.rs`, 5 files, max 104L, 4 unit tests).
   - **Wave 59 (`train/2026-12-19-w59`)**:
     - `R1.85`: `apps/wavcraft/src/markers_panel/ui.rs` (254L) → `ui/{mod,table,actions}.rs` (3 files, max 130L).
     - `R1.86`: `apps/wavcraft/src/freq_panel/panel.rs` (230L) → `panel/{mod,controls,scan}.rs` (3 files, max 95L).
     - `R2.141`: `crates/core/src/transcript/filler/` (`filler.rs` 214L → `filler/{mod,detect,pauses,tests}.rs`, 4 files, max 106L, 14 unit tests).
     - `R2.142`: `crates/core/src/mix/downmix/` (`downmix.rs` 213L → `downmix/{mod,gains,stream,tests}.rs`, 4 files, max 113L, 10 unit tests).
   - **Wave 60 (`train/2026-12-19-w60`)**:
     - `R1.87`: `apps/wavcraft/src/player/output.rs` (225L) → `output/{mod,lifecycle,monitor}.rs` (3 files, max 112L).
     - `R1.88`: `apps/wavcraft/src/multitrack_ui/menu/types.rs` (225L) → `types/{mod,commands,state}.rs` (3 files, max 144L).
     - `R2.143`: `crates/core/src/actions/editor_effects/` (`editor_effects.rs` 213L → `editor_effects/{mod,repeat,spectral,rack,tests}.rs`, 5 files, max 96L, 4 unit tests).
     - `R2.144`: `crates/core/src/multitrack/split/` (`split.rs` 212L → `split/{mod,names,sources,pair,tests}.rs`, 5 files, max 91L, 4 unit tests).

## Updated `docs/code-map.md` Header & Counts

# Code map

Describes `main` and the 2026-12-19 Stage R decomposition train (`R1.1`–`R1.88`, `R2.1`–`R2.144`): refreshed from `112beaa` (2026-12-09) and the `75e5d6d` (2026-12-17) audit delta to document the 14 newly added module/test rows (`apps/wavcraft/src/app/check_fix/`, `e1_2_fade_handle_tests.rs`, `h2_8_typed_cell_tests.rs`, `k3_7_pin_tests.rs`, `k4_8_check_fix_tests.rs`, `l1_19_apply_tests.rs`, `l1_19_unknown_shift_tests.rs`, `l2_4_panel_tests.rs`, `l5_5_find_tests.rs`, `s5_6_recovery_roots_tests.rs`, `crates/core/tests/episode_check_fix.rs`, `flac_craft_audio.rs`, `g3_aes_preset.rs`, and `crates/testkit/tests/m2_episode_map_bench.rs`), add the 5 extracted `crates/core/src/check/{dc,export,scan,true_peak,types}.rs` rows, remove deleted `apps/wavcraft/src/reveal.rs`, update every decomposed `.rs` entry to its module directory (`path/`), refresh the `apps/wavcraft/src/app.rs` line-range table (17,841 lines), sync the CI workflows table (GitHub-hosted `macos-latest` restored by `#2090` / `#2089`, 90-minute `test` timeout `#1847` / `#1842`, and `whisper` CI legs), update the `craft-mp3` pin to `f7711be`, and recount every table row. What is built and what remains per v1 item: [ROADMAP.md](../ROADMAP.md). To find the code for a roadmap step, start at the Index by v1 item below. Update this file in the same pull request as any change that adds, removes, renames or rewires a file.

**Status words:** *present, wired* (on `main` and reached from the app or a binary); *present, core only* (on `main` with tests, but nothing in the app calls it yet); *present, out of v1* (on `main`, belongs to an after-1.0 feature); *stub* (the body is `todo!()` or `unimplemented!()`); *dead code* (no caller and no test).

**Counts** (recounted row by row on 2026-12-19 across Waves 1–60): 630 files and module directories described, 378 in the file tables and 252 in Tests (covering 1,369 / 1,369 `.rs` files in `crates/` and `apps/`, 0 missing, 0 ghost rows). The file-table rows are 225 present, wired, 118 present, core only, 30 present, out of v1, 0 stub, 0 dead code (`apps/wavcraft/src/reveal.rs` removed in `R0.5`), and 5 whose status reads only present. A test file counts as present, wired unless its row says otherwise.
## Contents

- Index by v1 item
- Workspace
- Data flow
- Files by area
- `apps/wavcraft/src/app.rs` by line range
- Tests

## `ROADMAP.md` Stage R & Milestone Patch

```diff
diff --git a/ROADMAP.md b/ROADMAP.md
index 75126f13..99227da6 100644
--- a/ROADMAP.md
+++ b/ROADMAP.md
@@ -1,6 +1,6 @@
 # Roadmap
 
-Updated: 2026-12-09
+Updated: 2026-12-19
 
 features:
 - files: Open, save, convert and manage audio files (A)
@@ -58,6 +58,7 @@ The plan from here to 1.0, rewritten 2026-11-11 from an audit of `main` at `11e4
 | Stage 5: Platform checks | 2 | 1 | 4 | the app is built, launched and checked by hand on Windows, Linux and the 8 GB Mac, and every hand step in the earlier stages that names a machine is recorded. |
 | Stage 5b: Ship and release readiness | - | partial (S5.1, S5.3, S5.4, S5.5 and S5.8 done) | 3 (S5.2, S5.6, S5.7) | release bundles build in CI on all three systems with `--features whisper`, `notices.py --check` and CLI/MCP smoke checks green, and the 3-hour soak passes. |
 | Stage 6: Design pass | - | not started | 9 (S6.1 to S6.9), plus the `design-pass` issues the audits file | every panel, menu, dialog, face and state is audited for beauty and function, every `design-pass` issue is closed or moved after 1.0, and I sign off on S6.9 |
+| Stage R: Codebase hardening, hotspot refactor & annotations ([docs/roadmap-stage-r.md](docs/roadmap-stage-r.md)) | - | in progress (Waves 1–60: `R0.1`, `R0.3`, `R0.5`, `R1.10`–`R1.88`, `R2.1`–`R2.144`, and `docs/code-map.md` refresh shipped) | `R0.2`, `R0.4`, `R0.6`–`R0.8`, `R1.1`–`R1.9` (`app.rs`), `R1.15` (`effect_bodies.rs`), `R2.145`–`R2.164`, `R3.1`–`R3.5` | zero CI timeout/whisper build gaps, zero RT/slice/NaN/I7 bugs, all >800L UI and >1,000L core hotspots decomposed, and instructional `///` annotations + `docs/code-map.md` current |
 
 ### Critical-path risks & blind spots (found 2026-11-26, status on 2026-12-09)
 
@@ -184,6 +185,11 @@ No item changes status: `K5`, `L1`, `L2`, `L4`, `M1` and `M2` stay *partial*.
 
 AGENTS.md rule 1 takes the lowest-numbered unblocked step of the earliest unfinished stage. **Ready** means every blocker is merged, nothing waits on my ruling, and a script proves it.
 
+**Since `112beaa` (2026-12-09 to 2026-12-19), Stage R (`docs/roadmap-stage-r.md`) and v1 hardening landed across Waves 1–60:**
+
+- **v1 & CI milestones merged on `main`:** `E1.2` (`#1718`), `H2.8` (`#1744`), `K3.7` (`#1781` / `#1678`), `K4.4` (`#1585`), `K4.8` (`#1670`), `L1.9` (`#1717`), `L1.19` app half (`#1794`), `L2.4` (`#1777` / `#1659`), `L5.5` (`#1667`), `M1.5` (`#1780` / `#1682`), `M1.6` (`#1683`), `M2.6` bench (`#1676`), `S5.6` recovery roots (`#1698`), `#1627` FLAC via `craft_audio` (`#1776`), `#38` AES speech preset, `#1847` / `#1842` 90-minute `test` CI timeout, and `#2090` / `#2089` restoring GitHub-hosted `macos-latest` runners across `check.yml` and `release.yml`.
+- **Stage R modular decomposition (`Waves 1–60`):** `R0.5` dead-code cleanup (`reveal.rs` removed), UI decompositions `R1.10`–`R1.88` (including Waves 56–60 `R1.79`–`R1.88` across `multitrack_ui`, `parametric_eq_ui`, `markers_panel`, `freq_panel`, and `player/output`), and Workspace/Core decompositions `R2.1`–`R2.144` (including Waves 56–60 `R2.135`–`R2.144` across `statusbar`, `stft`, `effects/echo`, `effects/preview`, `dsp/flanger`, `autosave/recover`, `transcript/filler`, `mix/downmix`, `actions/editor_effects`, and `multitrack/split`), growing the workspace to `1,369` focused `.rs` files (`184,981` lines) fully indexed in [docs/code-map.md](docs/code-map.md).
+
 ### In review (open pull requests, not merged)
 
 Every step these carry stays in its table above until it merges. Each step still has its issue open (the pull request says `Closes #N` or `Refs #N`).
```
