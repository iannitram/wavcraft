# `docs/code-map.md` & `ROADMAP.md` 2026-12-29 Stage R Waves 136–145 Audit Delta

This companion audit record captures the exact `docs/code-map.md` and Stage R roadmap updates across **Waves 136–145** (`R2.359`–`R2.396`, the final 38 eligible `> 160`-line `crates/core` unit and integration test suites), following merged Trains `#2184` (`d2339fc1`, Waves 126–130) and `#2185` (`36a16d9a`, Waves 131–135). **With Wave 145 complete, 100.00% of eligible `crates/*` `.rs` files (both production `src/` and tests) are `<= 160` lines.**

1. **Workspace & Codemap Totals (post-Wave 145)**:
   - Covers **`2,302 / 2,302`** `.rs` files in `crates/` and `apps/` (**`213,919`** lines across 6 workspace packages; **`2,299 / 2,302` = `99.87%`** at `<= 160` lines, **`3`** remaining `> 160` lines), `0` missing paths, `0` ghost rows, `0` file deletions.
   - Per-crate footprint:
     - `crates/core`: **`1,466`** `.rs` files / `126,269` lines / **`1,465` `<= 160L` = `99.93%`** (**`0` non-test production `src/` files `> 160`L** and **`0` eligible test files `> 160`L**; only pinned `crates/core/tests/noise.rs` 299L kept intact per `tools/checks/971-stft-duplicate.sh`).
     - `apps/wavcraft`: **`717`** `.rs` files / `76,739` lines / **`715` `<= 160L` = `99.72%`** (`app.rs` `18,119`L [`R1.1`–`R1.9`] and Windows-only `#![allow(unsafe_code)]` `win_acl.rs` `177`L remain).
     - `crates/testkit`: **`47`** `.rs` files / `4,049` lines / **`47` `<= 160L` = `100.00%`**.
     - `crates/craft-log`: **`37`** `.rs` files / `3,466` lines / **`37` `<= 160L` = `100.00%`**.
     - `crates/automation`: **`33`** `.rs` files / `3,137` lines / **`33` `<= 160L` = `100.00%`**.
     - `crates/craft-stage`: **`2`** `.rs` files / `259` lines / **`2` `<= 160L` = `100.00%`**.

2. **Waves 136–145 Stacked Train Decompositions (`38` modules -> `76` `.rs` files, `7,017L -> 7,442L`, max `137` lines, all `<= 160` lines, `357` `#[test]` declarations preserved, `0` defects)**:

| Wave | Step | Module Root | Before | Tests | Extracted Submodules (`<= 137` lines each) |
|---|---|---|---:|---:|---|
| **Wave 136** | `R2.359` | `crates/core/src/peakcache/tests.rs` | 206L | 8 | `tests.rs` (99L), `tests/eviction.rs` (118L) |
| **Wave 136** | `R2.360` | `crates/core/tests/automation_shape.rs` | 205L | 15 | `automation_shape.rs` (124L), `automation_shape/segments.rs` (89L) |
| **Wave 136** | `R2.361` | `crates/core/tests/master_mode.rs` | 204L | 18 | `master_mode.rs` (91L), `master_mode/downmix.rs` (121L) |
| **Wave 136** | `R2.362` | `crates/core/tests/encodings.rs` | 203L | 3 | `encodings.rs` (125L), `encodings/packs.rs` (90L) |
| **Wave 137** | `R2.363` | `crates/core/src/effects/mastering/mastering_tests.rs` | 202L | 7 | `mastering_tests.rs` (114L), `mastering_tests/presets.rs` (99L) |
| **Wave 137** | `R2.364` | `crates/core/tests/track_reorder.rs` | 201L | 14 | `track_reorder.rs` (125L), `track_reorder/state.rs` (87L) |
| **Wave 137** | `R2.365` | `crates/core/tests/dehummer.rs` | 199L | 6 | `dehummer.rs` (124L), `dehummer/editor.rs` (87L) |
| **Wave 137** | `R2.366` | `crates/core/tests/peak_modes.rs` | 198L | 15 | `peak_modes.rs` (102L), `peak_modes/valleys.rs` (105L) |
| **Wave 138** | `R2.367` | `crates/core/src/view/time_format/tests.rs` | 197L | 13 | `tests.rs` (107L), `tests/scrub_and_ticks.rs` (98L) |
| **Wave 138** | `R2.368` | `crates/core/tests/cd.rs` | 197L | 9 | `cd.rs` (123L), `cd/export.rs` (83L) |
| **Wave 138** | `R2.369` | `crates/core/tests/k5_6_verify_export.rs` | 197L | 4 | `k5_6_verify_export.rs` (122L), `k5_6_verify_export/checks.rs` (85L) |
| **Wave 138** | `R2.370` | `crates/core/tests/freq_analysis.rs` | 195L | 9 | `freq_analysis.rs` (97L), `freq_analysis/cases.rs` (108L) |
| **Wave 139** | `R2.371` | `crates/core/tests/match_volume.rs` | 195L | 10 | `match_volume.rs` (90L), `match_volume/cases.rs` (122L) |
| **Wave 139** | `R2.372` | `crates/core/tests/history_squash.rs` | 193L | 6 | `history_squash.rs` (125L), `history_squash/rollback.rs` (79L) |
| **Wave 139** | `R2.373` | `crates/core/tests/transcript_edit.rs` | 193L | 5 | `transcript_edit.rs` (110L), `transcript_edit/quiet_snap.rs` (94L) |
| **Wave 139** | `R2.374` | `crates/core/src/vst3/tests.rs` | 191L | 10 | `tests.rs` (64L), `tests/flush.rs` (137L) |
| **Wave 140** | `R2.375` | `crates/core/tests/effect_params.rs` | 188L | 9 | `effect_params.rs` (135L), `effect_params/execution.rs` (68L) |
| **Wave 140** | `R2.376` | `crates/core/tests/take_recovery.rs` | 188L | 9 | `take_recovery.rs` (121L), `take_recovery/edge_cases.rs` (76L) |
| **Wave 140** | `R2.377` | `crates/core/tests/export.rs` | 186L | 6 | `export.rs` (118L), `export/ranges.rs` (82L) |
| **Wave 140** | `R2.378` | `crates/core/tests/appearance.rs` | 185L | 8 | `appearance.rs` (125L), `appearance/themes.rs` (66L) |
| **Wave 141** | `R2.379` | `crates/core/tests/clip_guard.rs` | 183L | 8 | `clip_guard.rs` (113L), `clip_guard/amplify.rs` (82L) |
| **Wave 141** | `R2.380` | `crates/core/tests/990_autosave_markers.rs` | 182L | 7 | `990_autosave_markers.rs` (120L), `990_autosave_markers/cases.rs` (73L) |
| **Wave 141** | `R2.381` | `crates/core/tests/sessions.rs` | 181L | 5 | `sessions.rs` (132L), `sessions/cases.rs` (61L) |
| **Wave 141** | `R2.382` | `crates/core/src/dsp/sci_filter/tests.rs` | 178L | 28 | `tests.rs` (89L), `tests/cases.rs` (101L) |
| **Wave 142** | `R2.383` | `crates/core/src/xmp/tests.rs` | 178L | 11 | `tests.rs` (98L), `tests/cases.rs` (89L) |
| **Wave 142** | `R2.384` | `crates/core/src/readout/readout_tests.rs` | 177L | 11 | `readout_tests.rs` (113L), `readout_tests/cases.rs` (73L) |
| **Wave 142** | `R2.385` | `crates/core/tests/eq_graph.rs` | 175L | 17 | `eq_graph.rs` (108L), `eq_graph/nodes.rs` (77L) |
| **Wave 142** | `R2.386` | `crates/core/src/transcript/mel/tests.rs` | 174L | 10 | `tests.rs` (115L), `tests/features.rs` (70L) |
| **Wave 143** | `R2.387` | `crates/core/tests/reverse.rs` | 173L | 7 | `reverse.rs` (111L), `reverse/cases.rs` (76L) |
| **Wave 143** | `R2.388` | `crates/core/src/record/ring/tests.rs` | 172L | 10 | `tests.rs` (84L), `tests/ring_queue.rs` (96L) |
| **Wave 143** | `R2.389` | `crates/core/tests/clipboards.rs` | 168L | 5 | `clipboards.rs` (105L), `clipboards/wav_and_offset.rs` (80L) |
| **Wave 143** | `R2.390` | `crates/core/tests/diagnostics_panel.rs` | 167L | 4 | `diagnostics_panel.rs` (103L), `diagnostics_panel/repairs.rs` (80L) |
| **Wave 144** | `R2.391` | `crates/core/tests/shortcut_sets.rs` | 167L | 13 | `shortcut_sets.rs` (120L), `shortcut_sets/keyboard.rs` (59L) |
| **Wave 144** | `R2.392` | `crates/core/tests/f2_soundcraft_vectors.rs` | 166L | 4 | `f2_soundcraft_vectors.rs` (113L), `f2_soundcraft_vectors/effects_cases.rs` (68L) |
| **Wave 144** | `R2.393` | `crates/core/src/view/selection/selection_tests.rs` | 165L | 13 | `selection_tests.rs` (70L), `selection_tests/interactions.rs` (103L) |
| **Wave 144** | `R2.394` | `crates/core/tests/issue1009_open_into_rate.rs` | 164L | 5 | `issue1009_open_into_rate.rs` (129L), `issue1009_open_into_rate/cases.rs` (49L) |
| **Wave 145** | `R2.395` | `crates/core/tests/g2_noise_reduction.rs` | 163L | 4 | `g2_noise_reduction.rs` (127L), `g2_noise_reduction/threshold.rs` (49L) |
| **Wave 145** | `R2.396` | `crates/core/tests/shortcut_overrides.rs` | 161L | 11 | `shortcut_overrides.rs` (83L), `shortcut_overrides/persistence.rs` (88L) |

3. **Remaining Workspace Files `> 160` Lines (`3` total)**:
   - `apps/wavcraft/src/app.rs` (`18,119`L): UI shell & state monolith queued sequentially as `R1.1`–`R1.9`.
   - `crates/core/tests/noise.rs` (`299`L): pinned intact per `tools/checks/971-stft-duplicate.sh`.
   - `apps/wavcraft/src/win_acl.rs` (`177`L): Windows-only `#![allow(unsafe_code)]` DACL helper.

4. **Verification Gate Summary (Waves 136–145)**:
   - `cargo fmt --all -- --check`: PASS.
   - `cargo clippy --locked -p wavcraft-core --all-targets -- -D warnings`: PASS (full `--workspace` clippy blocked in container by missing `alsa.pc` / `libasound2-dev` for `alsa-sys v0.4.0`; zero files changed outside `wavcraft-core`).
   - `cargo test --locked -p wavcraft-core --lib --quiet`: `1,169` passed, `0` failed, `0` ignored.
   - Integration tests (`28` binaries covering all decomposed `crates/core/tests/*.rs` suites): Train 1 `146` passed, `0` failed (`16` binaries); Train 2 `90` passed, `0` failed (`12` binaries).
   - `python3 tools/notices.py --check`: PASS (`591` libraries, all licences allowed, notices current).
   - `node --test tools/abx/abx.test.js`: PASS (`14` pass, `0` fail).
   - `bash tools/checks/1003-panels-doc-lists-tools.sh`: PASS.
