# Plan: kento as a reusable tracing engine   (approved 2026-12-20)

**Status:** done (2026-12-21)
<!-- The backlog's "Now (this plan)" item names this file. -->

## Context

kento 0.6.0 is on crates.io, and `src/lib.rs` is already the engine with `main.rs` and `web/` as thin callers. A Rust
caller outside the crate still meets four gaps (checked against main at `6b9074f`):

- **Settings can skip their checks.** `Settings` and its parts have public fields and no `#[non_exhaustive]`. A caller
  can mutate them after `settings::parse`, and only some entry points check again (`starter_inks` re-checks the
  frame; `pixels` only checks that `blocks` is present via `sortable`).
- **Caller input can panic.** `Rgb::new` and `Grey::new` assert the byte count (`src/raster.rs:28,50`). Their fields
  are public, so any picture can be inconsistent. `score::scored`, `difference`, `mapped` and `line` are public
  and assert equal sizes (`src/score.rs:108-189,562`).
- **The surface is wider than the engine.** About 90 public items across 12 public modules, many only helpers for
  `main.rs` (`trace::document`, `decode::decode_with`, `starter::frame`). Adding a field to a result struct or a
  variant to `Error` is breaking, because none is `#[non_exhaustive]`.
- **The interface is file formats.** `Pixels.outputs` are PGM bytes, `curves` reads grids through a callback keyed
  by file name (`"blocks.pgm"`), and a trace is a JSON `String`, so a Rust caller re-parses what kento just wrote.

Decided: re-check settings at every entry point (not a validated newtype); add typed grids and a
typed trace, with the byte forms as thin wrappers; no panic on caller input.

## Goal

A Rust caller can use the engine (`pixels`, `curves`, `search`, `trace`, and the measures) through a narrow,
documented, typed API that refuses bad input with an `Error` and never panics on it, while every output byte
stays as it is.

## Out of scope

- The separate crate of deterministic image operations (the public backlog's "Later / maybe" item). That needs the
  crate-private modules made public again; this plan keeps them private.
- Replacing `Settings` as the engine's input with explicit parameters. For the engine, the settings are the input.
- Python or WASI bindings (ADR 0002's component is its own backlog item).
- A semver-checking tool in CI. Its licence must be read before it can be proposed, so it stays a later item.
- Raising the version. The changes collect under `Unreleased`, and the user cuts 0.7.0.

## Where it runs

Each stage runs in its own worktree off `main`. One branch and PR a stage. Stage 1's first commit writes this plan
as `docs/plans/engine-api.md` and names it under the backlog's "Now (this plan)". Each stage's last commit names the
next stage in the status line and the stage markers.

## Invariant for every stage

No stage hash moves: `cargo test --test stages` passes without `KENTO_BLESS`, and `tests/fixtures/stages.sha256`
is unchanged. The web crate builds and its tests pass (`web/`), and the fuzz targets build (`fuzz/`).

---

## Stage 1 — settings checked at every entry   [done]

Model: **Sonnet 5.5**. The design is settled and the work is easy to check, but it touches many entry points.
Move up to Opus 5.5 if the check turns out to need state that `parse` has and `&Settings` doesn't.

- [x] Split `settings::checked(Settings)` (`src/settings.rs:302`) into `pub fn check(&Settings) -> Result<(), Error>`,
      and have `parse` call it — files: `src/settings.rs`
- [x] Call `settings::check` first in every public entry point in `src/lib.rs`: `pixels`, `curves`, `search`,
      `picture`, `picture_size`, `traced`, `traced_picture`, `score`, `score_and_difference`, `scored_against`,
      `mapped`, `survey_checked`, `survey`, `measure_checked`, `measure`, `starter_inks`, `trace`. Drop the frame
      re-check `starter_inks` does today, which `check` covers.
- [x] `#[non_exhaustive]` on `Settings`, `Rectify`, `Corners`, `Blocks`, `Only`, `Key`, `Line`, `Spray`, `Curves`,
      `Focus` and `Over`. Add `Default` where the JSON has one, so a caller can still build settings by mutation.
- [x] Tests: one table-driven test that changes each bound after `parse` (frame, ink count, tolerance, decimals,
      a focus box, an ink index in `only`) and expects `Error::Settings` from each entry point. The existing
      `a_starters_inks_are_refused_for_a_frame_without_area` (`src/lib.rs:1285`) becomes one of its rows.
- [x] CHANGELOG `Unreleased`: settings changed after `parse` are refused; the settings structs are non-exhaustive.
- Acceptance: the table test passes, and so do `cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check`; stage hashes unchanged.

## Stage 2 — no panic on caller input, and a narrow surface   [done]

Model: **Opus 5.5**. Which items stay public is a design choice, and so is how each assert becomes an `Error`.

- [x] `Rgb` and `Grey`: private fields, accessors `width()`, `height()`, `data()`, `into_data()`, and `new`
      returning `Result<_, Error>`. Update `main.rs`, `web/src/lib.rs`, `fuzz/` and `tests/` — files:
      `src/raster.rs`, and every caller of `.data`, `.width`, `.height`
- [x] Audit each public item in the 12 public modules. It stays public only if `main.rs`, `web/` or a library caller
      needs it; the rest become `pub(crate)`. Expected: `score::scored`, `difference`, `mapped` and `line`,
      `trace::document`, `paper` and `document_len`, `decode::decode_with` (kept for the SIMD test through a
      `#[doc(hidden)]` path if `tests/` needs it), `starter::frame` and `survey_size`.
- [x] Each assert still reachable from a public item becomes an `Error` (`Error::Asked` for a caller's sizes).
      Asserts that only guard what validation already ensures stay, as `CLAUDE.md` allows.
- [x] `#[non_exhaustive]` on `Error`, `Limit`, `Choice`, `draw::Picture`, and the result structs (`Pixels`,
      `Curved`, `Searched`, `score::Scores`, `score::Mapped`, `survey::Survey`, `measure::Measures`,
      `starter::Inks`, `draw::Compared`, `trace::Effort`).
- [x] Turn on `clippy::missing_errors_doc` and `clippy::missing_panics_doc` for the library, and write the
      `# Errors` sections they ask for.
- [x] A fuzz target, `fuzz/fuzz_targets/entry.rs`: arbitrary settings JSON, mutated after `parse`, through
      `pixels` and `curves` on a small fixture. Run it locally for ten minutes and record the run in Deviations.
- [x] CHANGELOG `Unreleased`, marked breaking: picture accessors, the narrowed modules, non-exhaustive types.
- Acceptance: the `-D warnings` clippy run passes with the two lints on; the fuzz run finds no panic; stage hashes
  unchanged; web crate tests pass.

## Stage 3 — typed grids and a typed trace   [done]

Model: **Opus 5.5**. The types are a design choice, and the JSON a typed trace writes must match today's to the
byte.

- [x] `Grids { blocks: Grey, line: Option<Grey>, spray: Option<Grey> }`. `pixels` gives it beside `stages`, and
      `Pixels::files()` gives today's PGM outputs — files: `src/lib.rs`, `src/netpbm.rs`
- [x] `curves_from(&Settings, Grids, Stages, timed)` traces typed grids. The callback form stays for `main.rs`,
      which reads one grid at a time from a folder; both share the checks `layered` does today.
- [x] A typed `Trace { width, height, layers: Vec<trace::Layer> }`, with `to_json()` giving exactly what
      `trace::document` writes, and `Trace::from_json` built on `draw`'s reader (its size limit and schema checks).
      `trace()`, `Curved` and `Searched` give a `Trace`; `svg::svg` and `draw::drawn` take one, with their byte forms
      as wrappers.
- [x] Tests: `to_json` equals the stage-hashed trace for every curve fixture; `from_json(to_json(t)) == t`;
      `curves_from` and the callback form give the same trace.
- [x] CHANGELOG `Unreleased`, marked breaking where a return type changes.
- Acceptance: stage hashes unchanged with `main.rs` and `web/` on the wrappers; the round-trip tests pass.

## Stage 4 — contract docs and examples   [done]

Model: **Sonnet 5.5**. Prose and examples against a settled API. Move up if the review finds the API awkward to
show.

- [x] A doctest on each entry point, run by `cargo test`.
- [x] `examples/trace.rs`, `examples/score.rs`, `examples/survey.rs`, each on a fixture in `tests/fixtures/`.
- [x] README: a short "As a library" section with the crate-level example; keep "not a general image library".
- [x] `docs/architecture.md`: the public API and the checks each entry point makes.
- [x] `docs/backlog.md`: the image-operations item stays in "Later / maybe", reworded to start from this API.
- Acceptance: `cargo test` runs the doctests and builds the examples; `cargo doc --no-deps` gives no warnings.

---

## Deviations
- 2026-12-20, Stage 1 — `Default` is on more than "where the JSON has one": every struct made `#[non_exhaustive]` has
  one (and `Ink`), because a caller outside the crate can no longer write a struct literal, and the parts with
  required keys (`Blocks`, `Key`, `Curves` and the rest) have no other way to be built by assignment. A key with a
  JSON default has it (`Settings.version`, `Rectify.saturation`, `Curves.coarseness`); the others are zero, and
  `settings::check` refuses `Settings::default()` (frame of no area) and a default `Curves` (grid 0) until they are given.
- 2026-12-20, Stage 1 — the entry-point list matches `grep '^pub fn' src/lib.rs`: the 17 named, and five helpers
  that need no check (`coarsened`, `traceable`, `sortable`, `focus_boxes`, `starter`, which takes no settings).
  The table test reads `lib.rs` and fails if a new `pub fn` is in neither list.
- 2026-12-20, Stage 1 — `starter_inks` dropped its `within_size` frame check, as asked. `settings::check` refuses a
  frame without area only, as `checked` did, so a frame over `decode::MOST_SIDE` or `MOST_SIZE_PIXELS` is now refused
  by the survey's `picture_size` as `Error::Asked`, not by `starter_inks` as `Error::Settings`. It is still refused,
  and `starter::scaled` cannot overflow or panic for any frame with area (its `side` is at most `u32::MAX`; its
  doc comment now says so).
- 2026-12-20, Stage 1 — the wasm32-wasip2 stage-hash run (`KENTO_WASM=… cargo test --test stages --test curves`) was
  not made locally; CI runs it. `web/` has no tests of its own beyond its build.
- 2026-12-20, Stage 1 — verification, each on `f6f568b` (the feature commit; the later commits change only `docs/`
  and the reviewer's notes). All made in the worktree, exit 0:
  - `cargo build --release`
  - `cargo test`: every binary passes (286 lib tests; 28, 24, 12, 6 and 1 in the others); about 3.5 minutes, 175 s of it
    in one integration binary
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo fmt --check`
  - `cargo clippy --locked --manifest-path fuzz/Cargo.toml --target-dir target -- -D warnings`
  - `git diff --exit-code tests/fixtures/stages.sha256`: unchanged; `KENTO_BLESS` not used
  - `./web/build.sh`
  The table test was checked to bite: with the check removed from `mapped`, it failed ("mapped is not refused for
  version").
- 2026-12-20, Stage 1 — first `/minnel:premerge`: range `cb535b7..cfd346d`, thorough (`high`, since the change
  guards caller input), `/code-review high` then `code-reviewer` on Sonnet; the reviewer took 2 minutes and 84k
  tokens. No Critical findings. Two Warnings fixed in `738a708`: `settings::check` passed a NaN in
  `curves.focus.boxes` and never looked at `blocks.only` boxes, so both now refuse a value that is not finite (two
  rows added to the table test); and `docs/architecture.md` now names the re-check. Suggestions taken: shorter
  CHANGELOG entries, two comments pointing at `settings::check`, and the table test's doc saying it holds each entry
  point to its behaviour and not its call site. Not taken: four `check` calls inside `survey` (linear in the
  settings, small beside the pixel work). Boxes of any finite size in `blocks.only` stay as before (no reach or area
  test), so no existing settings change meaning.
- 2026-12-20, Stage 1 — verification again on `738a708` (`9f124a6` adds only the reviewer's notes), all exit 0:
  `cargo build --release`; `cargo test` (286, 24, 28, 6, 12 and 1 passed; 173 s in the slowest binary);
  `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`; the fuzz crate's clippy; `./web/build.sh`;
  `git diff --exit-code cb535b7 -- tests/fixtures/stages.sha256` unchanged.
- 2026-12-20, Stage 1 — re-run of the review: range `cfd346d..HEAD` (the fixes), light (`low`), `code-reviewer` on
  Sonnet. No Critical findings and both Warnings confirmed fixed. One Suggestion taken: the rewrapped
  `docs/architecture.md` sentence.
- 2026-12-20, Stage 2 — Stages 1 and 2 share one branch and pull request (#81), at the user's request, in place of
  a pull request a stage.
- 2026-12-20, Stage 2 — `Rgb` and `Grey` fields are `pub(crate)`, not private: code outside the crate sees only the
  accessors and the fallible `new`, and the crate's own code keeps its direct reads. The crate builds pictures with
  `pub(crate) fn of`, which keeps the old assert as a guard on what the crate itself counted. `new` counts the bytes
  in a `u128`, so a size whose product passes a 32-bit `usize` (wasm32) is refused rather than wrapped.
- 2026-12-20, Stage 2 — narrowed beyond the plan's expected list, each used by no caller outside the crate:
  `decode::decode_opaque` and `Simd`, `draw::drawn_layer`, `settings::within_size` and `within_sides`,
  `score::Region::whole`, `Error::trace` and `Error::layer`, `coarsened` and `Rgb::at` (which indexes without a
  check). `decode::decode_with` needed no `#[doc(hidden)]` path: only `decode`'s own tests use it, and its
  `Simd::Off` is marked dead outside tests. Kept public: `trace::Layer`, which Stage 3's typed trace exposes;
  `score::Region`, in `survey_checked`'s return type; and `Error::kind`, `json`, `refusal` and `error::Refusal`, the
  error API `main.rs` uses.
- 2026-12-20, Stage 2 — asserts reachable from a public item, each now an `Error`: `Rgb::new` and `Grey::new`;
  `netpbm::pgm`'s `most >= 1` (public, so `pgm` returns a `Result` and the crate's own grids use `pgm_of`); and
  `score::scored` and `score::difference`, reached through `score`, `score_and_difference` and `scored_against`
  when a `Traced` drawn for one frame is scored with settings of another (refused with `Error::Asked`, and the
  focus boxes of the settings it is scored with are checked too). `score::focus_checked`, public, took any frame
  and any boxes: it now counts in a `u128`, and `score::regions` sums each box's ends in an `i128`, the same result
  for every box checked settings allow. `score_and_difference` no longer `expect`s its
  difference. The asserts left guard what `settings::check` or the crate's own sizes ensure.
- 2026-12-20, Stage 2 — `draw::Picture` being non-exhaustive gives `main.rs` and `web/` a wildcard arm, which refuses
  with `Error::Asked`. `main.rs`'s test of the work line builds `trace::Effort` from its `Default`.
- 2026-12-20, Stage 2 — the lints are `#![warn(...)]` in `src/lib.rs`, so `-D warnings` makes them errors. Two
  functions write JSON with an `expect` that can't fire (`Compared::line`, `Refusal::line`): each has a `# Panics`
  section saying so.
- 2026-12-20, Stage 2 — the fuzz target `entry` reads settings JSON, then after a 0 byte any number of nine-byte
  changes (a field and its value), and joins `.github/workflows/fuzz.yml`'s matrix with a dictionary,
  `fuzz/entry.dict`; `docs/architecture.md` names it. Settings that pass the check are traced only when every grid
  and the corners' size are at most 2^17 pixels. Ten minutes on the tree committed as `959e8a6` and `8f942e9`
  (`cargo +nightly-2026-12-17 fuzz run entry fuzz/corpus/entry tests/fixtures -- -max_total_time=600
  -rss_limit_mb=4096 -timeout=10 -dict=fuzz/entry.dict`, seeded with `web/examples/*.json`): 1,793,439 runs, about
  2,984 a second, 10,519 inputs added to the corpus, peak memory 749 MB, no crash.
- 2026-12-20, Stage 2 — verification on `8f942e9`, all exit 0, with each run's time:
  - `cargo build --release` (3 s)
  - `cargo test` (195 s): 290 lib tests; 24, 28, 6, 12 (171 s) and 1 in the other binaries
  - `cargo clippy --all-targets -- -D warnings`, with `missing_errors_doc` and `missing_panics_doc` on, and
    `cargo fmt --check`
  - the fuzz crate's clippy (`cargo clippy --locked --manifest-path fuzz/Cargo.toml --target-dir target -- -D warnings`)
  - the web crate's `cargo fmt --check --manifest-path web/Cargo.toml` and its clippy for wasm32-unknown-unknown,
    as `ci.yml` runs them, and `./web/build.sh`
  - `git diff --exit-code cb535b7 -- tests/fixtures/stages.sha256`: unchanged; `KENTO_BLESS` not used
  - for wasm32-wasip2, as `ci.yml` runs them: clippy on all targets; `cargo test --lib --bins` under Wasmtime (290
    and 22 tests); the release build; and `KENTO_WASM=… cargo test --locked --release --test stages --test curves`
    (28 and 12 tests), the stage hashes from `kento.wasm`
- 2026-12-20, Stage 2 — `/minnel:premerge`: range `80481b9..d706d06`, thorough (`high`, since it changes guards on
  caller input and narrows the public API across modules), `/code-review high` then `code-reviewer` on Sonnet; the
  reviewer took 2.4 minutes and 100k tokens. No Critical findings. One Warning, fixed in `bce5ff2`: the frame bound
  added to `score::focus_checked` made `mapped` (`kento score` without a trace) refuse frames over 16,384 a side that
  it scored before; it now counts in a `u128` instead, with a test of `mapped` at 20000 × 15000. Not taken: shorter
  CHANGELOG entries (the breaking ones name what a caller must change) and new wording for "private fields" in the
  Stage 2 steps (the Deviations say they are `pub(crate)`). No re-run, as the branch's one re-run came after Stage
  1's review; the fix was checked against the finding instead.
- 2026-12-20, Stage 2 — verification again on `bce5ff2` (`f466dfd` adds only the reviewer's notes), the same
  commands as on `8f942e9`, all exit 0: 291 lib tests natively and under Wasmtime, the rest as before, stage hashes
  unchanged against `cb535b7`, and the wasm32-wasip2 stage-hash run passing.
- 2026-12-20, Stage 3 — on the same branch and PR as Stages 1 and 2 (#81), as asked, not a branch of its own.
- 2026-12-20, Stage 3 — a `Trace`'s fields are private, read through `width()`, `height()` and `layers()`, and only
  the curve stage or `Trace::from_json` makes one, so a `Trace` is always in the schema's form. `svg::svg(&Trace)`
  is infallible for that reason, and `draw::drawn(&Trace)` checks only what depends on the size it is drawn at. The
  byte forms are named `svg::svg_json` and `draw::drawn_json`; `main.rs`, `web/` and the `draw` fuzz target use
  them, so each reads its untrusted trace exactly as before. `trace::Layer` is `#[non_exhaustive]`, and `Grey` and
  `Trace` are re-exported at the crate root beside `Rgb`.
- 2026-12-20, Stage 3 — `Pixels::outputs` is gone rather than kept beside the grids, so the grids aren't held twice;
  `Pixels::files()` writes them, with the largest value of `blocks.pgm` from a private field. The grids are private
  too, read through `grids()` and `into_grids()`, so `files()` writes only grids the pixel stage made (the review's
  Warning, below). `Grids` is
  `#[non_exhaustive]` with `Grids::new(blocks)`, and a caller sets `line` and `spray`. `src/netpbm.rs` needed no
  change.
- 2026-12-20, Stage 3 — both curve forms go through one `each_layer`, handed each grid by its file's name with the
  name a refusal uses: the file form keeps `blocks.pgm` in its messages, and `curves_from` says `grids.blocks`, or
  "none was given" for a grid the settings trace but the caller left out. `trace()` now hands the grids to
  `curves_from`, with no PGM written and read between the stages; its output is unchanged (the stage test's
  `kento trace` check).
- 2026-12-20, Stage 3 — not in the plan, left for later: `draw::compare`, `draw::checked`, `traced` and
  `traced_picture` still take a trace's JSON, and `search` has no typed-grid form. The `entry` fuzz target now
  traces through `curves_from`, and checks that `curves_from` refuses settings `check` refuses.
- 2026-12-20, Stage 3 — verification on the tree committed as `9a505ec` and `b1eb098`, all exit 0. Before the last
  two edits (`web/` reformatted, and `drawn` checked against `drawn_json` in `tests/library.rs`), the full list:
  `cargo build --release`; `cargo test` (292 lib tests; 24, 28, 2, 6, 12 and 1 in the other binaries, the new
  `library` binary 2.2 s); `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`; the fuzz crate's fmt and
  clippy; the web crate's clippy for wasm32-unknown-unknown and `./web/build.sh`; stage hashes unchanged against
  `cb535b7`, `KENTO_BLESS` not used; for wasm32-wasip2, clippy, `cargo test --lib --bins` under Wasmtime (292 and
  22), the release build and the `KENTO_WASM` stage-hash run (28 and 12); and `cargo doc --no-deps` with no warning.
  The web crate's `cargo fmt --check` failed and was fixed. After both edits, again: the release build,
  `cargo test --test library`, clippy and fmt for the crate, the fuzz crate and the web crate, `./web/build.sh` and
  the stage hashes. Five minutes each of the `entry` and `draw` fuzz targets, as `fuzz.yml` runs them: 796,359 and
  3,341,687 runs, peak memory 633 and 569 MB, no crash.
- 2026-12-20, Stage 3 — `/minnel:premerge` on `d8cfe2b..a795545`, thorough: `/code-review high` found no important
  issue. `code-reviewer` (Sonnet, about 103 s, 78k tokens) found nothing Critical and one Warning: a caller could put
  an out-of-range grid into the public `Pixels::grids`, and `files()` would then panic in a debug build or write a
  PGM kento refuses. Fixed in `e17d86e` by making the grids private. Three suggestions were taken in the same commit
  (a long doc line, the changelog's line split, clearer adapter names); fuzzing the typed `drawn` and `svg` was not,
  since `tests/library.rs` checks them against the byte forms the `draw` target fuzzes. No re-run, since the
  branch's one re-run was used after Stage 1; the fix was checked against its finding.
- 2026-12-21, Stage 3 — verification on `e17d86e`, all exit 0: `cargo build --release`; `cargo test` run a target at a
  time (292 lib tests; 24, 28, 2, 6, 12 and 1 in the others); `cargo clippy --all-targets -- -D warnings`;
  `cargo fmt --check`; the fuzz crate's fmt and clippy; the web crate's fmt, its clippy for wasm32-unknown-unknown and
  `./web/build.sh`; `cargo doc --no-deps` with no warning; and stage hashes unchanged against `cb535b7`. The
  wasm32-wasip2 runs and the fuzz targets were not repeated after the fix, which changes no traced output.
- 2026-12-21, Stage 4 — on the same branch and PR (#81). The doctests are on the 18 entry points that take settings,
  on `starter` and on `settings::check`; `traceable`, `sortable` and `focus_boxes`, which only read settings out, have
  none. All run rather than being compiled alone, on the fixture `discs.png` where they need a picture, but for the
  crate's and the README's.
- 2026-12-21, Stage 4 — beyond the plan: the README's example is compiled with the doctests, through a
  `#[cfg(doctest)]` item in `src/lib.rs`; public docs no longer send a reader to private items
  (`fit::Allowance::run`, `decode::decode_opaque`, `score::difference`, `starter::survey_size` and three of
  `survey`'s); and `Trace::width` and `height` say they are the frame's times `curves.grid`, which writing an example
  showed was missing. The examples aren't in the published crate, whose `include` leaves out the tests' pictures.
- 2026-12-21, Stage 4 — verification on the tree committed as `aa16add`, all exit 0, but for one sentence of the README
  reworded after them, when `cargo test --doc` was run again: `cargo build --release`; `cargo test` run a target at a
  time (22 doctests; 292 lib tests; 24, 28, 2, 6 and 12 in the others); `cargo clippy --all-targets -- -D warnings`,
  and for wasm32-wasip2; `cargo fmt --check`; the fuzz crate's fmt and clippy; the web crate's fmt, its clippy for
  wasm32-unknown-unknown and `./web/build.sh`; `cargo doc --no-deps` with no warning; stage hashes unchanged against
  `cb535b7`. The three examples ran, in release, with the output their comments describe.
- 2026-12-21, Stage 4 — `/minnel:premerge` on `a795545..440f54f`, standard, which takes in the Stage 3 fix.
  `/code-review medium` found one important issue, and `code-reviewer` (Sonnet, about 45 s, 45k tokens) confirmed it
  as its one Warning, with nothing Critical and no suggestion: the docs left out that a `rectify.region` outside the
  original is refused with `Error::Settings` after `settings::check` has passed. Fixed in `f9222a7`, with a test over the
  nine functions that can refuse it. No re-run, since the branch's one re-run was used after Stage 1; the fix was
  checked against its finding.
- 2026-12-21, Stage 4 — verification on `f9222a7`: the list above again, all exit 0, with 293 lib tests, but for the
  examples, which it doesn't change.

## Decisions
- 2026-12-20 — settings are re-checked at every public entry point, not held in a validated newtype — so a caller who mutates a `Settings` after `parse` is still refused.
- 2026-12-20 — grids and the trace get typed forms, with the byte forms kept as wrappers — so a Rust caller needs no re-parse, and `main.rs` and `web/` keep their files.
- 2026-12-20 — caller input never causes a panic — it is refused with an `Error`.

## Corrections
- 2026-12-21 — the review of every stage found input that only a library caller can give, or a refusal only a caller
  sees, which the command line's checks had hidden: boxes that are not finite (738a708), a frame bound that refused
  settings `mapped` had scored (bce5ff2), an out-of-range grid put into `Pixels` (e17d86e), and a region outside the
  original missing from the docs (f9222a7).
- 2026-12-21 — the changelog entries of Stages 1, 2 and 3 ran long and listed every item, though the rule asks for one
  short line each. The reviewer said so at each stage.
- 2026-12-21 — the checks on the Stage 3 fix were said to be running for hours while their script waited on a bare
  `cat`; none had run. They were run again from a script with its input closed that prints each exit code.
- 2026-12-21 — retro: 0 escaped of 3 fixes since 6b3e62c

## Review

Each stage's branch gets `/minnel:premerge` before merge, at the depth it proposes (Stage 2 and Stage 3 change
the public surface across modules, so expect `high`). The reviewer runs on Sonnet as the project's working
agreement says, and its notes are committed on the branch.

## Verification (every stage)

```bash
cd /Users/tomc/src/github/tcrossland/kento && cargo build --release && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

Then `git diff --exit-code tests/fixtures/stages.sha256`, and the CI jobs that hold the bytes and the other callers:
`cargo clippy --locked --manifest-path fuzz/Cargo.toml --target-dir target -- -D warnings`, the `wasm32-wasip2`
stage-hash run (`KENTO_WASM=… cargo test --locked --release --test stages --test curves`, as `ci.yml` runs it), and
`./web/build.sh`. Record each command, its result and its commit in the plan's Deviations before the review.

## Model suggestions

These are judgements, not from measured runs. A stage moves up a model if it turns up an unsettled design question,
and down if it shrinks to mechanical edits.
