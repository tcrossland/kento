# Plan: kento takes up kento-jpeg   (approved 2026-12-21)

**Status:** done (2026-12-21)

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

## Stage 1 — The swap   [done]
Suggested model: Sonnet 5.5 (a judgement, not from a measured run): mechanical, and the tests judge it. Opus 5.5 if a
test fails for a reason other than recorded output.

- [x] `Cargo.toml`: `kento-jpeg = "0.1.0"`; `zune-jpeg` and `image`'s `jpeg` feature go; the comment on pins corrected;
      `zune-jpeg = "=0.5.17"` a dev-dependency. The three lockfiles remade with the command in `ci.yml`.
- [x] `src/decode.rs`: `jpeg` calls `kento_jpeg::open` with limits wide open, then `within`, so a picture too large is
      refused in kento's words before any pixel is decoded, then `decode`. The end-of-image check, `Simd` and
      `decode_with` go.
- [x] Tests: each JPEG fixture's pixels are zune-jpeg 0.5.17's, in place of the test with its vector code off; and a
      4:1:1 JPEG, which kento used to read, is refused.
- Acceptance: only the tests that hold recorded output fail, and `cargo tree -e normal -i zune-jpeg` finds nothing.

## Stage 2 — The recorded output   [done]
Suggested model: Opus 5.5 (a judgement): it turns on what the changes look like.

- [x] The expected traces, SVGs and `compare.json` made again as `tests/fixtures/README.md` says, then the stage hashes
      blessed. No PNG case's hash moves.
- [x] The bench's originals traced by the old and new builds: the pixels that differ, the scores and the times recorded,
      and the pictures of the worst looked at.
- [x] The groups of hashes that moved, and why, under Deviations.
- Acceptance: every test passes on macOS, and in `kento.wasm` and the browser page's build.

## Stage 3 — Documents and licence   [done]
Suggested model: Sonnet 5.5 (a judgement): text, checked by the review.

- [x] `CLAUDE.md`, `docs/architecture.md`, `src/lib.rs`, `README.md`, the fixtures' README and `ci.yml`'s comments: the
      decoding exception is PNG alone, and the exact pins are `image` and `libm`.
- [x] The time and memory figures in `docs/architecture.md` that come from a large JPEG, measured again.
- [x] ADR 0006: kento decodes JPEG with a crate of its own.
- [x] The IJG's notice in `README.md`, which the native archives carry, and on the browser page.
- [x] `CHANGELOG.md`: every trace of a JPEG changes, and why; the JPEGs now refused; the pin gone.
- [x] The `decode` fuzz target run for five minutes from the fixtures.
- Acceptance: no tracked text outside archived plans, notes and the changelog says kento decodes with zune-jpeg.

## Stage 4 — Review and merge   [done]
Suggested model: Opus 5.5 (a judgement).

- [x] The pre-merge review, then the pull request, with CI started by hand on the branch too, for macOS.
- Acceptance: the Definition of Done.

---

## Deviations

- 2026-12-21, Stage 1 — kento-jpeg 0.1.0 was published first, from its commit d418c3c, with its CI passed on all four
  platforms. The swap was made by Sonnet 5.5, as suggested, and the other stages by Opus 5.5, in the same session.
- 2026-12-21, Stage 2 — 233 of the 413 stage hashes moved, all in cases whose original is a JPEG, and no PNG case's:
  - the decoded pixels and what follows from them, in all 15 `jpeg…` and `progressive` cases of the pixel stage;
  - `rectify-bare` and `rectify-photograph`, whose original is the Great Wave;
  - `curves-` and `draw-` for `jpeg-grey`, `jpeg-line-spray`, `jpeg-only` and `progressive`. `jpeg-444`'s didn't move:
    1.6% of its pixels change, and none changes ink;
  - `score-`, `survey-` and `measure-` for all five JPEG curve cases, which read the original's own pixels;
  - `init-jpeg`, `init-jpeg-8` and `init-jpeg-grey`.
  The remade Python traces match kento's byte for byte.
- 2026-12-21, Stage 2 — how far the pixels moved, by fixture, against zune-jpeg 0.5.15: grey 1.1% of them, 4:4:4 1.6%,
  4:2:2 16%, the 4:2:0 ones 26–40% and YCCK 33%, by at most 5 levels of 255.
- 2026-12-21, Stage 2 — the bench's 19 artworks at their four levels, old build against new: 0.8–20% of drawn pixels
  differ, most on `grande-jatte-study` (20% at low) and `mada-primavesi` (18% at low). Colour scores move by at most
  0.07 and structure by at most 0.0012, either way. In 2× crops of those two at medium, outlines sit a pixel or two
  apart and a few small patches come or go. Times, best of three at medium on 15 of them, are 0.999 to 1.020 of the old
  build's.
- 2026-12-21, Stage 3 — the large JPEG's figures in `docs/architecture.md` are left as they are. `kento rectify` on a
  new 100-megapixel JPEG of noise, one run each, takes 1.87 GB with either build, 3.1 s before and 2.8 s after. In
  `kento.wasm` it takes 1.95 GB and 4.1 s before, 1.89 GB and 4.1 s after. So the new decoder raises none of them.
- 2026-12-21, Stage 3 — `kento-jpeg` carries the IJG's terms, which weren't in kento-jpeg's plan for this stage: the
  README and the browser page now have the sentence they ask for.
- 2026-12-21, Stage 3 — the `decode` fuzz target, seeded with the fixtures, ran 409,622 inputs in 301 s on `bdddfb0`'s
  code with no panic, timeout or input over the memory limit.
- 2026-12-21 — checks run, on macOS aarch64. On `bdddfb0`: `cargo build --release`, `cargo test` (388 passed), `cargo
  clippy --all-targets -- -D warnings`, `cargo fmt --check`, the fuzz targets' clippy and `cargo publish --dry-run`,
  all clean. On `54f255b`, whose code is the same: `cargo test --release` (388 passed), the unit tests in Wasm under
  Wasmtime 51.0.2 (316 passed), and the stage and curve tests on `kento.wasm` (40 passed) and on the browser page's
  build under Node (22 passed, with CI's 18 skips), clean, with clippy for both Wasm targets. `cargo tree -e normal -i
  zune-jpeg` finds nothing.
- 2026-12-21, Stage 4 — pre-merge review of `2dfe361..31da484`, thorough: `/code-review high` found no important
  issues, then `minnel:code-reviewer` on Sonnet (61k tokens, about 12 minutes from start to report) found nothing
  Critical, no Warnings and two Suggestions. Its 150-megapixel progressive JPEG took `kento rectify` 1.46 GB.
  Taken: `src/lib.rs` and `Cargo.toml` said every version of kento-jpeg gives the same pixels, which it doesn't
  promise. The other, that CMYK follows zune-jpeg's arithmetic, asked for no change. No re-run is due.
- 2026-12-21, Stage 4 — checks run again on `fca5d96`, which changes only comments: `cargo build --release`, `cargo
  test` (388 passed), clippy, `cargo fmt --check` and `cargo doc` with warnings refused, all clean, and `cargo publish
  --dry-run` on the commit after it, clean.
- 2026-12-21, Stage 4 — PR 85 merged as `df610ec`, with every CI job passed on `0588f05`, macOS included. The macOS
  job was cancelled the first time, when GitHub had no runner free, and passed when run again.

## Decisions
- 2026-12-21 — kento-jpeg is published before kento changes — because kento's CI dry-runs a publish, which can't pass
  on a git dependency.
- 2026-12-21 — kento-jpeg has an ordinary version requirement, not `=` — because a moved pixel is a bug in it, and an
  exact pin would bring back the conflict this removes. The lockfile and the stage hashes still catch a change.

## Corrections
- 2026-12-21 — the plan first proposed had kento change before kento-jpeg was published; the user put publishing first.
- 2026-12-28 — retro: 1 escaped of 1 fix since 27bcb15 (a3a6108, repairing e27f5d9: the bench accepted one SHA-256
  for each original, and the Met began serving other files of three pictures)
