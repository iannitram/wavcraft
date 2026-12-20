# `docs/code-map.md` & `ROADMAP.md` 2026-12-20 Wave 1–80 Audit Delta (`main` at `a49d8d64`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `a49d8d64` (after merging **54** green Stage-R PRs, including the 20 merged `17/17` green PRs on `2026-12-20`) plus the stacked **Waves 64–80** module-decomposition train (`#2102`–`#2103`, `#2105`–`#2114`, `#2116`–`#2120`: `R1.95`–`R1.128`, `R2.151`–`R2.184`):

1. **Workspace & Codemap Totals (at tip of Wave 80, `train/2026-12-20-w80`)**:
   - `630` top-level codemap rows (`378` in `Files by area` + `252` in `Tests`), covering **`1,557 / 1,557`** `.rs` files in `crates/` and `apps/` (`186,673` lines across 6 workspace crates; **`1,303 / 1,557` = 83.7%** at `<= 160` lines, `254` remaining `> 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`951` `.rs` files / `112,989` lines / `738` `<= 160L`), `apps/wavcraft` (`527` `.rs` files / `63,480` lines / `507` `<= 160L`), `crates/testkit` (`31` `.rs` files / `3,730` lines / `22` `<= 160L`), `crates/craft-log` (`26` `.rs` files / `3,369` lines / `20` `<= 160L`), `crates/automation` (`20` `.rs` files / `2,846` lines / `14` `<= 160L`), `crates/craft-stage` (`2` `.rs` files / `259` lines / `2` `<= 160L`).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.

2. **54 Merged Green PRs Reflected on `main` (`a49d8d64`)**:
   - **20 Merged `17/17` Green PRs (2026-12-20 Cycle 2)**:
     - **Stacked Waves 61–63**: `#2099` (`Wave 61`: `R1.89`, `R1.90`, `R2.145`, `R2.146`), `#2100` (`Wave 62`: `R1.91`, `R1.92`, `R2.147`, `R2.148`), `#2101` (`Wave 63`: `R1.93`, `R1.94`, `R2.149`, `R2.150`).
     - **Docs Sync**: `#2104` (codemap delta, Stage R roadmap, and handoff through Wave 70).
     - **UI Standalone Splits (`apps/wavcraft/src/`)**: `#2008` (`R1.62` `noise_reduction_ui/`), `#2010` (`R1.64` `faces/`), `#2018` (`R1.67` `recording/status/`), `#2019` (`R1.68` `player/read_ahead/`).
     - **Core Standalone Splits (`crates/core/src/`)**: `#2009` (`R2.81` `effects/dynamics/`), `#2017` (`R2.86` `effects/factory_presets/dynamics/`), `#2021` (`R2.85` `effects/factory_presets/filters/`), `#2047` (`R2.105` `io/channel_mask/`), `#2048` (`R2.104` `transport/plan/`), `#2049` (`R2.107` `effects/deesser/`), `#2050` (`R2.106` `dsp/convolution/`), `#2071` (`R2.124` `multitrack/automation/`), `#2073` (`R2.121` `view/spectral/`), `#2080` (`R2.129` `markers/codec/`), `#2083` (`R2.128` `noise/`), `#2086` (`R2.132` `presets/`).
   - **34 Previously Merged Green PRs (2026-12-19 & 2026-12-20 Cycle 1)**:
     - `#2090` (hosted `macos-latest`), `#2098` (`R0.2` UI slice/math guards), `#2097` (`R2.84` `cut_edges/`), `#2096` (Wave 60 docs), `#2091`–`#2095` (Waves 56–60), `#2020` (`R2.87` `io/containers/`), `#2062` (`R2.108` `spectrogram/overview/`), `#2063` (`R2.113` `effects/graphic_eq/`), `#2082` (`R2.127` `diagnostics/silence/`), and `#2051`–`#2053`, `#2064`–`#2070`, `#2072`, `#2074`–`#2079`, `#2081`, `#2084`, `#2087`, `#2088`.

3. **Waves 64–70 Open Train (Fixed & Retargeted to `main`: `#2102` → `#2103` → `#2105`–`#2109`)**:
   - Restored core protocol doc header (`TOKEN`, `STATE`, `OPEN_PICK`, `OPEN_ANSWER`, `PANELS`) into `apps/wavcraft/src/control/mod.rs` (51L) with extended commands in `control/protocol_editor.rs` (65L) across `w64`–`w70`, satisfying `tools/checks/1003-panels-doc-lists-tools.sh` and `issue366_tests`.
   - **Wave 64 (`#2102`)**: `R1.95` `control/`, `R1.96` `video/panel/`, `R2.151` `effects/eq/parametric/`, `R2.152` `xmp/xml/`.
   - **Wave 65 (`#2103`)**: `R1.97` `transcript_run/worker/`, `R1.98` `effect_dialog/state/`, `R2.153` `sesx/xml_read/track/`, `R2.154` `multitrack/clip_ops/audio/`.
   - **Wave 66 (`#2105`)**: `R1.99` `parametric_eq_ui/bands/`, `R1.100` `multitrack_ui/menu/undo/`, `R2.155` `sesx/`, `R2.156` `crates/testkit/src/generators/`.
   - **Wave 67 (`#2106`)**: `R1.101` `multitrack_ui/lanes/`, `R1.102` `multitrack_ui/header/track/`, `R2.157` `crates/automation/src/`, `R2.158` `diagnostics/declick/detect/`.
   - **Wave 68 (`#2107`)**: `R1.103` `mt_rack/insert_editor/`, `R1.104` `theme/tests/`, `R2.159` `doc/history/`, `R2.160` `crates/craft-stage/src/`.
   - **Wave 69 (`#2108`)**: `R1.105` `k4_8_check_fix_tests/`, `R1.106` `l1_19_apply_tests/`, `R2.161` `settings/schema/keys/`, `R2.162` `meta/metadata/`.
   - **Wave 70 (`#2109`)**: `R1.107` `l2_4_panel_tests/`, `R1.108` `m1_6_layout_tests/`, `R2.163` `xmp/`, `R2.164` `multitrack/clip_ops/edit/`.

4. **Waves 71–80 Stacked Train Decompositions (`#2110`–`#2114` & `#2116`–`#2120`, 40 modules → 128 files, all `<= 160` lines)**:
   - Also patched `apps/wavcraft/src/theme/tests.rs` (36L) across `w73`–`w80` (`#2112`–`#2114`, `#2116`–`#2120`) so `ui_sources()` skips split `tests/` and `*_tests/` directories and `tests.rs` files alongside `*_tests.rs`.

| Wave / PR | Step | Module Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 71 (`#2110`)** | `R1.109` | `apps/wavcraft/tests/companion_cli.rs` | `companion_cli.rs`, `companion_cli/{ci_checks,companion_exec_tests,companion_helpers,companion_io_tests,companion_source,release_bundle_tests,release_filters,release_security_tests,yaml_helpers}.rs` |
| **Wave 71 (`#2110`)** | `R1.110` | `apps/wavcraft/tests/cli.rs` | `cli.rs`, `cli/{convert_inspect_tests,flags_and_bits_tests,mcp_tests,run_tests}.rs` |
| **Wave 71 (`#2110`)** | `R2.165` | `crates/core/src/save/api.rs` | `api.rs`, `api/{formats,hooks}.rs` |
| **Wave 71 (`#2110`)** | `R2.166` | `crates/core/src/settings/schema/choices.rs` | `choices.rs`, `choices/{palette,playback}.rs` |
| **Wave 72 (`#2111`)** | `R1.111` | `apps/wavcraft/src/player/render_tests.rs` | `render_tests.rs`, `render_tests/{mute_and_monitor,playback_and_channels,resampler,routing_and_levels}.rs` |
| **Wave 72 (`#2111`)** | `R1.112` | `apps/wavcraft/src/i3_shortcut_help_tests.rs` | `i3_shortcut_help_tests.rs`, `i3_shortcut_help_tests/{edit_cases,menu_order,render,selection_and_view_cases}.rs` |
| **Wave 72 (`#2111`)** | `R2.167` | `crates/core/src/mtrecord/recorder.rs` | `recorder.rs`, `recorder/{fake,writer}.rs` |
| **Wave 72 (`#2111`)** | `R2.168` | `crates/core/src/actions/catalog/types.rs` | `types.rs`, `types/id.rs` |
| **Wave 73 (`#2112`)** | `R1.113` | `apps/wavcraft/src/player/callback_tests.rs` | `callback_tests.rs`, `callback_tests/{concurrency,guards_and_bounds,snapshot_and_restart}.rs` |
| **Wave 73 (`#2112`)** | `R1.114` | `apps/wavcraft/src/check_panel/check_panel_tests.rs` | `check_panel_tests.rs`, `check_panel_tests/{row_layout,run_lifecycle,selection_and_click}.rs` |
| **Wave 73 (`#2112`)** | `R2.169` | `crates/core/src/xmp/edit.rs` | `edit.rs`, `edit/{escape,splice}.rs` |
| **Wave 73 (`#2112`)** | `R2.170` | `crates/core/src/save/writer.rs` | `writer.rs`, `writer/{streams,wav}.rs` |
| **Wave 74 (`#2113`)** | `R1.115` | `apps/wavcraft/src/player/transport_tests.rs` | `transport_tests.rs`, `transport_tests/{live_transport,plan_playback,rack}.rs` |
| **Wave 74 (`#2113`)** | `R1.116` | `apps/wavcraft/src/m2_map_tests.rs` | `m2_map_tests.rs`, `m2_map_tests/{classes_and_markers,finding_pins,wav_fixtures}.rs` |
| **Wave 74 (`#2113`)** | `R2.171` | `crates/testkit/src/bin/wavcraft-edit-bench/` | `main.rs`, `fmt.rs`, `random_phase.rs` |
| **Wave 74 (`#2113`)** | `R2.172` | `crates/core/src/io/open.rs` | `open.rs`, `open/{job,stream}.rs` |
| **Wave 75 (`#2114`)** | `R1.117` | `apps/wavcraft/src/n4_run_script_tests.rs` | `n4_run_script_tests.rs`, `n4_run_script_tests/{errors_and_parity,menu_and_undo,wav_io}.rs` |
| **Wave 75 (`#2114`)** | `R1.118` | `apps/wavcraft/src/l5_5_find_tests.rs` | `l5_5_find_tests.rs`, `l5_5_find_tests/{cursor_tests,highlight_tests,panel_queries}.rs` |
| **Wave 75 (`#2114`)** | `R2.173` | `crates/core/src/sesx/convert.rs` | `convert.rs`, `convert/enums.rs` |
| **Wave 75 (`#2114`)** | `R2.174` | `crates/core/src/convert/engine.rs` | `engine.rs`, `engine/stream.rs` |
| **Wave 76 (`#2116`)** | `R1.119` | `apps/wavcraft/src/recording/tests.rs` | `tests.rs`, `tests/{start_and_monitor,take_meter_and_hint,status_and_clip}.rs` |
| **Wave 76 (`#2116`)** | `R1.120` | `apps/wavcraft/src/a3_mp3_tests.rs` | `a3_mp3_tests.rs`, `a3_mp3_tests/{estimate_save,dialog_window}.rs` |
| **Wave 76 (`#2116`)** | `R2.175` | `crates/core/src/check/scan.rs` | `scan.rs`, `scan/support.rs` |
| **Wave 76 (`#2116`)** | `R2.176` | `crates/core/src/shortcuts/chord.rs` | `chord.rs`, `chord/keys.rs` |
| **Wave 77 (`#2117`)** | `R1.121` | `apps/wavcraft/src/k3_7_pin_tests.rs` | `k3_7_pin_tests.rs`, `k3_7_pin_tests/{map_helpers,control_pin,map_click}.rs` |
| **Wave 77 (`#2117`)** | `R1.122` | `apps/wavcraft/src/l1_12_sidecar_tests.rs` | `l1_12_sidecar_tests.rs`, `l1_12_sidecar_tests/{sidecar_io,export_and_confirm}.rs` |
| **Wave 77 (`#2117`)** | `R2.177` | `crates/core/src/stats/channel_scan.rs` | `channel_scan.rs`, `channel_scan/finish.rs` |
| **Wave 77 (`#2117`)** | `R2.178` | `crates/testkit/src/nr.rs` | `nr.rs`, `nr/{time,tests}.rs` |
| **Wave 78 (`#2118`)** | `R1.123` | `apps/wavcraft/src/n3_mcp_window_tests.rs` | `n3_mcp_window_tests.rs`, `n3_mcp_window_tests/tasks.rs` |
| **Wave 78 (`#2118`)** | `R1.124` | `apps/wavcraft/src/mixer/tests.rs` | `tests.rs`, `tests/{fader_pan,routing_control}.rs` |
| **Wave 78 (`#2118`)** | `R2.179` | `crates/core/src/effects/modulation/chorus_effect.rs` | `chorus_effect.rs`, `chorus_effect/runtime.rs` |
| **Wave 78 (`#2118`)** | `R2.180` | `crates/core/src/dither.rs` | `dither.rs`, `dither/ditherer.rs` |
| **Wave 79 (`#2119`)** | `R1.125` | `apps/wavcraft/src/pr4_parity_tests.rs` | `pr4_parity_tests.rs`, `pr4_parity_tests/{rack_and_eq,multitrack_and_hud}.rs` |
| **Wave 79 (`#2119`)** | `R1.126` | `apps/wavcraft/src/e1_2_fade_handle_tests.rs` | `e1_2_fade_handle_tests.rs`, `e1_2_fade_handle_tests/{fade_drag,dock_boundary}.rs` |
| **Wave 79 (`#2119`)** | `R2.181` | `crates/core/src/timepitch/fit.rs` | `fit.rs`, `fit/types.rs` |
| **Wave 79 (`#2119`)** | `R2.182` | `crates/core/src/dsp/phaser.rs` | `phaser.rs`, `phaser/{tests,edge_tests}.rs` |
| **Wave 80 (`#2120`)** | `R1.127` | `apps/wavcraft/src/h2_7_double_click_tests.rs` | `h2_7_double_click_tests.rs`, `h2_7_double_click_tests/{double_click,marker_type}.rs` |
| **Wave 80 (`#2120`)** | `R1.128` | `apps/wavcraft/src/c4_spectral_app_tests.rs` | `c4_spectral_app_tests.rs`, `c4_spectral_app_tests/spectral_effects.rs` |
| **Wave 80 (`#2120`)** | `R2.183` | `crates/core/src/multitrack/clip_ops/render_prep.rs` | `render_prep.rs`, `render_prep/overlap.rs` |
| **Wave 80 (`#2120`)** | `R2.184` | `crates/core/src/settings/multitrack.rs` | `multitrack.rs`, `multitrack/io.rs` |

5. **Active Waves 81–85 Swarm (`train/2026-12-20-w81` .. `train/2026-12-20-w85`, 20 modules)**:
   - **Wave 81**: `R1.129` (`l4_4_fillers_tests`), `R1.130` (`transcript_panel/finder_tests`), `R2.185` (`check/list`), `R2.186` (`effects/delay`)
   - **Wave 82**: `R1.131` (`k3_4_check_nav_tests`), `R1.132` (`files/tests`), `R2.187` (`mix/band_plan`), `R2.188` (`effects/eq/common`)
   - **Wave 83**: `R1.133` (`l2_6_lane_tests`), `R1.134` (`issue1594_tests`), `R2.189` (`actions/editor_edit`), `R2.190` (`convert/settings`)
   - **Wave 84**: `R1.135` (`h2_8_typed_cell_tests`), `R1.136` (`l4_4_fix_tests`), `R2.191` (`meters/phase`), `R2.192` (`save/mp3`)
   - **Wave 85**: `R1.137` (`video/tests`), `R1.138` (`markers_panel/tests`), `R2.193` (`effects/pitch_saturate`), `R2.194` (`effects/phase_correction`)
