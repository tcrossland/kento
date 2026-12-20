# Plan: kento as a reusable tracing engine   (approved 2026-12-20)

**Status:** in progress — Stage 2 of 4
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

## Stage 2 — no panic on caller input, and a narrow surface   [current]

Model: **Opus 5.5**. Which items stay public is a design choice, and so is how each assert becomes an `Error`.

- [ ] `Rgb` and `Grey`: private fields, accessors `width()`, `height()`, `data()`, `into_data()`, and `new`
      returning `Result<_, Error>`. Update `main.rs`, `web/src/lib.rs`, `fuzz/` and `tests/` — files:
      `src/raster.rs`, and every caller of `.data`, `.width`, `.height`
- [ ] Audit each public item in the 12 public modules. It stays public only if `main.rs`, `web/` or a library caller
      needs it; the rest become `pub(crate)`. Expected: `score::scored`, `difference`, `mapped` and `line`,
      `trace::document`, `paper` and `document_len`, `decode::decode_with` (kept for the SIMD test through a
      `#[doc(hidden)]` path if `tests/` needs it), `starter::frame` and `survey_size`.
- [ ] Each assert still reachable from a public item becomes an `Error` (`Error::Asked` for a caller's sizes).
      Asserts that only guard what validation already ensures stay, as `CLAUDE.md` allows.
- [ ] `#[non_exhaustive]` on `Error`, `Limit`, `Choice`, `draw::Picture`, and the result structs (`Pixels`,
      `Curved`, `Searched`, `score::Scores`, `score::Mapped`, `survey::Survey`, `measure::Measures`,
      `starter::Inks`, `draw::Compared`, `trace::Effort`).
- [ ] Turn on `clippy::missing_errors_doc` and `clippy::missing_panics_doc` for the library, and write the
      `# Errors` sections they ask for.
- [ ] A fuzz target, `fuzz/fuzz_targets/entry.rs`: arbitrary settings JSON, mutated after `parse`, through
      `pixels` and `curves` on a small fixture. Run it locally for ten minutes and record the run in Deviations.
- [ ] CHANGELOG `Unreleased`, marked breaking: picture accessors, the narrowed modules, non-exhaustive types.
- Acceptance: the `-D warnings` clippy run passes with the two lints on; the fuzz run finds no panic; stage hashes
  unchanged; web crate tests pass.

## Stage 3 — typed grids and a typed trace   [not started]

Model: **Opus 5.5**. The types are a design choice, and the JSON a typed trace writes must match today's to the
byte.

- [ ] `Grids { blocks: Grey, line: Option<Grey>, spray: Option<Grey> }`. `pixels` gives it beside `stages`, and
      `Pixels::files()` gives today's PGM outputs — files: `src/lib.rs`, `src/netpbm.rs`
- [ ] `curves_from(&Settings, Grids, Stages, timed)` traces typed grids. The callback form stays for `main.rs`,
      which reads one grid at a time from a folder; both share the checks `layered` does today.
- [ ] A typed `Trace { width, height, layers: Vec<trace::Layer> }`, with `to_json()` giving exactly what
      `trace::document` writes, and `Trace::from_json` built on `draw`'s reader (its size limit and schema checks).
      `trace()`, `Curved` and `Searched` give a `Trace`; `svg::svg` and `draw::drawn` take one, with their byte forms
      as wrappers.
- [ ] Tests: `to_json` equals the stage-hashed trace for every curve fixture; `from_json(to_json(t)) == t`;
      `curves_from` and the callback form give the same trace.
- [ ] CHANGELOG `Unreleased`, marked breaking where a return type changes.
- Acceptance: stage hashes unchanged with `main.rs` and `web/` on the wrappers; the round-trip tests pass.

## Stage 4 — contract docs and examples   [not started]

Model: **Sonnet 5.5**. Prose and examples against a settled API. Move up if the review finds the API awkward to
show.

- [ ] A doctest on each entry point, run by `cargo test`.
- [ ] `examples/trace.rs`, `examples/score.rs`, `examples/survey.rs`, each on a fixture in `tests/fixtures/`.
- [ ] README: a short "As a library" section with the crate-level example; keep "not a general image library".
- [ ] `docs/architecture.md`: the public API and the checks each entry point makes.
- [ ] `docs/backlog.md`: the image-operations item stays in "Later / maybe", reworded to start from this API.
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

## Decisions
- 2026-12-20 — settings are re-checked at every public entry point, not held in a validated newtype — so a caller who mutates a `Settings` after `parse` is still refused.
- 2026-12-20 — grids and the trace get typed forms, with the byte forms kept as wrappers — so a Rust caller needs no re-parse, and `main.rs` and `web/` keep their files.
- 2026-12-20 — caller input never causes a panic — it is refused with an `Error`.

## Corrections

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
