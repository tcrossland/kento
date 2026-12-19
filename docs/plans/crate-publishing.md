# Plan: kento on crates.io   (approved 2026-12-19)

**Status:** in progress — Stage 1 of 4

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

- The first `cargo publish`: run by hand after this merges.
- Publishing later releases from CI with crates.io's trusted publishing, which needs the crate to exist first:
  a pull request of its own after the first publish.
- kento's image operations as a library of their own (the backlog's Later item): this plan only narrows what is
  public today.

---

## Stage 1 — The manifest   [current]
Suggested model: Sonnet 5.5 (a judgement, not from a measured run): mechanical, and `cargo publish --dry-run`
checks it.

- [ ] Remove `publish = false`. Add `homepage` (the tracing page), `keywords` and `categories` — files:
  `Cargo.toml`
- [ ] An `include` list: `src/`, `schema/`, `README.md`, `LICENSE`, `CHANGELOG.md`. Cargo adds `Cargo.lock`
  itself, since the crate has a binary.
- [ ] Pin `zune-jpeg`, `image` and `libm` with `=` at the versions `Cargo.lock` holds, each with a comment saying
  why: they decide the pixels and the floats, and the stage hashes are checked against these versions only.
  `serde` and `serde_json` keep their ranges.
- Acceptance: `cargo publish --dry-run --locked` passes, and `cargo package --list` shows only what `include`
  names.

## Stage 2 — The public API   [not started]
Suggested model: Opus 5.5: deciding what stays public is a SemVer promise.

- [ ] Make the internal modules `pub(crate)`: `blocks`, `fit`, `key`, `loops`, `path`, `rectify`, `resize` and
  `window`, unless a caller outside the crate needs one — files: `src/lib.rs`
- [ ] Keep public what the callers use or a public signature names. The callers are the command line
  (`src/main.rs`), `web/`, `fuzz/` and `tests/`. Where a public signature names an internal type, re-export it
  from a public module; the compiler's private-in-public errors give the list.
- [ ] `#![forbid(unsafe_code)]`: kento has no unsafe code of its own.
- Acceptance: `cargo build`, `cargo test`, `cargo clippy` on the root, on `web/` for `wasm32-unknown-unknown` and
  on `fuzz/` all pass, with the stage hashes unchanged.

## Stage 3 — The documentation   [not started]
Suggested model: Opus 5.5 for the crate-level docs, which a stranger reads first; Sonnet 5.5 could write the item
comments once the public list is settled.

- [ ] `#![warn(missing_docs)]`, and a doc comment on each public item that lacks one: one or two sentences, as
  the rest of the code is written — files: `src/`
- [ ] The crate-level docs gain a short `no_run` example: read settings and an original, trace, and write the SVG.
- Acceptance: `cargo doc --no-deps` gives no warnings; the front page and its list of modules read well to
  someone who has never seen kento.

## Stage 4 — README, CI and changelog   [not started]
Suggested model: Sonnet 5.5: settled text and one CI step.

- [ ] The README's relative links become absolute `https://github.com/tcrossland/kento/blob/main/...` links, and
  Try it gains `cargo install kento --locked`, with a line on why `--locked` matters, and a two-line note on the
  library pointing to docs.rs — files: `README.md`
- [ ] A CI step that runs `cargo publish --dry-run --locked`: it builds the crate from its packaged files alone,
  so a file left out of `include` fails the pull request — files: `.github/workflows/ci.yml`
- [ ] CHANGELOG, Unreleased: Added, the crate on crates.io; Changed, the library's internal modules no longer
  public — files: `CHANGELOG.md`
- [ ] Remove the backlog item — files: `docs/backlog.md`
- Acceptance: the Definition of Done; a thorough pre-merge review, since the change alters the public surface and
  pins the decoders behind the same-bytes invariant.

---

## Deviations

## Decisions
- 2026-12-19 — One crate for the library and the command line, not two — because the command line is a thin
  layer over the library, and one crate keeps one version and one changelog.
- 2026-12-19 — Pin the decoders and `libm` with `=` — because the same-bytes promise depends on their exact
  versions, and a library user's build doesn't read kento's lockfile. A dependent that needs another version of
  one of them gets two copies, which is the cheaper failure.

## Corrections
