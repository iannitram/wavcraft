# WavCraft Stage R, Tracker Reconciliation & Post-1.0 Roadmap (2026-12-17 Audit)

Updated 2026-12-29 across Waves 1–135 (originally audited at `main` `75e5d6d`, 2026-12-17). Through **Waves 1–135**, 165 UI/tooling module splits (`R1.10`–`R1.174`, including `R1.15` / `R1.174` `effect_bodies.rs` and `R1.159` `apps/wavcraft/src/main.rs`) and 358 Core/Workspace module splits (`R2.1`–`R2.358`, including `R2.6` / `R2.215` `crates/core/src/multitrack.rs` and all Dec 29 Audition 2025 effects parity production modules `R2.286`–`R2.295`) are decomposed into focused `<= 160`-line submodules (**`2,264` `.rs` files / `213,494` lines** across `crates/` and `apps/`, **`98.19%` `<= 160` lines**, **`100.00%` of non-test production `crates/*` `src/` files `<= 160` lines**, **`99.72%` in `apps/wavcraft`**, and **`100.00%` across `craft-stage`, `craft-log`, `wavcraft-automation`, and `wavcraft-testkit`**). This companion document holds the full Stage R and post-1.0 additions for `ROADMAP.md` alongside `docs/code-map-2026-12-19-delta.md`, `docs/code-map-2026-12-29-audition-effects-delta.md`, `docs/code-map-2026-12-29-stage-r-w116-w125-delta.md`, `docs/code-map-2026-12-29-stage-r-w126-w135-delta.md`, and `handoff.md`.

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
| Stage R: Codebase hardening, hotspot refactor & annotations | - | in progress (Waves 1–135 decomposed: `2,264` `.rs` files, `98.19%` `<= 160`L; `100.0%` of non-test `crates/*` `src/` files `<= 160`L; `craft-stage`, `craft-log`, `wavcraft-automation`, and `wavcraft-testkit` at `100.0%` `<= 160`L; `apps/wavcraft` at `99.72%` `<= 160`L) | `R0.1` (`craft-media` dedup), `R0.6`–`R0.8`, `R1.1`–`R1.9` (`app.rs`), remaining `39` `crates/core` test modules `> 160`L (`38` eligible + pinned `noise.rs`, `0` production), `R3.1`–`R3.5` | zero CI timeout/whisper build gaps, zero RT/slice/NaN/I7 bugs, all >800L UI and >1,000L core hotspots decomposed, and instructional `///` annotations + `docs/code-map.md` current |

### Critical-path risks & blind spots (found 2026-11-26, status on 2026-12-09)

1. **L0 / Whisper integration risk (`L1.9`):** `craft-asr` is wired in `Cargo.toml`, and `S5.2` release bundles build on Linux, macOS and Windows with `--features whisper` (checked 2026-12-23).
2. **3-hour spectrogram edit latency (`B2.9` / `#1590`):** deleting a short range on a 3-hour stereo file still takes 4.4 s to rebuild the spectrogram overview on an 8 GB M1 Mac mini versus the 500 ms line. Moved audio is now reused, and a one-minute delete in a 3-hour file takes about 0.3 s once the first picture is drawn (a 4-core Linux machine). The unchanged script deletes during the first analysis and still fails at 2 to 3 s; the Mac run is owed.
3. **Whole-file RAM paths in multitrack (`R0.8` / `C322`):** waveform editing streams block-by-block from disk, whereas multitrack clip import/recording still materializes `AudioBuffer`s in RAM until `R0.8` / `T0` (`C322`) lands.

## Stage R: Codebase Hardening, Hotspot Refactor & Instructional Annotations (`R0`–`R3`)

Added 2026-12-17 from the full codebase audit of `main` at `75e5d6d` (`561` `.rs` files, `176,953` lines). Through Wave 135 (`2026-12-29`), the workspace stands at **`2,264` `.rs` files / `213,494` lines (`98.19%` `<= 160` lines; `100.00%` of non-test production `crates/*` `src/` files `<= 160` lines; `99.72%` in `apps/wavcraft`; `100.00%` across `craft-stage`, `craft-log`, `wavcraft-automation`, and `wavcraft-testkit`)**.

### R0: Build, CI, Real-Time Safety & Bug Fixes (`R0.1`–`R0.8`)

| Step | Size | Kind | Target Files & Line Ranges | Exact Instructions (Do This, Touch Nothing Else) | Verify |
|---|---|---|---|---|---|
| R0.1 | easy | wiring | `.github/workflows/check.yml`, `.github/workflows/release.yml` (L37, L61, L82), `Cargo.toml` (L18–21, L49, L52), `Cargo.lock`, `crates/craft-log/Cargo.toml` (L14), `crates/craft-stage/Cargo.toml` | **Checked 2026-12-23: items 1, 2, 4 and 5 are done. Left: item 3, `Cargo.lock` still holds two `craft-media` revisions.** 1. **[Merged `#1847` & `#2090`]** Raised `timeout-minutes` on `test` job in `check.yml` to `90` and restored hosted `macos-latest`. 2. Add `--features whisper` to the Linux (L37), macOS (`tools/macos/bundle.sh` / L61), and Windows (L82) build steps in `.github/workflows/release.yml` (closes remaining `S5.2`/`#1695` gap). 3. Align `craft-libs` rev in `Cargo.toml` (`craft-audio`, `craft-asr`) with `soundcraft`'s transitive `craft-media` rev so `Cargo.lock` has only one `craft-media` checkout. 4. Update the stale `Cargo.toml:18–21` comment from `e3c5c67` to `1435fd28`. 5. Inherit `version.workspace = true` and `publish.workspace = true` in `crates/craft-log/Cargo.toml` and `crates/craft-stage/Cargo.toml`, and move `craft-stage` into `[workspace.dependencies]`. | `cargo tree -d` shows zero duplicate `craft-media`; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass; `release.yml` includes `--features whisper` on all 3 OSes. |
| R0.2 | easy | state | `apps/wavcraft/src/effect_bodies/`, `apps/wavcraft/src/multitrack_ui/clips/` | **[Merged on `main` in `#2098`]** Validated `values.len() >= required_len` across all 24 bespoke effect handlers with fallback to `generic`, guarded degenerate `response_graph` ranges/steps, and guarded empty `peaks` / non-finite `gain_db` in multitrack clip waveform drawing. | Unit tests merged and `17/17` CI green in `#2098` (preserved in `R1.15` / `R1.139`). |
| R0.3 | medium | state | `apps/wavcraft/src/player/` | **[Merged on `main`]** Fixed all 6 RT-safety / panic hazards in `player/` (`chunks_exact`, zero-channel and invalid `device_rate` guards, saturating index math, atomic error state). | Unit tests in `player/callback_tests/` pass across all 3 OSes. |
| R0.4 | easy | pure-fn | `crates/core/src/sesx/`, `convert/`, `view/`, `save/`, `crates/testkit/src/lib.rs`, `mtrecord/`, `peakcache/`, `shortcuts/`, `mtplay/` | **Checked 2026-12-23: done. The capped reads of item 5 are `crates/core/src/capped_read.rs`, used by `mtrecord`, `peakcache`, `shortcuts` and `bundle/apply.rs`.** Fix all 6 core numeric/safety bugs: 1. `sesx`: require `.is_finite()` on `frame_rate`, `cur_start`, and `cur_dur`. 2. `convert`: reject `!p.is_finite()` on `mix=...` percentages. 3. `view` (`hz_at_fraction`): guard non-positive or non-finite `lo`, `hi`, and non-finite `t`. 4. `save` & `testkit` (`quantize`): guard `!(1..=32).contains(&bits)` before bit-shifting. 5. `mtrecord`, `peakcache`, `shortcuts`: check `fs::metadata(path)?.len()` against explicit max-size caps before `fs::read`. 6. `mtplay` (`SilentPlayer::run`): move `MixEngine` and buffer allocation outside the loop and stop calling `mark_audio_thread()` on a thread that locks a `Mutex`. | Regression unit tests for `NaN`/`Inf`, `bits == 0`/`65`, and oversized-file rejection pass under `cargo test --workspace`. |
| R0.5 | easy | wiring | `apps/wavcraft/src/main.rs`, `effect_preview/`, `transcript_panel/`, `reveal.rs` | **[Merged on `main`]** Removed unused `reveal.rs` and stale `#[allow(dead_code)]` attributes, and updated `docs/code-map.md`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.6 | medium | pure-fn | `crates/core/src/dsp/db.rs` (new), `crates/core/src/dsp/biquad.rs` (new), `crates/core/src/atomic.rs`, `crates/core/src/save/`, `apps/wavcraft/src/theme/` | Consolidate duplicated primitives without behavior change: shared `dsp::db`, shared `f64` `dsp::biquad`, unified `crate::atomic::write_atomic` across temp-file-rename sites, and shared `no_audio()` / `brighten` helpers. | Unit tests for `dsp::db` and `dsp::biquad` pass; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.7 | easy | state | `apps/wavcraft/src/multitrack_ui/`, `apps/wavcraft/src/app.rs`, `crates/core/src/xmp/` | Eliminate hot-loop per-frame and per-element `.clone()` / `.to_vec()` allocations across `multitrack_ui`, `app.rs`, and `xmp`. | `cargo test --workspace` passes; flagged per-frame `.clone()`/`.to_vec()` sites removed. |
| R0.8 | hard | state | `crates/core/src/mtrecord/`, `crates/core/src/multitrack.rs`, `crates/core/src/multitrack/split/`, `crates/core/src/multitrack/clip_ops/`, `crates/core/src/doc/`, `crates/core/src/document/` | **Checked 2026-12-23: NOT done. A session limit now bounds the media held (`multitrack/media/budget.rs`), but recorded takes and imported media in multitrack are still held in RAM, and the consumers need converting together.** Fix AGENTS.md I7 whole-file-in-RAM violations: stream recorded takes, imported multitrack clips, clip-from-document, stereo-to-mono split, and clip bounce/ops through disk-backed `Store` / `SampleSource` handles; delete temporary `DocState::to_audio_buffer` and `Document::audio_buffer`. | `rg "to_audio_buffer" crates/` returns 0 hits; multitrack tests pass with bounded RAM. |

#### R1: UI & App Hotspot Decomposition (`R1.1`–`R1.15`, plus Wave Sub-Splits `R1.16`–`R1.174`)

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
| R1.10–R1.14 | easy/medium | ui/state | `multitrack_ui/`, `player/`, `multitrack_ui/menu/` | **[Merged on `main`]** Decomposed into `<= 160`-line submodule hierarchies across Waves 1–85. | Merged & `17/17` CI green. |
| R1.15 | easy | ui | `theme/` (**merged**), `recording/` (**merged**), `effect_bodies/` (**merged in `#2128`**) | **[Merged on `main` in Wave 86 (`R1.139` / `#2128`)]** Split `apps/wavcraft/src/effect_bodies.rs` (1,395L → 136L root + 13 `<= 131`-line submodules), preserving all `R0.2` bounds guards from `#2098`. | Merged & `17/17` CI green. |

#### R2: Core Engine Hotspot Decomposition (`R2.1`–`R2.8`, plus Wave Sub-Splits `R2.9`–`R2.358`)

- **`R2.1`–`R2.8` (`view`, `sesx`, `settings`, `actions`, `save`, `multitrack`, `io`, `factory_presets`, `panels`, `record`, `document`, `effects/compressors`, `store`, `multitrack/clip_ops`, `spectrogram`, `doc/edit`, `xmp`):** **100% Decomposed into `<= 160`-line module trees** (`R2.6` `crates/core/src/multitrack.rs` decomposed in Wave 96 `R2.215`, Waves 106–115 `R2.246`–`R2.285` decomposed all prior `crates/core/src/` modules, Waves 116–125 `R2.286`–`R2.318` decomposed all 10 newly added Dec 29 Audition effects production modules plus 23 `crates/core` test monoliths, and Waves 126–135 `R2.319`–`R2.358` decomposed 40 additional `crates/core` test suites to `<= 142` lines, maintaining **0** non-test production `.rs` files `> 160` lines anywhere across `crates/*`).

#### R3: Instructional Code Annotation Sweep (`R3.1`–`R3.5`)

Goal: bring every production function to clear instructional `///` doc comments plus brief inline "why" comments on non-obvious DSP/UI math blocks, and keep `docs/code-map.md` + `docs/code-map-2026-12-19-delta.md` 100% current (`R3.1`–`R3.5`).

#### Stage R Wave Progress Ledger (Updated 2026-12-29)

| Wave Range | UI / Tooling Steps (Neon) | Core / Workspace Steps (Helium) | Status |
|---|---|---|---|
| **Waves 1–95 (`#2008`–`#2138`) + Standalone Splits** | `R0.2` (`#2098`), `R0.3`, `R0.5`, `R1.10`–`R1.158` (incl. `R1.15` `effect_bodies/`, `craft-log` & `automation` `100%` `<= 160`L) | `R2.1`–`R2.214` | **100% Merged on `main` (`bf66d272`, 91 green Stage-R PRs merged)** |
| **Wave 96** | `R1.159` (`apps/wavcraft/src/main.rs` + `main_boot/`), `R1.160` (`testkit/tests/open/`) | `R2.215` (`R2.6` `multitrack/`), `R2.216` (`metronome/`) | Carbon-1 audited PASS (`0` defects, `train/2026-12-20-w96`) |
| **Wave 97** | `R1.161` (`testkit/tests/hostile/`), `R1.162` (`testkit/tests/formats/`) | `R2.217` (`effects/analog_delay/`), `R2.218` (`effects/dereverb/`) | Carbon-1 audited PASS (`0` defects, `train/2026-12-20-w97`) |
| **Wave 98** | `R1.163` (`testkit/tests/edits/`), `R1.164` (`testkit/tests/kit/`) | `R2.219` (`autosave/writer/`), `R2.220` (`effects/chorus_flanger/`) | Carbon-1 audited PASS (`0` defects, `train/2026-12-20-w98`) |
| **Wave 99** | `R1.165` (`wavcraft-store-bench/`), `R1.166` (`wavcraft-bench/`) | `R2.221` (`doc/channel/`), `R2.222` (`diagnostics/tool.rs`) | Carbon-1 audited PASS (`0` defects, `train/2026-12-20-w99`) |
| **Wave 100** | `R1.167` (`testkit/tests/space/`), `R2.223` (`panels/tests/`) | `R2.224` (`jobs/`), `R2.225` (`diagnostics/declick/repair/`) | Carbon-1 audited PASS (`0` defects, `train/2026-12-20-w100`; `testkit` `100%` `<= 160`L) |
| **Wave 101** | `R2.226` (`core/tests/edits/`), `R2.227` (`core/tests/actions/`) | `R2.236` (`scientific_filter/design/`), `R2.241` (`doc/state/`) | Carbon-2 audited PASS (`0` defects, `train/2026-12-20-w101`) |
| **Wave 102** | `R2.228` (`core/tests/settings/`), `R2.229` (`core/tests/save/`) | `R2.237` (`shortcuts/keymap/`), `R2.242` (`playlist/`) | Carbon-2 audited PASS (`0` defects, `train/2026-12-20-w102`) |
| **Wave 103** | `R2.230` (`core/tests/episode_check/`), `R2.231` (`core/tests/episode_check_fix/`) | `R2.238` (`settings/cli_kv/set/`), `R2.243` (`dsp/doppler/`) | Carbon-2 audited PASS (`0` defects, `train/2026-12-20-w103`) |
| **Wave 104** | `R2.232` (`core/tests/store_and_doc/`), `R2.233` (`core/tests/ruler/`) | `R2.239` (`meta/source_link/`), `R2.244` (`actions/editor/menu/`) | Carbon-2 audited PASS (`0` defects, `train/2026-12-20-w104`) |
| **Wave 105** | `R2.234` (`core/tests/autosave/`), `R2.235` (`spectrogram/tests/`) | `R2.240` (`io/symphonia/decode/`), `R2.245` (`actions/editor/ops.rs`) | Carbon-2 audited PASS (`0` defects, `train/2026-12-20-w105`) |
| **Wave 106** | `R2.246` (`core/tests/session_properties/`), `R2.247` (`transport/tests/`) | `R2.248` (`stats/types/`), `R2.249` (`transcript/align/warp/`) | Carbon-3 audited PASS (`train/2026-12-20-w106`) |
| **Wave 107** | `R2.250` (`core/tests/track_info/`), `R2.251` (`core/tests/chunks/`) | `R2.252` (`batch_cli/`), `R2.253` (`snap/`) | Carbon-3 audited PASS (`train/2026-12-20-w107`) |
| **Wave 108** | `R2.254` (`core/tests/transcript_state/`), `R2.255` (`core/tests/timeline_view/`) | `R2.256` (`effects/normalize/`), `R2.257` (`keyboard/`) | Carbon-3 audited PASS (`train/2026-12-20-w108`) |
| **Wave 109** | `R2.258` (`core/tests/multitrack_prefs/`), `R2.259` (`core/tests/effect_reverb_delay/`) | `R2.260` (`record/writer/`), `R2.261` (`analysis/freq/scan/`) | Carbon-3 audited PASS (`train/2026-12-20-w109`) |
| **Wave 110** | `R2.262` (`core/tests/cd_fade/`), `R2.263` (`core/tests/video_prefs/`) | `R2.264` (`presets/filters/notch/`), `R2.265` (`multitrack/track_height/`) | Carbon-3 audited PASS (`train/2026-12-20-w110`) |
| **Wave 111** | `R2.266` (`document/tests/`), `R2.267` (`core/tests/dynamics/`) | `R2.268` (`sesx/xml_read/session/`), `R2.269` (`settings/session_dir/`) | Carbon-3 audited PASS (`train/2026-12-20-w111`) |
| **Wave 112** | `R2.270` (`core/tests/rec_edit/`), `R2.271` (`core/tests/incremental_overviews/`) | `R2.272` (`autosave/codec/decode/`), `R2.273` (`channels/`) | Carbon-3 audited PASS (`train/2026-12-20-w112`) |
| **Wave 113** | `R2.274` (`core/tests/save_mp3/`), `R2.275` (`core/tests/batch_cli/`) | `R2.276` (`strip_eq/`), `R2.277` (`levels/rms/`) | Carbon-3 audited PASS (`train/2026-12-20-w113`) |
| **Wave 114** | `R2.278` (`core/tests/source_link/`), `R2.279` (`presets/dynamics/multiband/`) | `R2.280` (`sesx/open/media/`), `R2.281` (`document/peaks/build/`) | Carbon-3 audited PASS (`train/2026-12-20-w114`) |
| **Wave 115** | `R2.282` (`settings/io/serialize/`), `R2.283` (`panels/layout/maximize.rs`) | `R2.284` (`multitrack/clip_ops/groups/`), `R2.285` (`save/headers/plain/`) | Carbon-3 audited PASS (`train/2026-12-20-w115`; `100%` of `crates/*` `src/` `<= 160`L) |
| **Wave 116** | `R1.168` (`app/session_prompt/tests/`), `R1.169` (`effect_bodies/distortion/`) | `R2.286` (`effects/studio_reverb/tank/`), `R2.287` (`effects/dehummer/`) | Merged `#2182` (`7856b213`, `train/2026-12-29-w116-w120`) |
| **Wave 117** | `R1.170` (`multitrack_ui/session/lifecycle/`), `R1.171` (`effect_bodies/mastering/`) | `R2.288` (`effects/eq/parametric/presets/`), `R2.289` (`effects/factory_presets/mastering/`) | Merged `#2182` (`7856b213`, `train/2026-12-29-w116-w120`) |
| **Wave 118** | `R1.172` (`check_panel/run/poll.rs`), `R1.173` (`effect_bodies/fft_filter/`) | `R2.290` (`effects/eq/parametric/coeffs/`), `R2.291` (`effects/mastering/eq/`) | Merged `#2182` (`7856b213`, `train/2026-12-29-w116-w120`) |
| **Wave 119** | `R1.174` (`effect_bodies/titles.rs`), `R2.296` (`core/tests/filters/`) | `R2.292` (`effects/mastering/reverb/`), `R2.293` (`effects/center_channel/extractor/`) | Merged `#2182` (`7856b213`, `train/2026-12-29-w116-w120`) |
| **Wave 120** | `R2.297` (`core/tests/f1_rack_stream/`), `R2.298` (`core/tests/snap/`) | `R2.294` (`effects/vocal_enhancer/chain/`), `R2.295` (`check/summary/`) | Merged `#2182` (`7856b213`; `100%` of `crates/*` `src/` `<= 160`L restored) |
| **Wave 121** | `R2.299` (`core/tests/declick/`), `R2.300` (`core/tests/effects/`) | `R2.301` (`mtrecord/tests/`), `R2.302` (`smpte/tests/`) | Merged `#2183` (`9338214a`, `train/2026-12-29-w121-w125`) |
| **Wave 122** | `R2.303` (`core/tests/split_to_mono/`), `R2.304` (`core/tests/dither/`) | `R2.305` (`io/tests/`), `R2.306` (`freq_axis/tests/`) | Merged `#2183` (`9338214a`, `train/2026-12-29-w121-w125`) |
| **Wave 123** | `R2.307` (`core/tests/transcript_run/`), `R2.308` (`core/tests/batch/`) | `R2.309` (`record/tests/`), `R2.310` (`view/viewport/tests/`) | Merged `#2183` (`9338214a`, `train/2026-12-29-w121-w125`) |
| **Wave 124** | `R2.311` (`core/tests/video_snap/`), `R2.312` (`core/tests/convert/`) | `R2.313` (`markers/tests/`), `R2.314` (`core/tests/flac_craft_audio/`) | Merged `#2183` (`9338214a`, `train/2026-12-29-w121-w125`) |
| **Wave 125** | `R2.315` (`core/tests/a4_dither/`), `R2.316` (`core/tests/phase_scope/`) | `R2.317` (`core/tests/session_notes/`), `R2.318` (`core/tests/recent_sessions/`) | Merged `#2183` (`9338214a`; `96.30%` workspace `<= 160`L) |
| **Wave 126** | `R2.319` (`core/tests/shortcuts/`), `R2.320` (`core/tests/stretch_fit/`) | `R2.321` (`dsp/echo/tests/`), `R2.322` (`core/tests/jobs/`) | Carbon audited PASS (`#2184`, `train/2026-12-29-w126-w130`) |
| **Wave 127** | `R2.323` (`core/tests/xmp/`), `R2.324` (`core/tests/fade_curve/`) | `R2.325` (`core/tests/effect_plate/`), `R2.326` (`core/tests/speech_leveler/`) | Carbon audited PASS (`#2184`, `train/2026-12-29-w126-w130`) |
| **Wave 128** | `R2.327` (`core/tests/record_count_in/`), `R2.328` (`core/tests/pitch_presets/`) | `R2.329` (`core/tests/ab_compare/`), `R2.330` (`core/tests/amplify/`) | Carbon audited PASS (`#2184`, `train/2026-12-29-w126-w130`) |
| **Wave 129** | `R2.331` (`core/tests/sweep/`), `R2.332` (`core/tests/multichannel/`) | `R2.333` (`core/tests/e5_repeat_last/`), `R2.334` (`core/tests/rms_reading/`) | Carbon audited PASS (`#2184`, `train/2026-12-29-w126-w130`) |
| **Wave 130** | `R2.335` (`core/tests/phase_correction/`), `R2.336` (`core/tests/loudness/`) | `R2.337` (`core/tests/rms_settings/`), `R2.338` (`core/tests/band_only/`) | Carbon audited PASS (`#2184`, `train/2026-12-29-w126-w130`) |
| **Wave 131** | `R2.339` (`core/tests/export_options/`), `R2.340` (`core/tests/match_loudness/`) | `R2.341` (`core/tests/graphic_eq/`), `R2.342` (`core/tests/stats/`) | Carbon audited PASS (`#2185`, `train/2026-12-29-w131-w135`) |
| **Wave 132** | `R2.343` (`core/tests/declip/`), `R2.344` (`session_file/tests/`) | `R2.345` (`core/tests/delete_silence/`), `R2.346` (`multitrack/clip_ops/tests/`) | Carbon audited PASS (`#2185`, `train/2026-12-29-w131-w135`) |
| **Wave 133** | `R2.347` (`core/tests/normalize/`), `R2.348` (`dsp/envelope/tests/`) | `R2.349` (`core/tests/transcript/`), `R2.350` (`core/tests/l4_3_delete_ranges/`) | Carbon audited PASS (`#2185`, `train/2026-12-29-w131-w135`) |
| **Wave 134** | `R2.351` (`core/tests/dereverb/`), `R2.352` (`core/tests/oneshot_effects/`) | `R2.353` (`dsp/chorus/chorus_tests/`), `R2.354` (`core/tests/mix_paste/`) | Carbon audited PASS (`#2185`, `train/2026-12-29-w131-w135`) |
| **Wave 135** | `R2.355` (`core/tests/append/`), `R2.356` (`bundle/tests/`) | `R2.357` (`core/tests/punch_again/`), `R2.358` (`tempo/tests/`) | Carbon audited PASS (`#2185`, `train/2026-12-29-w131-w135`; `98.19%` workspace `<= 160`L) |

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
