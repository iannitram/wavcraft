# WavCraft Stage R, Tracker Reconciliation & Post-1.0 Roadmap (2026-12-17 Audit)

Updated 2026-12-20 across Waves 1–80 (originally audited at `main` `75e5d6d`, 2026-12-17). Through `main` at `a49d8d64` (**54** merged green Stage-R PRs, including CI timeout `#1842`/`#1847`, hosted `macos-latest` `#2089`/`#2090`, `R0.2` UI slice/math guards `#2098`, `R2.84` `cut_edges` `#2097`, Waves 56–63 `#2091`–`#2095` & `#2099`–`#2101`, and 16 standalone splits `#2008`–`#2086`) plus the stacked **Waves 64–80** PR train (`#2102`–`#2103`, `#2105`–`#2114`, `#2116`–`#2120`: `R1.95`–`R1.128`, `R2.151`–`R2.184`), 119 UI module splits (`R1.10`–`R1.128`) and 184 Core/Workspace module splits (`R2.1`–`R2.184`) are decomposed into focused `<= 160`-line submodules (`1,557` `.rs` files / `186,673` lines across `crates/` and `apps/`, **`83.7%` `<= 160` lines** on `train/2026-12-20-w80`), with **Waves 81–85** (`R1.129`–`R1.138`, `R2.185`–`R2.194`) active next. This companion document holds the full Stage R and post-1.0 additions for `ROADMAP.md` alongside `docs/code-map-2026-12-19-delta.md` and `handoff.md`.

Inline edits also applied in the 2026-12-17 roadmap pass:
- Back-linked 9 newly filed `1.0` issues (`#1726`–`#1732`, `#1735`, `#1736`) onto their matching roadmap items.
- Added the previously unlinked `1.0` bug `#1590` ("3-hour waveform edit redraw takes 4.4 s on M1 (`<= 500 ms` target)") as step `B2.9` under B2 (`B2` complete count adjusted; duplicate `#1581` flagged for closure).
- Flagged stale `1.0` issues `#38` (`G3` already complete) and `#60` (`S5.8` answered & merged) for immediate closure.
- Updated `S5.2` (`#1695`) to note that `.github/workflows/release.yml` builds all 3 platform bundles on `main`, leaving only the `--features whisper` build flag (`R0.1`).

**75 items** (v1.md's 74 plus L0, the speech-to-text choice)**:** complete 25 · built, check not recorded 25 · partial 25 · not started 0.

**125 steps remain for 1.0** (113 under the v1 items, plus Stage 5b's 3 ship-readiness steps and Stage 6's 9 design-pass steps)**:** 87 easy, 31 medium, 7 hard. 47 are proved by a script, 78 by hand (42 of those only by me). 28 steps were finished by the train 2026-12-09 (#1738) and train b, and 11 more merged later the same day (`main` at `112beaa`): `L1.17`, `L1.18`, `L1.20`, `L2.6`, `L4.4`, `M1.3`, `M2.7`, `K5.6`, `S5.1`, `S5.4` and `S5.8`; their rows are gone. Five more steps moved without finishing: `L1.19` (its core half), `M1.4` (code merged, its by-hand look left), `S5.6` (the worker count only), `A3.7` (headless dialog tests recorded) and `H2.8` (part A, the `MARKER type` control verb). Open issues on GitHub at `75e5d6d` (2026-12-17): **461 total** (**71** on milestone `1.0`, down from 113 on 2026-12-09; **384** on milestone `After 1.0`; **6** unmilestoned: `#1337`, `#1555`, `#1630`, `#1631`, `#1708`, `#1842`), with **1 open pull request** (`#1836` for `K4.5` / `#1668`). Stage R adds hardening, refactor, and annotation waves (`R0.1`–`R3.5`) from the 2026-12-17 codebase audit. Six Horizon feature groups (`P1` to `P6`, 13 steps) are organized under Stage 7 below pending owner ruling Q13, followed by Stages 8–9 for `After 1.0` Audition parity.

| Stage | Items | Complete | Steps left | Done when |
|---|---|---|---|---|
| Stage 0: Foundations | 4 | 4 | 0 | **Done.** `cargo test` runs on all three systems. |
| Stage 1: Open, see, play | 19 | 12 | 9 | a three-hour stereo WAV opens in a moment, plays without a glitch, and zooms to a single sample. |
| Stage 2: Cut, undo, save | 20 | 5 | 21 | an hour of talk can be cut, crossfaded, normalised, saved and reopened without a click at any join, and a killed process loses nothing. |
| Stage 3: Record and clean | 14 | 3 | 17 | a voice recorded into WavCraft comes out clean and at −16 LUFS with three operations. |
| Stage 4: Podcast tools & polish | 16 | 0 | 62 | a one-hour episode can be cut by its words, checked against the podcast spec in one click, and handed off ready to publish, and an AI assistant can drive the same work over MCP. |
| Stage 5: Platform checks | 2 | 1 | 4 | the app is built, launched and checked by hand on Windows, Linux and the 8 GB Mac, and every hand step in the earlier stages that names a machine is recorded. |
| Stage 5b: Ship and release readiness | - | partial (S5.1, S5.3, S5.4, S5.5, S5.8 done; S5.2 merged on `main`, `--features whisper` build fix left) | 3 (S5.2 build fix, S5.6, S5.7) | release bundles build in CI on all three systems with `--features whisper`, `notices.py --check` and CLI/MCP smoke checks green, and the 3-hour soak passes. |
| Stage 6: Design pass | - | not started | 9 (S6.1 to S6.9), plus the `design-pass` issues the audits file | every panel, menu, dialog, face and state is audited for beauty and function, every `design-pass` issue is closed or moved after 1.0, and I sign off on S6.9 |
| Stage R: Codebase hardening, hotspot refactor & annotations | - | in progress (54 green PRs merged on `main` incl. `R0.2` `#2098`, `R0.3`, `R0.5`, Waves 1–63; Waves 64–80 pushed through `R1.128` & `R2.184`; Waves 81–85 active) | `R0.4`, `R0.6`–`R0.8`, `R1.1`–`R1.9` (`app.rs`), `R1.15` (`effect_bodies.rs`), `R1.129`–`R1.138`, `R2.6` (`multitrack.rs`), `R2.185`–`R2.194`, `R3.1`–`R3.5` | zero CI timeout/whisper build gaps, zero RT/slice/NaN/I7 bugs, all >800L UI and >1,000L core hotspots decomposed, and instructional `///` annotations + `docs/code-map.md` current |

### Critical-path risks & blind spots (found 2026-11-26, status on 2026-12-09)

1. **L0 / Whisper integration risk (`L1.9`):** `craft-asr` is wired in `Cargo.toml`, and `S5.2` release bundles build on Linux, macOS and Windows; `--features whisper` still needs to be enabled in `.github/workflows/release.yml` (`R0.1`).
2. **3-hour spectrogram edit latency (`B2.9` / `#1590`):** deleting a short range on a 3-hour stereo file still takes 4.4 s to rebuild the spectrogram overview on an 8 GB M1 Mac mini versus the 500 ms line.
3. **Whole-file RAM paths in multitrack (`R0.8` / `C322`):** waveform editing streams block-by-block from disk, whereas multitrack clip import/recording still materializes `AudioBuffer`s in RAM until `R0.8` / `T0` (`C322`) lands.

## Stage R: Codebase Hardening, Hotspot Refactor & Instructional Annotations (`R0`–`R3`)

Added 2026-12-17 from the full codebase audit of `main` at `75e5d6d` (`561` `.rs` files, `176,953` lines). Through Wave 80 (`2026-12-20`), the workspace stands at **`1,557` `.rs` files / `186,673` lines (`83.7%` `<= 160` lines)**.

### R0: Build, CI, Real-Time Safety & Bug Fixes (`R0.1`–`R0.8`)

| Step | Size | Kind | Target Files & Line Ranges | Exact Instructions (Do This, Touch Nothing Else) | Verify |
|---|---|---|---|---|---|
| R0.1 | easy | wiring | `.github/workflows/check.yml`, `.github/workflows/release.yml` (L37, L61, L82), `Cargo.toml` (L18–21, L49, L52), `Cargo.lock`, `crates/craft-log/Cargo.toml` (L14), `crates/craft-stage/Cargo.toml` | 1. **[Merged `#1847` & `#2090`]** Raised `timeout-minutes` on `test` job in `check.yml` to `90` and restored hosted `macos-latest`. 2. Add `--features whisper` to the Linux (L37), macOS (`tools/macos/bundle.sh` / L61), and Windows (L82) build steps in `.github/workflows/release.yml` (closes remaining `S5.2`/`#1695` gap). 3. Align `craft-libs` rev in `Cargo.toml` (`craft-audio`, `craft-asr`) with `soundcraft`'s transitive `craft-media` rev so `Cargo.lock` has only one `craft-media` checkout. 4. Update the stale `Cargo.toml:18–21` comment from `e3c5c67` to `1435fd28`. 5. Inherit `version.workspace = true` and `publish.workspace = true` in `crates/craft-log/Cargo.toml` and `crates/craft-stage/Cargo.toml`, and move `craft-stage` into `[workspace.dependencies]`. | `cargo tree -d` shows zero duplicate `craft-media`; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass; `release.yml` includes `--features whisper` on all 3 OSes. |
| R0.2 | easy | state | `apps/wavcraft/src/effect_bodies.rs`, `apps/wavcraft/src/multitrack_ui/clips/` | **[Merged on `main` in `#2098`]** Validated `values.len() >= required_len` across all 24 bespoke effect handlers with fallback to `generic`, guarded degenerate `response_graph` ranges/steps, and guarded empty `peaks` / non-finite `gain_db` in multitrack clip waveform drawing. | Unit tests merged and `17/17` CI green in `#2098`. |
| R0.3 | medium | state | `apps/wavcraft/src/player/` | **[Merged on `main`]** Fixed all 6 RT-safety / panic hazards in `player/` (`chunks_exact`, zero-channel and invalid `device_rate` guards, saturating index math, atomic error state). | Unit tests in `player/callback_tests/` pass across all 3 OSes. |
| R0.4 | easy | pure-fn | `crates/core/src/sesx/`, `convert/`, `view/`, `save/`, `crates/testkit/src/lib.rs`, `mtrecord/`, `peakcache/`, `shortcuts/`, `mtplay/` | Fix all 6 core numeric/safety bugs: 1. `sesx`: require `.is_finite()` on `frame_rate`, `cur_start`, and `cur_dur`. 2. `convert`: reject `!p.is_finite()` on `mix=...` percentages. 3. `view` (`hz_at_fraction`): guard non-positive or non-finite `lo`, `hi`, and non-finite `t`. 4. `save` & `testkit` (`quantize`): guard `!(1..=32).contains(&bits)` before bit-shifting. 5. `mtrecord`, `peakcache`, `shortcuts`: check `fs::metadata(path)?.len()` against explicit max-size caps before `fs::read`. 6. `mtplay` (`SilentPlayer::run`): move `MixEngine` and buffer allocation outside the loop and stop calling `mark_audio_thread()` on a thread that locks a `Mutex`. | Regression unit tests for `NaN`/`Inf`, `bits == 0`/`65`, and oversized-file rejection pass under `cargo test --workspace`. |
| R0.5 | easy | wiring | `apps/wavcraft/src/main.rs`, `effect_preview/`, `transcript_panel/`, `reveal.rs` | **[Merged on `main`]** Removed unused `reveal.rs` and stale `#[allow(dead_code)]` attributes, and updated `docs/code-map.md`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.6 | medium | pure-fn | `crates/core/src/dsp/db.rs` (new), `crates/core/src/dsp/biquad.rs` (new), `crates/core/src/atomic.rs`, `crates/core/src/save/`, `apps/wavcraft/src/theme/` | Consolidate duplicated primitives without behavior change: shared `dsp::db`, shared `f64` `dsp::biquad`, unified `crate::atomic::write_atomic` across temp-file-rename sites, and shared `no_audio()` / `brighten` helpers. | Unit tests for `dsp::db` and `dsp::biquad` pass; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.7 | easy | state | `apps/wavcraft/src/multitrack_ui/`, `apps/wavcraft/src/app.rs`, `crates/core/src/xmp/` | Eliminate hot-loop per-frame and per-element `.clone()` / `.to_vec()` allocations across `multitrack_ui`, `app.rs`, and `xmp`. | `cargo test --workspace` passes; flagged per-frame `.clone()`/`.to_vec()` sites removed. |
| R0.8 | hard | state | `crates/core/src/mtrecord/`, `crates/core/src/multitrack.rs`, `crates/core/src/multitrack/split/`, `crates/core/src/multitrack/clip_ops/`, `crates/core/src/doc/`, `crates/core/src/document/` | Fix AGENTS.md I7 whole-file-in-RAM violations: stream recorded takes, imported multitrack clips, clip-from-document, stereo-to-mono split, and clip bounce/ops through disk-backed `Store` / `SampleSource` handles; delete temporary `DocState::to_audio_buffer` and `Document::audio_buffer`. | `rg "to_audio_buffer" crates/` returns 0 hits; multitrack tests pass with bounded RAM. |

#### R1: UI & App Hotspot Decomposition (`R1.1`–`R1.15`, plus Wave Sub-Splits `R1.16`–`R1.138`)

| Step | Size | Kind | Target Files & Line Ranges | Exact Instructions (Do This, Touch Nothing Else) | Verify |
|---|---|---|---|---|---|
| R1.1 | medium | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/control_dispatch/` | Extract `control_request` and control helpers into `<= 160`-line submodules under `app/control_dispatch/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.2 | medium | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/editor_view/` | Extract `editor`, `navigator`, `pointer_gesture`, HUD, and ruler/marker drawing helpers into `<= 160`-line submodules under `app/editor_view/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.3 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/preferences_ui/` | Extract `PrefPage`, `preferences_dialog`, `preferences_page`, and widget helpers into `<= 160`-line submodules under `app/preferences_ui/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.4 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/menu_bar/` | Extract top menu bar, status bar, and shortcut help builders into `<= 160`-line submodules under `app/menu_bar/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.5 | medium | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/workbench/` | Extract workbench layout, dock zones, dividers, floating windows, and workspace menu into `<= 160`-line submodules under `app/workbench/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.6 | medium | state | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/doc_io/` | Extract open/insert/append/save/export state machines and prompts into `<= 160`-line submodules under `app/doc_io/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.7 | easy | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/actions/` | Extract action dispatch, modal dialogs, and keyboard command pass into `<= 160`-line submodules under `app/actions/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.8 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/{transcript_ui,recording_ui}/` | Extract mic-check, transcript UI handlers, and recording integration methods into `<= 160`-line submodules. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.9 | easy | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/test_mods.rs` | Move `#[cfg(test)] mod *_tests;` declarations into `app/test_mods.rs` preserving exact test paths and counts. | `cargo test -p wavcraft` runs identical test count. |
| R1.10–R1.14 | easy/medium | ui/state | `multitrack_ui/`, `player/`, `multitrack_ui/menu/` | **[Merged on `main`]** Decomposed into `<= 160`-line submodule hierarchies across Waves 1–63. | Merged & `17/17` CI green. |
| R1.15 | easy | ui | `theme/` (**merged**), `recording/` (**merged**), `effect_bodies.rs` (1,285L remaining) | Split `apps/wavcraft/src/effect_bodies.rs` into `effect_bodies/` family submodules (`<= 160` lines each), preserving `R0.2` bounds guards from `#2098`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |

#### R2: Core Engine Hotspot Decomposition (`R2.1`–`R2.8`, plus Wave Sub-Splits `R2.9`–`R2.194`)

- **`R2.1`–`R2.5`, `R2.7`, `R2.8` (`view`, `sesx`, `settings`, `actions`, `save`, `io`, `factory_presets`, `panels`, `record`, `document`, `effects/compressors`, `store`, `multitrack/clip_ops`, `spectrogram`, `doc/edit`, `xmp`):** **Merged on `main`** (with leaf refinements through `R2.184` pushed in Waves 64–80 and `#2085` `compressors/hard_limiter` open in CI).
- **`R2.6` (`crates/core/src/multitrack.rs`, 1,251L remaining):** `multitrack/{media,automation,split,clip_ops,marker_export}` extracted and merged; remaining `multitrack.rs` session/track/bus/mix methods queued for `<= 160`-line submodule extraction.

#### R3: Instructional Code Annotation Sweep (`R3.1`–`R3.5`)

Goal: bring every production function to clear instructional `///` doc comments plus brief inline "why" comments on non-obvious DSP/UI math blocks, and keep `docs/code-map.md` + `docs/code-map-2026-12-19-delta.md` 100% current (`R3.1`–`R3.5`).

#### Stage R Wave Progress Ledger (Updated 2026-12-20)

| Wave Range | UI Steps (Neon) | Core / Workspace Steps (Helium) | Status |
|---|---|---|---|
| **Waves 1–63 + Standalone Splits** | `R0.2` (`#2098`), `R0.3`, `R0.5`, `R1.10`–`R1.94` (incl. `#2008`, `#2010`, `#2018`, `#2019`, `#2067`, `#2069`, `#2081`, `#2091`–`#2095`, `#2099`–`#2101`) | `R2.1`–`R2.150` (incl. `#2009`, `#2017`, `#2020`, `#2021`, `#2047`–`#2053`, `#2062`–`#2066`, `#2068`, `#2070`–`#2080`, `#2082`–`#2084`, `#2086`–`#2088`, `#2097`, `#2099`–`#2101`) | **Merged on `main` (`a49d8d64`, 54 green PRs merged)**; `#2085` (`R2.133` `compressors/hard_limiter`) synced with `main` & running CI (`10/17` green, `0` failures) |
| **Waves 64–70** | `R1.95`–`R1.108` (`control/`, `video/panel/`, `transcript_run/worker/`, `effect_dialog/state/`, `parametric_eq_ui/bands/`, `multitrack_ui/menu/undo/`, `multitrack_ui/lanes/`, `multitrack_ui/header/track/`, `mt_rack/insert_editor/`, `theme/tests/`, `k4_8_check_fix_tests/`, `l1_19_apply_tests/`, `l2_4_panel_tests/`, `m1_6_layout_tests/`) | `R2.151`–`R2.164` (`effects/eq/parametric/`, `xmp/xml/`, `sesx/xml_read/track/`, `multitrack/clip_ops/audio/`, `sesx/`, `testkit/generators/`, `automation/`, `declick/detect/`, `doc/history/`, `craft-stage/`, `settings/schema/keys/`, `meta/metadata/`, `xmp/`, `multitrack/clip_ops/edit/`) | Open in stacked PR train `#2102` → `#2103` → `#2105` → `#2106` → `#2107` → `#2108` → `#2109` (`#2102` retargeted to `main`, `13/17` green, `0` failures) |
| **Waves 71–75** | `R1.109`–`R1.118` (`tests/companion_cli/`, `tests/cli/`, `player/render_tests/`, `i3_shortcut_help_tests/`, `player/callback_tests/`, `check_panel/check_panel_tests/`, `player/transport_tests/`, `m2_map_tests/`, `n4_run_script_tests/`, `l5_5_find_tests/`) | `R2.165`–`R2.174` (`save/api/`, `settings/schema/choices/`, `mtrecord/recorder/`, `actions/catalog/types/`, `xmp/edit/`, `save/writer/`, `wavcraft-edit-bench/`, `io/open/`, `sesx/convert/`, `convert/engine/`) | Open in stacked PR train `#2110` → `#2111` → `#2112` → `#2113` → `#2114` (`theme/tests.rs` `ui_sources` split-test directory skip fix pushed across `w73`–`w75`) |
| **Wave 76 (`#2116`)** | `R1.119` (`recording/tests/`), `R1.120` (`a3_mp3_tests/`) | `R2.175` (`check/scan/`), `R2.176` (`shortcuts/chord/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w76` (`#2116`) |
| **Wave 77 (`#2117`)** | `R1.121` (`k3_7_pin_tests/`), `R1.122` (`l1_12_sidecar_tests/`) | `R2.177` (`stats/channel_scan/`), `R2.178` (`testkit/nr/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w77` (`#2117`) |
| **Wave 78 (`#2118`)** | `R1.123` (`n3_mcp_window_tests/`), `R1.124` (`mixer/tests/`) | `R2.179` (`effects/modulation/chorus_effect/`), `R2.180` (`dither/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w78` (`#2118`) |
| **Wave 79 (`#2119`)** | `R1.125` (`pr4_parity_tests/`), `R1.126` (`e1_2_fade_handle_tests/`) | `R2.181` (`timepitch/fit/`), `R2.182` (`dsp/phaser/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w79` (`#2119`) |
| **Wave 80 (`#2120`)** | `R1.127` (`h2_7_double_click_tests/`), `R1.128` (`c4_spectral_app_tests/`) | `R2.183` (`multitrack/clip_ops/render_prep/`), `R2.184` (`settings/multitrack/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w80` (`#2120`) |
| **Active (`Waves 81–85`)** | `R1.129`–`R1.138` (`l4_4_fillers_tests`, `transcript_panel/finder_tests`, `k3_4_check_nav_tests`, `files/tests`, `l2_6_lane_tests`, `issue1594_tests`, `h2_8_typed_cell_tests`, `l4_4_fix_tests`, `video/tests`, `markers_panel/tests`) | `R2.185`–`R2.194` (`check/list`, `effects/delay`, `mix/band_plan`, `effects/eq/common`, `actions/editor_edit`, `convert/settings`, `meters/phase`, `save/mp3`, `effects/pitch_saturate`, `effects/phase_correction`) | Active 5-wave Neon + Helium + Carbon swarm |

## Stage 7: Horizon Features (`P1`–`P6`, pending Q13)

Per [SPEC.md](SPEC.md) ("A changed Must or Won't sets the approval back to 'not yet'"), these six Horizon feature groups sit after Stage 6 so they cannot block 1.0 unless the owner pulls specific items forward under ruling **Q13**. Each item exploits WavCraft's content-addressed `Block` store (`crates/core/src/store`), `History` shift tracking, RAM spectral overview (`crates/core/src/spectrogram`) and `Episode Check` engine (`crates/core/src/check`).

### P1: Block-Anchored Words (drift-proof, copy-pasteable transcript)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P1.1 | Add optional `WordAnchor` (`BlockId` + frame offset) to `transcript::Word` (backwards-compatible with version 1 JSON sidecars) and resolve/re-anchor across `Channel` block slices in `doc/edit` (`copy`, `paste`, `crop`, `newdoc`). | Integration tests in `crates/core/tests/transcript_edit.rs`: copying a spoken sentence and pasting it at frame 0 or into `Copy to New` carries its words at their exact new frames; Undo/Redo and JSON sidecar round-trip preserve every word. | medium | data-shape | script | L3.3 |  |
| P1.2 | Anchor `TranscriptRun` worker output to block IDs so any cuts, pastes or trims made while Whisper is running resolve cleanly onto the current `DocState` when the worker finishes. | Test in `crates/core/tests/transcript_run.rs`: deleting 10 s and pasting 5 s mid-transcription lands every word within 1 frame of its spoken audio on the edited document. | medium | state | script | P1.1, L1.19 |  |

### P2: Ghost Cuts & Live Edit Audition (strike-through non-destructive rehearsal)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P2.1 | Add `GhostSet` (sorted non-overlapping frame spans + originating word/filler tags) on `DocState`, moving with `Shift` and producing a zero-copy `DocState::without_ghosts(crossfades)` in under 2 ms on a 3-hour file. | Core test: 200 ghost cuts on a 3-hour stereo document build `without_ghosts` in `< 5 ms`, leave `D7` click-free joins on a 1 kHz sine, and survive Undo/Redo. | medium | state | script | L3.3, L4.3 |  |
| P2.2 | Wire Ghost Cuts into the Transcript panel, Filler Finder (`L4.5`), waveform seam markers, and `Player` live `G` audition toggle (`GHOST add|restore|commit|clear|audition` control verbs). | Headless window test: ghosting 3 words shortens virtual playback by their exact frame sum, `G` swaps live playback at the playhead without stopping, `GHOST restore 1` brings word 1 back, and `GHOST commit` records one History step. | medium | ui | script | P2.1, L2.4, L4.5 |  |

### P3: Retake & Flub Finder + Mark While You Talk

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P3.1 | Add pure `transcript::retakes::find_retakes(&Transcript)` detecting fuzzy 3+ word restarts and self-interruptions within 25 s, returning `(flub_range, keeper_range)` pairs, surfaced alongside fillers in `L4.5` and `FILLERS retakes`. | Unit tests on 10 real-world restart patterns: 10/10 expected flub spans returned with zero false positives on clean prose. | medium | pure-fn | script | L3.1, L4.1 |  |
| P3.2 | Support live marker drops (`M` / `F8` and optional double-clap detector) during an active `Recording` (`J1`/`J3`), persisted to `<take>.recording.markers` every second and loaded into `Markers` on `finish_recording` (`J7`) and `recover_take` (`J3`). | Integration test killing a simulated recording after two live marker drops: `recover_take` restores both the audio and both markers at their exact sample frames. | medium | state | script | J1.5, J3.3, H1.3 |  |

### P4: Spectral "Find More Like This" (visual pattern spotter + batch repair)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P4.1 | Add `spectrogram::find_similar(doc, selection, threshold)` using coarse normalized cross-correlation on the `Overview` followed by local STFT cosine refinement, plus batch `run_effect_in_bands` applying a feathered effect across N spectral boxes in one History step. | Synthetic 10-minute speech+noise file with 5 planted 2.4 kHz notification chimes: selecting chime 1 finds all 5 within 20 ms with 0 false positives in under 100 ms, and batch -30 dB attenuate removes all 5 as one Undo step. | medium | pure-fn | script | C4.3, B2.5 |  |
| P4.2 | Add `Find Similar Sounds…` to the spectral right-click menu, `SPECTRAL similar` control verb, and `find_similar_sounds` MCP tool (`crates/automation/src/mcp/`). | Headless window & MCP test: marquee around chime 1 -> `SPECTRAL similar` lists 5 matches, pins them on `EPISODEMAP`, and batch attenuate is reversible by one Undo. | medium | ui | script | P4.1, C4.4, N3.2 |  |

### P5: Comfort Room Tone, Dual-Mono Guard, Natural Pause Rhythm & Show Profiles

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P5.1 | Add `noise::synthesize_room_tone(print, frames, seed)` and an option on `Shorten Pauses` / `Silence` to fill with room tone instead of zeros. | Core test: 5 s synthesized room tone matches the captured room print's band energy within 1 dB, has zero frame-boundary clicks (`D7` step bound), and contains no repeating loop seam. | medium | pure-fn | script | G1.1, D7 |  |
| P5.2 | Add `OneSidedStereo` and `PhaseCancellation` detectors and one-click fixes to `Episode Check` (`crates/core/src/check/`). | Tests in `crates/core/tests/episode_check.rs` and `episode_check_fix.rs` pass. | easy | pure-fn | script | K4.4 |  |
| P5.3 | Add punctuation-aware `filler::natural_pause_cuts` and `.wcshow` Show Profiles bundling Noise Print + Rack + Loudness + MP3 options for UI and `wavcraft polish` CLI/MCP runs. | End-to-end test: saving a `.wcshow` profile and running `wavcraft polish` produces identical cleaned `-16 LUFS` MP3 output headlessly and in the window. | medium | wiring | script | F3.2, G3.1, A3.11, L4.4 |  |

### P6: Verified Publish Package (Podcasting 2.0 chapters, ID3v2.4 & Raw-to-Edited Producer Map)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P6.1 | Write pure-Rust ID3v2.4 metadata (`TIT2`, `TPE1`, `TALB`, `APIC` cover image) and `CHAP`/`CTOC` chapter frames from `Markers` in `save_mp3`, plus Podcasting 2.0 `chapters.json` and `.vtt` subtitle export in `transcript::export`. | Tests in `crates/core/tests/save_mp3.rs` and `l5_3_srt.rs` pass. | medium | data-shape | script | A3.4, H4, L5.3 |  |
| P6.2 | Add `History::cut_map` (`raw_frame <-> edited_frame` piecewise-linear map across all edits) and `TRANSCRIPT export cutmap <path>` / CLI lookup. | Unit test across 20 cuts and inserts on a 1-hour file maps every surviving word's pre-edit frame to its exact post-edit `Transcript` frame. | easy | pure-fn | script | L3.3a |  |

## After 1.0 (Stages 8–9 & Community Triage)

Everything outside [docs/v1/v1.md](docs/v1/v1.md) sections A to N sits on the `After 1.0` milestone (**384** open issues as of 2026-12-17, 1:1 with the `after-1.0` label; **357** carry `audition-parity`). The full 685-row Audition parity catalogue lives in [docs/roadmap-audition-parity.md](docs/roadmap-audition-parity.md) (`T0`–`T9`).

- **Stage 8 (`T0`–`T7`):** `T0` disk-backed `SampleSource` (`C322`), `T1` core editing, `T2` UI shell & layout, `T3` playback, `T4` recording, `T5` effects rack & FX, `T6` metering & analysis, `T7` spectral tools & repair.
- **Stage 9 (`T8`–`T9` + `#1291`):** `T8` output/export/batch, `T9a` multitrack & mixer, `T9b` CLAP/VST3/AU plugins, `T9c` video & interchange, and `#1291` SoundCraft family bump.
- **Community Feature Requests Awaiting Triage:** `#1337` (mobile & remote control), `#1555` (ecosystem components), `#1630` (spectral editing tools), `#1631` (Matroska containers), `#1708` (OSC support).
