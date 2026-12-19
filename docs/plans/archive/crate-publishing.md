# Plan: kento on crates.io   (approved 2026-12-19)

**Status:** done (2026-12-19)

## Goal

kento's library and command line on crates.io as one crate: `cargo install kento --locked` installs the command
line, and `kento = "0.x"` adds the library. This plan gets the crate ready to publish; the first `cargo publish`
is run by hand once it has merged, since it can't be undone and takes the name for good.

What stands in the way today (surveyed 2026-12-19 on main at e78294e):

- **The manifest:** `publish = false` refuses the publish, and there are no `keywords`, `categories` or
  `homepage`.
- **What the package holds:** `cargo package --list` gives 307 files, among them `.claude/`, `bench/`, `docs/`,
  `site/` and the test fixtures.
- **The same bytes outside the lockfile:** a library user's build, and `cargo install` without `--locked`,
  resolve their own versions. A newer zune-jpeg, `image` or `libm` could change the decoded pixels or a
  transcendental, breaking the same-bytes invariant without a word.
- **The public API:** all 19 modules are `pub`, so every item in them becomes a SemVer promise, internals such as
  `fit`, `loops`, `window` and `blocks` included. `cargo doc` with `-W missing_docs` reports 73 public items with
  no documentation.
- **The README** links files by relative path, which crates.io's rendering of the README doesn't resolve
  reliably, and gives no `cargo install` route.

## Out of scope

- The first `cargo publish`: run by hand after this merges, and after the 0.5.0 release is cut (version and
  changelog). The `v0.4.0` tag holds the earlier tree, every module public, so publishing straight after the merge
  would put a different tree on crates.io as 0.4.0, and a published version can't be replaced.
- Publishing later releases from CI with crates.io's trusted publishing, which needs the crate to exist first:
  a pull request of its own after the first publish.
- kento's image operations as a library of their own (the backlog's Later item): this plan only narrows what is
  public today.

---

## Stage 1 — The manifest   [done]
Suggested model: Sonnet 5.5 (a judgement, not from a measured run): mechanical, and `cargo publish --dry-run`
checks it.

- [x] Remove `publish = false`. Add `homepage` (the tracing page), `keywords` and `categories` — files:
  `Cargo.toml`
- [x] An `include` list: `src/`, `schema/`, `README.md`, `LICENSE`, `CHANGELOG.md`. Cargo adds `Cargo.lock`
  itself, since the crate has a binary.
- [x] Pin `zune-jpeg`, `image` and `libm` with `=` at the versions `Cargo.lock` holds, each with a comment saying
  why: they decide the pixels and the floats, and the stage hashes are checked against these versions only.
  `serde` and `serde_json` keep their ranges.
- Acceptance: `cargo publish --dry-run --locked` passes, and `cargo package --list` shows only what `include`
  names.

## Stage 2 — The public API   [done]
Suggested model: Opus 5.5: deciding what stays public is a SemVer promise.

- [x] Make the internal modules `pub(crate)`: `blocks`, `fit`, `key`, `loops`, `path`, `rectify`, `resize` and
  `window`, unless a caller outside the crate needs one — files: `src/lib.rs`
- [x] Keep public what the callers use or a public signature names. The callers are the command line
  (`src/main.rs`), `web/`, `fuzz/` and `tests/`. Where a public signature names an internal type, re-export it
  from a public module; the compiler's private-in-public errors give the list.
- [x] `#![forbid(unsafe_code)]`: kento has no unsafe code of its own.
- Acceptance: `cargo build`, `cargo test`, `cargo clippy` on the root, on `web/` for `wasm32-unknown-unknown` and
  on `fuzz/` all pass, with the stage hashes unchanged.

## Stage 3 — The documentation   [done]
Suggested model: Opus 5.5 for the crate-level docs, which a stranger reads first; Sonnet 5.5 could write the item
comments once the public list is settled.

- [x] `#![warn(missing_docs)]`, and a doc comment on each public item that lacks one: one or two sentences, as
  the rest of the code is written — files: `src/`
- [x] The crate-level docs gain a short `no_run` example: read settings and an original, trace, and write the SVG.
- Acceptance: `cargo doc --no-deps` gives no warnings; the front page and its list of modules read well to
  someone who has never seen kento.

## Stage 4 — README, CI and changelog   [done]
Suggested model: Sonnet 5.5: settled text and one CI step.

- [x] The README's relative links become absolute `https://github.com/tcrossland/kento/blob/main/...` links, and
  Try it gains `cargo install kento --locked`, with a line on why `--locked` matters, and a two-line note on the
  library pointing to docs.rs — files: `README.md`
- [x] A CI step that runs `cargo publish --dry-run --locked`: it builds the crate from its packaged files alone,
  so a file left out of `include` fails the pull request — files: `.github/workflows/ci.yml`
- [x] CHANGELOG, Unreleased: Added, the crate on crates.io; Changed, the library's internal modules no longer
  public — files: `CHANGELOG.md`
- [x] Remove the backlog item — files: `docs/backlog.md`
- Acceptance: the Definition of Done; a thorough pre-merge review, since the change alters the public surface and
  pins the decoders behind the same-bytes invariant.

---

## Deviations
- 2026-12-19, Stage 1 — `keywords` are `vectorizer`, `svg`, `image-tracing`, `bitmap` and `deterministic`, not
  `tracing` and `image`: `tracing` is the name of Rust's logging crate, and searching for it on crates.io finds
  its ecosystem.
- 2026-12-19, Stage 1 — The package is 30 files, 601.9 KiB (164.0 KiB compressed). `cargo publish --dry-run`
  warns that each integration test in `tests/` is left out, as `include` means it to be. The unit tests that read
  `tests/fixtures/` with `include_bytes!` are compiled only under `cfg(test)`, so the package builds, but
  `cargo test` from the package alone doesn't: the repository is where the tests run.
- 2026-12-19, Stage 2 — The eight modules are crate-private. Outside them, the command line's test named
  `fit::Work` and `fit::Times` through `trace::Effort`, now re-exported as `trace::Work` and `trace::Times`, and
  `tests/schema.rs` read `window::MOST_WINDOW`, now `settings::MOST_WINDOW`, the bound the settings check.
  `-W unnameable_types` found three more of `fit`'s types reachable through `trace::traced`, `found`, `refitted`
  and `Found`, which only the crate calls: they are `pub(crate)` now. `fit::outline`, `path::path_data` and
  `fit::Allowance::unlimited` were left with only the unit tests calling them, so they are `cfg(test)`.
  `#![forbid(unsafe_code)]` is in `src/main.rs` too.
- 2026-12-19, Stage 2 — Changelog: Changed, the modules no longer public, in this stage's commit rather than
  Stage 4's, as the changelog's rule asks.
- **Recorded checks**, on the working tree after Stage 2 (committed as the next commit after 9be15d1):
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo clippy` on `fuzz/`, on `web/` for
  `wasm32-unknown-unknown` and on the root for `wasm32-wasip2`: all pass. `cargo test`: 322 pass, stage hashes
  unchanged. `-W unnameable_types -W private_interfaces -W private_bounds` on the library: no warnings.
- 2026-12-19, Stage 3 — Two more of `trace`'s types, `Tracing` and `Traced`, are crate-private: only the
  crate's own functions take or give them. The curve stage's four limits are re-exported as `trace::MOST_VISITS`,
  `MOST_POINTS`, `MOST_TRACE_BYTES` and `MOST_STAGE_BYTES`, since `error::Limit`'s docs name them and a caller
  may want them; `Error::Work`'s docs pointed at the now-private `fit::Allowance::run`.
- 2026-12-19, Stage 3 — 58 public items lacked docs once Stage 2 had narrowed the API, not 73. The crate-level
  docs are rewritten for a reader new to kento: what it takes and gives, a `no_run` example (read the settings,
  trace, write the SVG), the two stages, the measures, and the same-bytes promise within one release.
- **Recorded checks**, on the working tree after Stage 3: `cargo doc --no-deps` with `-W missing_docs` gives no
  warnings; the doctest compiles and passes; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
  pass. The front page lists the modules `decode`, `draw`, `error`, `measure`, `netpbm`, `raster`, `score`,
  `settings`, `survey`, `svg` and `trace`.
- 2026-12-19, Stage 4 — The README's library note is `cargo add kento` rather than a version line, so it
  doesn't name a release before it exists. The README and the changelog's Added line are true only once the crate
  is published, so the pull request merges just before the first `cargo publish`. The empty 0.5.0 heading is gone
  from the backlog, its three items done.
- 2026-12-19, Stage 4 — The dry run is a step of CI's `test` job, after the build, on every platform it runs on;
  it took 3.1 s locally, reusing the build's dependencies.
- 2026-12-19, review — Pre-merge review: `minnel:code-reviewer`, thorough (Sonnet, high effort), range
  e78294e..f97f9c9, 150 s, 78,820 tokens, after `/code-review` high. No Critical; two Warnings: the `=` pins
  against library users with the Decision wrong about two copies, and the first publish needing a 0.5.0 cut. Both
  fixed in docs: the Decision corrected, the cost named in the README and the crate docs, and the cut added to Out
  of scope.
- 2026-12-19, review — Re-run of `minnel:code-reviewer`, light (Sonnet, low effort), range 92829fc..92805f7,
  12 s, 23,870 tokens: no Critical or Warning; both Warnings fixed.
- **Recorded checks**, on the working tree after Stage 4 (committed as the next commit after 282600b), macOS
  aarch64: `cargo build --release --locked`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D
  warnings`, `cargo clippy` on `fuzz/`, on `web/` for `wasm32-unknown-unknown` and on the root for `wasm32-wasip2`,
  and `cargo doc --no-deps` with `-D warnings`: all pass. `cargo publish --dry-run --locked`: 30 files, 608.0 KiB
  (165.7 KiB compressed), builds from the package. `cargo test --locked`: 323 pass (the doctest among them), stage
  hashes unchanged.

## Decisions
- 2026-12-19 — One crate for the library and the command line, not two — because the command line is a thin
  layer over the library, and one crate keeps one version and one changelog.
- 2026-12-19 — Pin the decoders and `libm` with `=` — because the same-bytes promise depends on their exact
  versions, and a library user's build doesn't read kento's lockfile. The cost: Cargo keeps one version of a crate
  per semver-compatible range, so a project whose other dependencies need a newer `image` 0.25, `zune-jpeg` 0.5 or
  `libm` 0.2 can't add kento until a kento release moves its pin (checked with a scratch crate, a resolution error
  rather than two copies). Each release moves the pins forward, with the stage hashes re-checked. zune-jpeg 0.5.17
  is already out against the pinned 0.5.15.
- 2026-12-19 — `zune-core`, which zune-jpeg depends on, is not pinned — because it holds the decoder's options,
  byte reader and colour-space names but none of its arithmetic (read in its 0.5.4 source), and kento sets every
  option it relies on itself.

## Corrections
- 2026-12-19 — The plan was offered to start at once, where the maintainer wanted it saved to the local notes
  first and nothing started; saved, then started on request.
- 2026-12-19 — The Decision on pinning said a dependent needing another version of a pinned crate gets two copies;
  Cargo refuses to resolve instead. `/code-review` caught it on PR 62; the Decision, README and crate docs were
  corrected before merge.
- 2026-12-19 — Out of scope had the first publish straight after the merge, with `Cargo.toml` still at 0.4.0,
  whose tag held the earlier tree. The pre-merge review caught it; the publish followed the 0.5.0 cut.
- 2026-12-19 — The 0.4.0 and 0.5.0 GitHub releases were titled with the bare tag, as `/minnel:release` proposes,
  where the first three were titled `kento X.Y.Z`. The maintainer caught it; both were renamed, and CLAUDE.md
  gained a Releases convention (PR 64).
- 2026-12-19 — Two local backlog items were tagged `effort: S` (and one `test`), off the backlog's H/M/L scale and
  feat/fix/debt/chore types. Caught when the maintainer asked what S meant; retagged.
- 2026-12-20 — The reviewer said twice, on PR 61 and PR 64, that the commit trailer should name Sonnet because it
  ran on Sonnet; the trailer names the session's model. Not acted on either time.
- 2026-12-20 — retro: 0 escaped of 0 fixes since b2be467
