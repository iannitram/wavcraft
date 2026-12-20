# `docs/code-map.md` & `ROADMAP.md` 2026-12-19..20 Wave 1–70 Audit Delta (`main` at `c1c780c6`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `c1c780c60819b3c02dc1139ae4f43a17142686e7` (after merging 34 green PRs across 2026-12-19..20 including `R0.2` `#2098`, `R2.84` `#2097`, Waves 56–60 `#2091`–`#2096`, `#2020`, `#2062`, `#2082`, and `#2063`) plus the stacked **Waves 61–70** module-decomposition trains (`#2099`–`#2103`, `#2105`–`#2109`, `R1.89`–`R1.108`, `R2.145`–`R2.164`):

1. **Workspace & Codemap Totals (at tip of `main` + Wave 70)**:
   - `630` total codemap rows (`378` in `Files by area` + `252` in `Tests`), covering `1,480 / 1,480` `.rs` files in `crates/` and `apps/` (`186,127` lines across 6 workspace crates, `1,189 / 1,480` = `80.3%` `<= 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`937` `.rs` files / `112,974` lines), `apps/wavcraft` (`468` `.rs` files / `63,017` lines), `crates/testkit` (`27` `.rs` files / `3,662` lines), `crates/craft-log` (`26` `.rs` files / `3,369` lines), `crates/automation` (`20` `.rs` files / `2,846` lines), `crates/craft-stage` (`2` `.rs` files / `259` lines).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.
2. **34 Merged Green PRs Reflected on `main` (`c1c780c6`)**:
   - **CI & Safety (`Stage R0`)**: `#2090` (`#2089`) restored GitHub-hosted `macos-latest` runners across `.github/workflows/check.yml` and `.github/workflows/release.yml` (17/17 checks green); **`#2098` (`R0.2`, replacing `#1844`)** guarded all 24 bespoke effect parameter slice bounds, degenerate `response_graph` axes, and empty-peak / non-finite-gain multitrack clip rendering (`14/17` green, `11/11` Win+Linux, `0` failures).
   - **Waves 56–60 & Wave 60 Docs**: `#2091` (`Wave 56`), `#2092` (`Wave 57`), `#2093` (`Wave 58`), `#2094` (`Wave 59`), `#2095` (`Wave 60`), `#2096` (Wave 60 codemap/roadmap refresh).
   - **UI (`apps/wavcraft/src/`)**: `#2067` (`R1.76` `recording/monitor/`), `#2069` (`R1.77` `fade_drag/`), `#2081` (`R1.78` `notices/`).
   - **Workspace/Core (`crates/`)**: `#2097` (`R2.84` `cut_edges/`), `#2020` (`R2.87` `io/containers/`), `#2051` (`R2.109` `store/packs/`), `#2052` (`R2.110` `record/format/`), `#2053` (`R2.111` `multitrack/media/`), `#2062` (`R2.108` `spectrogram/overview/`), `#2063` (`R2.113` `effects/graphic_eq/`), `#2064` (`R2.112` `export/`), `#2065` (`R2.114` `transcript/models/`), `#2066` (`R2.115` `mixer_sections/`), `#2068` (`R2.120` `crates/automation/src/mcp/`), `#2070` (`R2.116` `settings/io/`), `#2072` (`R2.122` `save/headers/`), `#2074` (`R2.123` `doc/edit/piece_build/`), `#2075` (`R2.119` `crates/automation/src/headless/`), `#2076` (`R2.117` `doc/edit/ops/`), `#2077` (`R2.118` `doc/edit/types/`), `#2078` (`R2.125` `view/amplitude/`), `#2079` (`R2.126` `crates/craft-log/src/stall/`), `#2082` (`R2.127` `diagnostics/silence/`), `#2084` (`R2.130` `panels/registry/`), `#2087` (`R2.131` `spectral_dirty/`), `#2088` (`R2.134` `store/cache/`).
3. **Waves 56–60 Merged Train Decompositions (`20` leaf `.rs` files → `84` focused submodules, all `<= 160` lines)**:
   - **Wave 56 (`#2091`)**: `R1.79` (`multitrack_ui/menu/dialogs/`), `R1.80` (`multitrack_ui/clips/drag/`), `R2.135` (`statusbar/`), `R2.136` (`stft/`).
   - **Wave 57 (`#2092`)**: `R1.81` (`parametric_eq_ui/graph/`), `R1.82` (`multitrack_ui/menu/edit_cmds/`), `R2.137` (`effects/echo/`), `R2.138` (`effects/preview/`).
   - **Wave 58 (`#2093`)**: `R1.83` (`multitrack_ui/menu/context/`), `R1.84` (`multitrack_ui/clips/lane/`), `R2.139` (`dsp/flanger/`), `R2.140` (`autosave/recover/`).
   - **Wave 59 (`#2094`)**: `R1.85` (`markers_panel/ui/`), `R1.86` (`freq_panel/panel/`), `R2.141` (`transcript/filler/`), `R2.142` (`mix/downmix/`).
   - **Wave 60 (`#2095`)**: `R1.87` (`player/output/`), `R1.88` (`multitrack_ui/menu/types/`), `R2.143` (`actions/editor_effects/`), `R2.144` (`multitrack/split/`).

## Updated `docs/code-map.md` Header & Counts

# Code map

Describes `main` (`c1c780c6`) and the 2026-12-20 Stage R decomposition trains (`R1.1`–`R1.108`, `R2.1`–`R2.164`): refreshed from `112beaa` (2026-12-09) and the `75e5d6d` (2026-12-17) audit delta to document the 14 newly added module/test rows (`apps/wavcraft/src/app/check_fix/`, `e1_2_fade_handle_tests.rs`, `h2_8_typed_cell_tests.rs`, `k3_7_pin_tests.rs`, `k4_8_check_fix_tests/`, `l1_19_apply_tests/`, `l1_19_unknown_shift_tests.rs`, `l2_4_panel_tests/`, `l5_5_find_tests.rs`, `s5_6_recovery_roots_tests.rs`, `crates/core/tests/episode_check_fix.rs`, `flac_craft_audio.rs`, `g3_aes_preset.rs`, and `crates/testkit/tests/m2_episode_map_bench.rs`), add the 5 extracted `crates/core/src/check/{dc,export,scan,true_peak,types}.rs` rows, remove deleted `apps/wavcraft/src/reveal.rs`, update every decomposed `.rs` entry to its module directory (`path/`), refresh the `apps/wavcraft/src/app.rs` line-range table (17,841 lines), sync the CI workflows table (GitHub-hosted `macos-latest` restored by `#2090` / `#2089`, 90-minute `test` timeout `#1847` / `#1842`, and `whisper` CI legs), update the `craft-mp3` pin to `f7711be`, and recount every table row. What is built and what remains per v1 item: [ROADMAP.md](../ROADMAP.md). To find the code for a roadmap step, start at the Index by v1 item below. Update this file in the same pull request as any change that adds, removes, renames or rewires a file.

**Counts** (recounted row by row on 2026-12-20 across Waves 1–70 + `#2020`/`#2062`/`#2082`/`#2063`/`#2097`/`#2098`): 630 files and module directories described, 378 in the file tables and 252 in Tests (covering 1,480 / 1,480 `.rs` files in `crates/` and `apps/`, 0 missing, 0 ghost rows). The file-table rows are 225 present, wired, 118 present, core only, 30 present, out of v1, 0 stub, 0 dead code (`apps/wavcraft/src/reveal.rs` removed in `R0.5`), and 5 whose status reads only present.

---

## Waves 61–70 Stacked Trains (`#2099`–`#2103`, `#2105`–`#2109`) & Active Waves 71–75 Swarm (2026-12-20)

### Merged, Rebased & Synced PRs
- `#2097` (`R2.84`: `crates/core/src/cut_edges.rs` + `crates/core/src/cut_edges/{reach,snap,tests}.rs`): **MERGED** into `main` (replaced conflicted `#2012`).
- `#2098` (`R0.2`: `apps/wavcraft/src/effect_bodies.rs` + `apps/wavcraft/src/multitrack_ui/clips/{mod,peaks,unit_tests}.rs`): **MERGED** into `main` (replaced conflicted `#1844`).
- All 17 older cancelled-CI split PRs (`#2008`–`#2010`, `#2017`–`#2019`, `#2021`, `#2047`–`#2050`, `#2071`, `#2073`, `#2080`, `#2083`, `#2085`, `#2086`) synced onto current `main` (`macos-latest` + 90m Windows timeout, `0` failed checks).

### Waves 61–70 Decomposed Modules (`train/2026-12-20-w61` .. `train/2026-12-20-w70`, `#2099`–`#2103` & `#2105`–`#2109`, `1,480` `.rs` files / `186,127` lines)

| Wave | Step | Module Directory / Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 61** (`#2099`) | `R1.89` | `apps/wavcraft/src/parametric_eq_ui/` | `mod.rs` (132L), `presets.rs` (70L), `controls.rs` (104L) |
| **Wave 61** (`#2099`) | `R1.90` | `apps/wavcraft/src/multitrack_ui/menu/session_cmds/` | `mod.rs` (89L), `selection.rs` (75L), `media.rs` (130L) |
| **Wave 61** (`#2099`) | `R2.145` | `crates/core/src/transcript.rs` + `transcript/` | `transcript.rs` (32L), `types.rs` (81L), `shift.rs` (96L), `json.rs` (59L), `edit.rs` (129L), `io.rs` (43L) |
| **Wave 61** (`#2099`) | `R2.146` | `crates/core/src/cd/` | `mod.rs` (25L), `types.rs` (147L), `layout.rs` (148L), `export.rs` (114L) |
| **Wave 62** (`#2100`) | `R1.91` | `apps/wavcraft/src/freq_panel/plot/` | `mod.rs` (93L), `axis.rs` (83L), `curve.rs` (60L) |
| **Wave 62** (`#2100`) | `R1.92` | `apps/wavcraft/src/rack_panel/ui/` | `mod.rs` (113L), `slot.rs` (102L) |
| **Wave 62** (`#2100`) | `R2.147` | `crates/core/src/document/` | `mod.rs` (78L), `open.rs` (144L), `update.rs` (69L), `properties.rs` (96L), `waveform.rs` (55L) |
| **Wave 62** (`#2100`) | `R2.148` | `crates/core/src/store/` | `mod.rs` (87L), `inner.rs` (79L), `options.rs` (28L), `open.rs` (150L), `query.rs` (67L) |
| **Wave 63** (`#2101`) | `R1.93` | `apps/wavcraft/src/check_panel/run/` | `mod.rs` (138L), `worker.rs` (51L), `refresh.rs` (56L) |
| **Wave 63** (`#2101`) | `R1.94` | `apps/wavcraft/src/player/state/shared/` | `mod.rs` (88L), `ops.rs` (135L) |
| **Wave 63** (`#2101`) | `R2.149` | `crates/core/src/settings/schema/model/` | `mod.rs` (156L), `defaults.rs` (91L), `accessors.rs` (80L), `presets.rs` (51L) + `issue1005_apply_to_spectrogram.rs` |
| **Wave 63** (`#2101`) | `R2.150` | `crates/core/src/actions/editor/dispatch/` | `mod.rs` (74L), `edits.rs` (137L), `markers.rs` (87L), `passthrough.rs` (122L) |
| **Wave 64** (`#2102`) | `R1.95` | `apps/wavcraft/src/control/` | `mod.rs` (15L), `protocol_editor.rs` (97L), `protocol_session.rs` (91L) |
| **Wave 64** (`#2102`) | `R1.96` | `apps/wavcraft/src/video/panel/` | `mod.rs` (85L), `ui.rs` (93L), `waiters.rs` (29L) |
| **Wave 64** (`#2102`) | `R2.151` | `crates/core/src/effects/eq/parametric/` | `mod.rs` (95L), `params.rs` (53L), `coeffs.rs` (104L), `presets.rs` (80L) |
| **Wave 64** (`#2102`) | `R2.152` | `crates/core/src/xmp/xml/` | `mod.rs` (94L), `cursor.rs` (118L), `element.rs` (107L) |
| **Wave 65** (`#2103`) | `R1.97` | `apps/wavcraft/src/transcript_run/worker/` | `mod.rs` (123L), `download.rs` (78L) + `apps/wavcraft/tests/l1_18_wiring.rs` |
| **Wave 65** (`#2103`) | `R1.98` | `apps/wavcraft/src/effect_dialog/state/` | `mod.rs` (56L), `constructors.rs` (69L), `accessors.rs` (77L) |
| **Wave 65** (`#2103`) | `R2.153` | `crates/core/src/sesx/xml_read/track/` | `mod.rs` (129L), `clip.rs` (105L), `components.rs` (63L) |
| **Wave 65** (`#2103`) | `R2.154` | `crates/core/src/multitrack/clip_ops/audio/` | `mod.rs` (6L), `bounce.rs` (138L), `loudness.rs` (68L), `media.rs` (94L) |
| **Wave 66** (`#2105`) | `R1.99` | `apps/wavcraft/src/parametric_eq_ui/bands.rs` + `bands/` | `bands.rs` (115L), `cells.rs` (99L) |
| **Wave 66** (`#2105`) | `R1.100` | `apps/wavcraft/src/multitrack_ui/menu/undo.rs` + `undo/` | `undo.rs` (109L), `actions.rs` (101L) |
| **Wave 66** (`#2105`) | `R2.155` | `crates/core/src/sesx/` | `mod.rs` (81L), `test_fixture.rs` (94L), `tests.rs` (118L) |
| **Wave 66** (`#2105`) | `R2.156` | `crates/testkit/src/generators.rs` + `generators/` | `generators.rs` (11L), `tone_gen.rs` (124L), `long_gen.rs` (120L), `speech_gen.rs` (62L) |
| **Wave 67** (`#2106`) | `R1.101` | `apps/wavcraft/src/multitrack_ui/lanes/` | `mod.rs` (134L), `layout.rs` (52L) |
| **Wave 67** (`#2106`) | `R1.102` | `apps/wavcraft/src/multitrack_ui/header/track.rs` + `track/` | `track.rs` (103L), `name_row.rs` (72L) |
| **Wave 67** (`#2106`) | `R2.157` | `crates/automation/src/` | `lib.rs` (32L), `request.rs` (82L), `save_args.rs` (81L), `save_tokens.rs` (93L) |
| **Wave 67** (`#2106`) | `R2.158` | `crates/core/src/diagnostics/declick/detect.rs` + `detect/` | `detect.rs` (136L), `pulse.rs` (142L) |
| **Wave 68** (`#2107`) | `R1.103` | `apps/wavcraft/src/mt_rack/insert_editor.rs` + `insert_editor/` | `insert_editor.rs` (80L), `widgets.rs` (88L) |
| **Wave 68** (`#2107`) | `R1.104` | `apps/wavcraft/src/theme/tests.rs` + `tests/` | `tests.rs` (34L), `palette_and_switching.rs` (86L), `metrics_defaults.rs` (148L), `large_and_fallback.rs` (45L), `inline_colours.rs` (78L), `inline_sizes.rs` (118L) |
| **Wave 68** (`#2107`) | `R2.159` | `crates/core/src/doc/history/` | `mod.rs` (126L), `accounting.rs` (71L), `queries.rs` (92L) |
| **Wave 68** (`#2107`) | `R2.160` | `crates/craft-stage/src/` | `lib.rs` (134L), `tests.rs` (124L) |
| **Wave 69** (`#2108`) | `R1.105` | `apps/wavcraft/src/k4_8_check_fix_tests.rs` + `k4_8_check_fix_tests/` | `k4_8_check_fix_tests.rs` (76L), `support.rs` (102L), `core_fixes.rs` (122L), `guards_and_cancel.rs` (118L), `staleness_and_limits.rs` (102L) |
| **Wave 69** (`#2108`) | `R1.106` | `apps/wavcraft/src/l1_19_apply_tests.rs` + `l1_19_apply_tests/` | `l1_19_apply_tests.rs` (115L), `support.rs` (123L), `shift_folding.rs` (102L), `history_ordering.rs` (68L), `unreachable_step.rs` (94L) |
| **Wave 69** (`#2108`) | `R2.161` | `crates/core/src/settings/schema/keys.rs` + `keys/` | `keys.rs` (114L), `names.rs` (97L), `defaults.rs` (72L) |
| **Wave 69** (`#2108`) | `R2.162` | `crates/core/src/meta/metadata.rs` + `metadata/` | `metadata.rs` (94L), `fields.rs` (85L), `set.rs` (99L) |
| **Wave 70** (`#2109`) | `R1.107` | `apps/wavcraft/src/l2_4_panel_tests.rs` + `l2_4_panel_tests/` | `l2_4_panel_tests.rs` (114L), `geometry.rs` (118L), `click_and_wrap.rs` (111L), `select_and_drag.rs` (101L) |
| **Wave 70** (`#2109`) | `R1.108` | `apps/wavcraft/src/m1_6_layout_tests.rs` + `m1_6_layout_tests/` | `m1_6_layout_tests.rs` (85L), `frame_probe.rs` (68L), `dock_zones.rs` (105L), `window_and_panes.rs` (118L), `restore_layout.rs` (45L) |
| **Wave 70** (`#2109`) | `R2.163` | `crates/core/src/xmp/` | `mod.rs` (129L), `packet.rs` (115L) |
| **Wave 70** (`#2109`) | `R2.164` | `crates/core/src/multitrack/clip_ops/edit.rs` + `edit/` | `edit.rs` (137L), `clipboard.rs` (115L) |

### Active Waves 71–75 Swarm (`train/2026-12-20-w71` .. `train/2026-12-20-w75`)
- **Wave 71**: `R1.109` (`apps/wavcraft/tests/companion_cli`), `R1.110` (`apps/wavcraft/tests/cli`), `R2.165` (`crates/core/src/save/api`), `R2.166` (`crates/core/src/settings/schema/choices`)
- **Wave 72**: `R1.111` (`apps/wavcraft/src/player/render_tests`), `R1.112` (`apps/wavcraft/src/i3_shortcut_help_tests`), `R2.167` (`crates/core/src/mtrecord/recorder`), `R2.168` (`crates/core/src/actions/catalog/types`)
- **Wave 73**: `R1.113` (`apps/wavcraft/src/player/callback_tests`), `R1.114` (`apps/wavcraft/src/check_panel/check_panel_tests`), `R2.169` (`crates/core/src/xmp/edit`), `R2.170` (`crates/core/src/save/writer`)
- **Wave 74**: `R1.115` (`apps/wavcraft/src/player/transport_tests`), `R1.116` (`apps/wavcraft/src/m2_map_tests`), `R2.171` (`crates/testkit/src/bin/wavcraft-edit-bench`), `R2.172` (`crates/core/src/io/open`)
- **Wave 75**: `R1.117` (`apps/wavcraft/src/n4_run_script_tests`), `R1.118` (`apps/wavcraft/src/l5_5_find_tests`), `R2.173` (`crates/core/src/sesx/convert`), `R2.174` (`crates/core/src/convert/engine`)
