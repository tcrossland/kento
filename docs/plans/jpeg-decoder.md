# Plan: kento takes up kento-jpeg   (approved 2026-12-21)

**Status:** in progress — Stage 1 of 4

Stage 7 of [kento-jpeg](https://github.com/tcrossland/kento-jpeg)'s own plan, its `docs/plans/decoder.md`.

## Context

kento writes every pixel operation itself except decoding. JPEG goes through zune-jpeg, pinned to `=0.5.15`: a new
release of it can move every trace, and the pin blocks a library user who needs another version. kento-jpeg decodes
every file in its corpus to libjpeg-turbo 3.2.2's pixels, and its CI passes on macOS aarch64, Linux aarch64, Linux
x86_64 and Wasm.

Tried on a scratch copy of 2dfe361:

- The swap compiles, and all 293 unit tests pass, the refusals of cut-short and too-wide files among them. Only the
  four tests that hold recorded output fail.
- 233 of the 413 stage hashes move. Decoded pixels change on 1–2% of the grey and 4:4:4 fixtures and 16–40% of the
  others, by at most 5 levels of 255.
- `image`'s `jpeg` feature also pulls in zune-jpeg. Format detection works without it.

## Goal

PNG is the only format kento doesn't decode with its own code, and no release of someone else's JPEG decoder can move
a trace.

## Out of scope

- comic-spec's committed traces. comic-spec pins kento 0.3.0's `kento.wasm` by its hash, so nothing breaks there; its
  traces are remade in its own repository when it moves to the release that carries this. Until then `bench/run.py`
  exits 1, and the gallery's pages for JPEG originals say their traces differ from comic-spec's.
- PNG, which stays with `image`.

---

## Stage 1 — The swap   [current]
Suggested model: Sonnet 5.5 (a judgement, not from a measured run): mechanical, and the tests judge it. Opus 5.5 if a
test fails for a reason other than recorded output.

- [ ] `Cargo.toml`: `kento-jpeg = "0.1.0"`; `zune-jpeg` and `image`'s `jpeg` feature go; the comment on pins corrected;
      `zune-jpeg = "=0.5.17"` a dev-dependency. The three lockfiles remade with the command in `ci.yml`.
- [ ] `src/decode.rs`: `jpeg` calls `kento_jpeg::open` with limits wide open, then `within`, so a picture too large is
      refused in kento's words before any pixel is decoded, then `decode`. The end-of-image check, `Simd` and
      `decode_with` go.
- [ ] Tests: each JPEG fixture's pixels are zune-jpeg 0.5.17's, in place of the test with its vector code off; and a
      4:1:1 JPEG, which kento used to read, is refused.
- Acceptance: only the tests that hold recorded output fail, and `cargo tree -e normal -i zune-jpeg` finds nothing.

## Stage 2 — The recorded output   [not started]
Suggested model: Opus 5.5 (a judgement): it turns on what the changes look like.

- [ ] The expected traces, SVGs and `compare.json` made again as `tests/fixtures/README.md` says, then the stage hashes
      blessed. No PNG case's hash moves.
- [ ] The bench's originals traced by the old and new builds: the pixels that differ, the scores and the times recorded,
      and the pictures of the worst looked at.
- [ ] The groups of hashes that moved, and why, under Deviations.
- Acceptance: every test passes on macOS, and in `kento.wasm` and the browser page's build.

## Stage 3 — Documents and licence   [not started]
Suggested model: Sonnet 5.5 (a judgement): text, checked by the review.

- [ ] `CLAUDE.md`, `docs/architecture.md`, `src/lib.rs`, `README.md`, the fixtures' README and `ci.yml`'s comments: the
      decoding exception is PNG alone, and the exact pins are `image` and `libm`.
- [ ] The time and memory figures in `docs/architecture.md` that come from a large JPEG, measured again.
- [ ] ADR 0006: kento decodes JPEG with a crate of its own.
- [ ] The IJG's notice in `README.md`, which the native archives carry, and on the browser page.
- [ ] `CHANGELOG.md`: every trace of a JPEG changes, and why; the JPEGs now refused; the pin gone.
- [ ] The `decode` fuzz target run for five minutes from the fixtures.
- Acceptance: no tracked text outside archived plans, notes and the changelog says kento decodes with zune-jpeg.

## Stage 4 — Review and merge   [not started]
Suggested model: Opus 5.5 (a judgement).

- [ ] The pre-merge review, then the pull request, with CI started by hand on the branch too, for macOS.
- Acceptance: the Definition of Done.

---

## Deviations

## Decisions
- 2026-12-21 — kento-jpeg is published before kento changes — because kento's CI dry-runs a publish, which can't pass
  on a git dependency.
- 2026-12-21 — kento-jpeg has an ordinary version requirement, not `=` — because a moved pixel is a bug in it, and an
  exact pin would bring back the conflict this removes. The lockfile and the stage hashes still catch a change.

## Corrections
