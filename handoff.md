# WavCraft Engineering Handoff

**Audited Baseline:** Waves 1–155 (`main` @ `36a16d9a` after `#2182` `7856b213`, `#2183` `9338214a`, `#2184` `d2339fc1`, and `#2185` `36a16d9a`, plus Waves 136–145 `R2.359`–`R2.396` on `2026-12-29`, after Audition 2025 effects parity `#2172`–`#2176` / `#2177`–`#2181` at `25981825`)  
**Companion Plan:** [ROADMAP.md](ROADMAP.md) · [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) · [docs/code-map.md](docs/code-map.md) · [docs/code-map-2026-12-29-audition-effects-delta.md](docs/code-map-2026-12-29-audition-effects-delta.md) · [docs/code-map-2026-12-29-stage-r-w116-w125-delta.md](docs/code-map-2026-12-29-stage-r-w116-w125-delta.md) · [docs/code-map-2026-12-29-stage-r-w126-w135-delta.md](docs/code-map-2026-12-29-stage-r-w126-w135-delta.md) · [docs/code-map-2026-12-29-stage-r-w136-w145-delta.md](docs/code-map-2026-12-29-stage-r-w136-w145-delta.md) · [AGENTS.md](AGENTS.md)

---

## Update 2026-12-30

- **Stage R Waves 146–155 (`R1.175`–`R1.195`, `apps/wavcraft/src/app.rs` decomposition):** reduced `app.rs` from `18,119` lines to `2,781` lines (`132,271` B, Train 1 `train/2026-12-30-w146-w150`, `194` new `.rs` files) and `1,811` lines (`80,187` B, Train 2 `train/2026-12-30-w151-w155`, `+17` = `211` new `.rs` files, max `143`L, `90.00%` reduction). Scorecard: `2,517` `.rs` files, `216,078` lines, `2,513` `<= 160`L (`99.84%`), `4` `> 160`L (`app.rs` `1,811`L pinned shell, `noise.rs` `299`L, `win_acl.rs` `177`L, `b058-b.tests.rs` `175`L), `0` forbidden-token delta, `cargo fmt --all -- --check` and `cargo clippy --locked -p wavcraft --all-targets -- -D warnings` pass. See [docs/code-map-2026-12-30-stage-r-w146-w155-delta.md](docs/code-map-2026-12-30-stage-r-w146-w155-delta.md).

## Update 2026-12-29

- **Stage R Waves 136–145 (`R2.359`–`R2.396`, final 38 eligible `crates/core` test modules):** decomposed the last 38 eligible `> 160`-line `crates/core` unit and integration test suites into 76 `<= 137`-line `.rs` files (`357` `#[test]` preserved, `0` defects). Workspace stands at **`2,302` `.rs` files / `213,919` lines (`2,299 / 2,302` = `99.87%` `<= 160` lines; `100.00%` of eligible `crates/*` `.rs` files `<= 160` lines; only `3` `> 160`L files remaining: `app.rs` 18,119L [`R1.1`–`R1.9`], pinned `noise.rs` 299L, and Windows-only `win_acl.rs` 177L)**.
- **Stage R Waves 126–135 (`R2.319`–`R2.358`, `#2184` & `#2185`):** decomposed 40 `> 160`-line `crates/core` unit and integration test suites into 117 `<= 142`-line `.rs` files (`535` `#[test]` preserved, Carbon verified `0` defects). Workspace stood at **`2,264` `.rs` files / `213,494` lines (`2,223 / 2,264` = `98.19%` `<= 160` lines; `41` `> 160`L files remaining: `app.rs`, `win_acl.rs`, pinned `noise.rs`, and `38` eligible `crates/core` test files)**.
- **Audition 2025 effects parity merged (`#2172`–`#2176`, landed via `#2177`–`#2181` at `25981825`):** Distortion, Center Channel Extractor, Vocal Enhancer, Mastering (11 presets), Studio Reverb (15 presets), zero-delay linear-phase FFT Filter, rebuilt DeHummer (9 presets, wired into Episode Check's `MainsHum` fix), and Parametric Equalizer Audition 2025 presets/shelf/double-precision biquad path, with rack streaming and Audition-style dialog bodies (`docs/code-map-2026-12-29-audition-effects-delta.md`).
- **Stage R Waves 116–125 (`R1.168`–`R1.174`, `R2.286`–`R2.318`, `#2182` & `#2183`):** decomposed 40 `> 160`-line modules into 101 `<= 154`-line `.rs` files (`7` `apps/wavcraft` UI/test modules, all `10` new `crates/core/src/` production modules restoring **100.00%** of non-test production `crates/*` `src/` files to `<= 160` lines, and `23` `crates/core` unit/integration test suites).

---

## Update 2026-12-23

The sections below are the 2026-12-20 audit and are not recounted here. What changed since:

- **ROADMAP:** 90 step rows remain for 1.0. Finished steps were removed, including `K4.5` (the hum fix runs the DeHummer), `K4.9`, `S6.1` and `S6.2`.
- **`B2.9` (#1590) stays open:** moved audio is now reused, and a one-minute delete in a 3-hour file takes about 0.3 s once the first picture is drawn (a 4-core Linux machine). The unchanged script deletes during the first analysis and still fails at 2 to 3 s; the Mac run is owed.
- **`R0.4`:** done, with the capped reads in `capped_read.rs` and `bundle/apply.rs`.
- **`R0.1`:** `release.yml` now builds with `--features whisper`. Left: the two `craft-media` revisions in `Cargo.lock`.
- **`R0.8`:** not done. Recorded takes and imported media in multitrack are still held in RAM; the consumers need converting together.
- **Steps with a gap between issue and code:** `K4.8` (code on `main`, #1670 open), `M2.6` (a run is in docs/baseline.md, #1676 open), `S5.6` (#1698 closed, but nothing calls `sessions::worker_threads`).

---

## 1. Audit Scorecard (2026-12-17 at `75e5d6d`, Updated 2026-12-29 through Wave 145)

### Codebase Footprint (Updated 2026-12-29 through Wave 145)
- **Total Workspace Rust Source (`crates/` + `apps/` through Wave 145):** **2,302** `.rs` files / **213,919** lines across 6 workspace packages (`2,299 / 2,302` files = **99.87%** at `<= 160` lines; **100.00%** of eligible `crates/*` `.rs` files at `<= 160` lines; **99.72%** of `apps/wavcraft` at `<= 160` lines, and **100.00%** of `craft-stage`, `craft-log`, `wavcraft-automation`, and `wavcraft-testkit` at `<= 160` lines):
  - `crates/core`: 1,466 files (126,269 lines, 1,465 `<= 160L` = `99.93%`; **0** non-test production `src/` files and **0** eligible test files `> 160`L; only pinned `noise.rs` 299L)
  - `apps/wavcraft`: 717 files (76,739 lines, 715 `<= 160L` = `99.72%`)
  - `crates/testkit`: 47 files (4,049 lines, 47 `<= 160L` = `100.00%`)
  - `crates/craft-log`: 37 files (3,466 lines, 37 `<= 160L` = `100.00%`)
  - `crates/automation`: 33 files (3,137 lines, 33 `<= 160L` = `100.00%`)
  - `crates/craft-stage`: 2 files (259 lines, 2 `<= 160L` = `100.00%`)
- **Explicit Panic Surface (non-test production code):**
  - `.unwrap()` / `.expect(` / `panic!` / `todo!` / `unimplemented!`: **0** across all 6 crates (enforced via workspace Clippy `deny` lints).
- **`unsafe` Surface:**
  - Production core crates (`core`, `automation`, `craft-log`, `craft-stage`): **0** (`unsafe_code = "forbid"`).
  - `apps/wavcraft`: **16** occurrences, all confined to Windows-only `apps/wavcraft/src/win_acl.rs` (Win32 owner-only DACLs).
  - `crates/testkit`: **1** occurrence in Windows benchmark helper `crates/testkit/src/bin/wavcraft-bench/memory.rs:25`.
- **Concrete Production Bugs & Hazards Identified (scheduled/landed in Stage `R0`):**
  - **[MERGED in `#2098` (`R0.2`)]** **75 unchecked slice indexes** in `apps/wavcraft/src/effect_bodies/` (`body()`) + `response_graph` div-by-zero / infinite loop + `multitrack_ui` clip-waveform div-by-zero / `NaN` clamp.
  - **[MERGED (`R0.3`)]** **6 audio-thread RT/panic hazards** in `apps/wavcraft/src/player/`.
  - **6 core numeric/safety bugs**: unchecked `NaN`/`Inf` in `sesx`, `convert`, `view`; bit-shift underflow/overflow in `save` & `testkit`; missing pre-read file-size caps in `mtrecord`, `peakcache`, `shortcuts`; audio-thread marker + mutex/alloc in `mtplay` (`R0.4`).
  - **I7 whole-file-in-RAM violations**: `mtrecord` (uncapped `fs::read`), `multitrack` (`read_audio_file`), `multitrack/split` (full channel clones), `multitrack/clip_ops`, and temporary `DocState::to_audio_buffer` (`R0.8`).
  - **[`R0.5` MERGED]** Dead code & duplication: unused `mod reveal` deleted (`R0.5`); remaining shared dB/Biquad/atomic consolidation (`R0.6`) and hot-loop clone removal (`R0.7`).

### Remaining Hotspot Sizes (Post-Wave 145)
- **Remaining UI Files `> 160` Lines (`apps/wavcraft/src/`, 2 files total — `main.rs` decomposed in Wave 96 `R1.159`, all Dec 29 dialog bodies decomposed in Waves 116–119 `R1.168`–`R1.174`):**
  - `apps/wavcraft/src/app.rs`: **18,119** lines (`R1.1`–`R1.9`)
  - `apps/wavcraft/src/win_acl.rs`: **177** lines (Windows-only `#![allow(unsafe_code)]` exception)
- **Remaining Core Production Files `> 160` Lines (`crates/core/src/`, 0 files):**
  - **0** (**100%** of eligible `.rs` files across `crates/*` — both production `src/` and tests — are `<= 160` lines; only pinned `crates/core/tests/noise.rs` 299L remains per `tools/checks/971-stft-duplicate.sh`).

### Instructional Annotation (`///`) & Docs Sync
- Every file touched across Waves 1–145 carries a `//!` module header and `///` doc comments on every non-test `fn`, with zero rustdoc warnings across all touched files.
- `docs/code-map.md`, `docs/code-map-2026-12-19-delta.md`, `docs/code-map-2026-12-29-stage-r-w116-w125-delta.md`, `docs/code-map-2026-12-29-stage-r-w126-w135-delta.md`, and `docs/code-map-2026-12-29-stage-r-w136-w145-delta.md` track 100% of decomposed module directories and leaf submodules through Wave 145 (`2,302 / 2,302` `.rs` files).

### CI, Dependencies & GitHub Issue Totals
- **CI/Build Status (`R0.1`):** `#1847` (90-min `test` timeout) and `#2090` (GitHub-hosted `macos-latest` runners across `check.yml` and `release.yml`) merged on `main`. Remaining `R0.1` packaging items: `--features whisper` in `release.yml` and `craft-media` rev dedup.
- **SoundCraft Pin & Licenses:** PASS — all `soundcraft-*` crates share `1435fd28`; `craft-mp3` pinned to `f7711be`; zero GPL/LGPL/AGPL dependencies.
- **GitHub Tracker:** **461** open issues (**71** on `1.0`, **384** on `After 1.0`, **6** unmilestoned).

---

## 2. Execution Order & Parallelization Strategy (for LLM Sub-Agents)

Execute cycles in order. Within each cycle, steps listed under **Parallelizable** touch disjoint files and may be assigned to concurrent LLM agents; steps listed under **Sequential** share a file and must land in order.

| Cycle | Roadmap Scope | Steps | Parallelization Guidance | Exit Gate |
|---|---|---|---|---|
| **Cycle 0** | Critical Bugs, RT Safety & CI (`Stage R0`) | `R0.1`–`R0.8` (`R0.2`, `R0.3`, `R0.5` merged; `R0.1` CI timeout + hosted macOS merged) | **Parallel:** remaining `R0.1` (`release.yml` `--features whisper`), `R0.4` (core numeric caps), `R0.6` (shared `dsp`/`atomic`), `R0.7` (hot-loop clones), `R0.8` (I7 disk-backed multitrack). | CI green with `--features whisper` in `release.yml`, zero RT/slice/NaN/I7 bugs. |
| **Cycle 1** | UI & Tooling Hotspot Decomposition (`Stage R1`) | `R1.1`–`R1.174` (`R1.10`–`R1.174` incl. `R1.15` & `R1.159` `main.rs` completed; `craft-stage`, `craft-log`, `automation`, and `testkit` at `100%` `<= 160`L) | **Run `R1.1`–`R1.9` sequentially** (`app.rs`). | Every touched UI/tooling file `<= 160` lines post-`rustfmt`; identical test count & green CI. |
| **Cycle 2** | Core Engine Decomposition (`Stage R2`) | `R2.1`–`R2.396` (**DONE** — `100%` of eligible `crates/*` `.rs` files `<= 160`L; only pinned `crates/core/tests/noise.rs` 299L remains) | Completed through Wave 145 (`R2.396`); next decomposition target is sequential `R1.1`–`R1.9` on `apps/wavcraft/src/app.rs` (`18,119`L). | Every touched core/workspace file `<= 160` lines; all public re-exports preserved; `cargo test --workspace` green. |
| **Cycle 3** | Instructional Annotations & Code Map (`Stage R3`) | `R3.1`–`R3.5` | **Fully parallel:** `R3.1`–`R3.4` touch disjoint modules (comments only). Run `R3.5` to finalize `docs/code-map.md` sync after wave trains merge. | `cargo doc --no-deps --workspace` zero warnings; 100% of `.rs` files indexed in `docs/code-map.md`. |
| **Cycle 4** | Finish v1.0 & Design Pass (`Stages 1–6`) | Finish remaining `1.0` items (`B2.9`/`#1590`, `L1.9`–`L1.19`, `K4.5`–`K5.4`, `M1.6`–`M4.6`, `S5.6`–`S5.7`), then `Stage 6` (`S6.1`–`S6.9`) | `K4`/`K5`, `L1`–`L5`, `M1`–`M4`, and `S5.6`/`S5.7` advance in parallel once `L1.9` lands. `S6.1` → `S6.2` → parallel `S6.3`–`S6.8` (`#1726`–`#1731`) → owner sign-off `S6.9`. | All 75 v1 items complete, 3-hour soak passes (`< 1536 MB` RSS, `0` underruns), `S6.9` signed off → ship **1.0**. |
| **Cycle 5** | Horizon Wave (`Stage 7: P1–P6`) | `P1.1`–`P6.2` (13 steps, pending owner ruling Q13) | **Parallel after Q13:** `P1`, `P3`, `P4`, `P5`, `P6`; run `P2` after `L3.3`/`L4.3`. | Approved Horizon features shipped (in 1.0 or 1.1 wave per Q13). |
| **Cycle 6** | Audition Parity (`Stages 8–9`) | `Stage 8` (`T0`–`T7`) & `Stage 9` (`T8`–`T9`, `#1291`, triaged community requests) | Prioritize `T0` (`C322` disk-backed `SampleSource`) and `#1291` (SoundCraft bump) first, then parallel feature tracks. | Post-1.0 releases tracked against the 384 `After 1.0` issues and `docs/roadmap-audition-parity.md`. |

---

## 3. Standard Sub-Agent Execution Protocol

Every LLM picking up a single step from [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) or [ROADMAP.md](ROADMAP.md) MUST follow these 6 steps in order:

1. **Claim the step & verify blockers:** Pick the lowest-numbered unblocked step from the active cycle. If it has a GitHub issue, confirm it is not already `in-progress` and add the `in-progress` label before coding (`AGENTS.md` rule 2).
2. **Read the exact target context first:** Inspect only the files and line ranges listed in the step row, plus their entries in `docs/code-map.md` and any referenced test files. Check `tools/checks/*.sh`, `include_str!` callers, and `apps/wavcraft/src/theme/tests.rs` (`ui_sources()`) before splitting any module.
3. **Touch ONLY the listed files:** Execute the step's **Exact Instructions** verbatim. Keep every touched or new `.rs` file at `<= 160` lines post-`rustfmt`, include a `//!` module header and `///` on every non-test `fn`, and never introduce `.unwrap()`, `.expect(`, `panic!`, `todo!`, `unimplemented!`, `unsafe`, whole-file RAM reads (I7), or private details (`AGENTS.md` rule 8).
4. **Preserve module mounting invariants:** Any file mounted via `#[path = "<name>.rs"]` (such as `app.rs` test modules) or integration/example roots (`tests/<name>.rs`, `examples/<name>.rs`) must declare child submodules with explicit `#[path = "<stem>/<child>.rs"] mod <child>;` and update any `Command::new(current_exe()) --exact` test filters.
5. **Run the full verification gate locally:**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
6. **Update `ROADMAP.md` & `docs/code-map.md`:** Record moved or newly created `.rs` files in `docs/code-map.md` / `docs/code-map-2026-12-19-delta.md` and `docs/roadmap-stage-r.md`.

---

## 4. Tracker Housekeeping Checklist

- [ ] Close `#38` (`G3` complete), `#60` (resolved by `S5.8` `#1700`), and `#1581` (duplicate of `#1590`).
- [x] Review `#1836` (`K4.5` / `#1668`): closed; the hum fix runs the DeHummer.
- [ ] Unblock / record hardware runs on `#1676` (`M2.6`), `#1590` (`B2.9`), `#1634` (`N1.7`), and `#1635` (`N3.6`).
- [ ] Triage unmilestoned community feature requests `#1337`, `#1555`, `#1630`, `#1631`, and `#1708` onto `After 1.0`.
