# Plan: the pixel stage   (approved 2026-12-15)

**Status:** in progress — Stage 2 of 6

## Goal

A `kento pixels` command that does comic-spec's pixel work (rectify, resize, map to inks, find the line and the
spray) with its own image operations, so the same original and settings give the same bytes on macOS aarch64
and Linux x86_64. comic-spec's `trace_art.py` calls it where it calls ImageMagick today.

## Out of scope

- Curve fitting: a later plan, once this stage is byte-identical across platforms.
- `toned`'s blur and `-wavelet-denoise`: no artwork entry sets `grade` or `denoise` today. Port each when an entry
  needs it.
- The palette survey, scoring and the `--kind` measures: they suggest settings to a person and stay on ImageMagick.
- Matching ImageMagick's bytes: every artwork is retraced and retuned after this plan.
- Relative sizes in the settings: comic-spec passes pixels for now.

## The boundary

```
kento pixels <settings.json> <original> -o <dir> [--stages]
```

- Writes `blocks.pgm` (each pixel's ink index, in the order the settings list the inks), and `line.pgm` and
  `spray.pgm` (0 or 1) when the settings ask for them. `--stages` adds every intermediate picture, for comparing
  two machines' output byte for byte.
- The settings are kento's own JSON schema: versioned, unknown keys refused, sizes in pixels, heights given
  explicitly.
- Dependencies: `zune-jpeg` (JPEG decoding), `image` (PNG decoding only), `serde` and `serde_json`, `libm`. The
  image operations are our own code, so the order of arithmetic is ours on every platform.

---

## Stage 1 — Crate, CLI, decoding and cross-platform CI   [done]
Suggested model: Sonnet 5.5 (settled design, easy to check).
- [x] Cargo crate `kento`, a binary with a library behind it — files: `Cargo.toml`, `src/`
- [x] Settings schema v1, parsed strictly — files: `src/settings.rs`
- [x] Netpbm writing (PGM, PPM) — files: `src/netpbm.rs`
- [x] Decoding JPEG and PNG to 8-bit RGB, and the `region` crop — files: `src/decode.rs`, `src/rectify.rs`
- [x] `kento pixels` writing the stages it has so far
- [x] Small public-domain fixtures, with their sources — files: `tests/fixtures/`
- [x] CI: build, test, clippy and fmt on macOS aarch64 and Linux x86_64; each compares the hashes of every
      stage's output with `tests/fixtures/stages.sha256` — files: `.github/workflows/ci.yml`, `tests/stages.rs`.
      Since 2026-12-15, pull requests run Linux aarch64 in place of macOS (see Deviations).
- Acceptance: CI is green on both platforms and the decoded fixtures hash the same on both. If zune-jpeg's SIMD
  paths differ, decode through zune-jpeg with SIMD off.

## Stage 2 — Rectify   [current]
Suggested model: Opus 5.5 (matching ImageMagick's meaning, with careful floating point).
- [ ] `levelled`: black and white points, as `-level`
- [ ] `saturation`: as `-modulate 100,S`, in HSL
- [ ] `corners`: our own homography solve and bilinear sampling, edge pixels repeated beyond the picture
- Acceptance: each operation tested against hand-worked values; stage hashes identical across platforms.

## Stage 3 — Resize   [not started]
Suggested model: Opus 5.5 (filter design and exactness); Sonnet 5.5 if fixed point lands on the first try.
- [ ] Lanczos3, separable, weights computed through `libm` and applied in fixed point
- Acceptance: a flat picture stays flat, the weights of each output pixel sum to one in fixed point, and the
  hashes are identical across platforms.

## Stage 4 — Blocks   [not started]
Suggested model: Sonnet 5.5 (well specified).
- [ ] Median on a sliding histogram, a channel at a time, edge pixels repeated
- [ ] Nearest ink: sRGB by integer distance, Oklab through `libm`; the first ink wins a tie
- [ ] Mode per ink on the label grid; the lowest index wins a tie
- [ ] `only`: a block kept to boxes gives its pixels outside them to the nearest free ink
- Acceptance: `blocks.pgm` for the fixtures identical across platforms; unit tests for each filter.

## Stage 5 — Line and spray   [not started]
Suggested model: Sonnet 5.5 (well specified).
- [ ] Grey as Rec. 709 luma on the encoded values, in integers
- [ ] `key_smooth` median, the neighbourhood median, the difference clamped at 0, the threshold
- [ ] The spray: the difference turned round, kept over the `spray_over` blocks (`kept_over`)
- Acceptance: `line.pgm` and `spray.pgm` identical across platforms; unit tests for each step.

## Stage 6 — Hook-up in comic-spec   [not started]
Suggested model: Opus 5.5 (the Python side of the boundary, and the tracer's tests).
- [ ] In comic-spec, in its own session and worktree: `trace_art.py` writes kento's settings and reads its
      output, behind a flag, with ImageMagick still the default
- Acceptance: comic-spec's tests pass with either flag; a trace made through kento renders.

---

## Deviations
- 2026-12-15, Stage 1 — CI compares each platform's stage hashes with a committed file
  (`tests/fixtures/stages.sha256`), not with each other in a job of their own: the same check, and it also catches
  a change to the output on one platform alone. `KENTO_BLESS=1 cargo test --test stages` rewrites the file.
- 2026-12-15, Stage 1 — Checked by hand on macOS aarch64: the PNG fixture's decoding and crop match ImageMagick's
  byte for byte; the baseline JPEG's decoding differs from ImageMagick's in 796 of 967,200 pixels, by at most 5
  levels, as two JPEG decoders may.
- 2026-12-15, Stage 1 — Definition of Done commands run on macOS aarch64 on bf2233e: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release` and `cargo test --release` (29 tests)
  passed. CI passed on macOS arm64 and Linux x86_64, so the hashes recorded on aarch64 hold on x86_64.
- 2026-12-15, Stage 1 — After the review: JPEGs are decoded through zune-jpeg directly, in strict mode, so a
  truncated file is refused rather than filled with grey; an original over 16,384 pixels a side or 100 megapixels
  is refused before its pixels are decoded; a test checks zune-jpeg gives the same pixels with its AVX2 and NEON
  code off. The stage hashes didn't change: `image` was already decoding through zune-jpeg. CI run 49516781144
  passed on 8bb4a26 on both platforms (fmt, clippy, build, 38 tests in debug and in release).
- 2026-12-15, Stage 1 — After the follow-up review: strict mode missed a JPEG cut by 4 to 9 bytes, decoding its
  last block from padding, so a JPEG must now end with its end-of-image marker. A file with data after that
  marker is refused too; whether any of comic-spec's originals has such data shows at Stage 6. Grey and 4:4:4
  JPEG fixtures join the SIMD test and the stage hashes, so CI's x86_64 job checks AVX2 on each colour path the
  fixtures have. On 7815d28, before commit, the Definition of Done commands passed on macOS aarch64 (39 tests in
  debug and in release), and CI run 49521298913 passed on both platforms, with SIMD on and off identical.
- 2026-12-15, Stage 1 — macOS runners queued for up to 5 minutes, so pull requests now run CI on Linux aarch64
  and x86_64, and macOS aarch64 joins on pushes to main and runs started by hand. Linux aarch64 checks the NEON
  paths and aarch64 code generation; what it can't check is a call into the platform's maths library, which
  kento avoids by using `libm`. The hashes are still recorded on macOS, where the Definition of Done runs the
  tests before each commit.

## Decisions
- 2026-12-15 — Mode per ink, not per channel — on a grid of ink indices it is simpler, and it drops the second
  mapping that a per-channel mode needs; every artwork is retraced anyway.
- 2026-12-15 — Resize with Lanczos3 in fixed point — ImageMagick's filter family when shrinking, so less
  retuning, and exact on every platform.
- 2026-12-15 — Our own image operations, not `imageproc` or `fast_image_resize` — their platform-specific SIMD
  paths are the drift this project removes.
- 2026-12-15 — Originals up to 16,384 pixels a side and 100 megapixels — room for a large museum scan (the Met's
  Great Wave is 3,859 × 2,594). The decoded picture is 300 MB at the limit; the review measured a run's peak at
  1.2 to 2 GB with `--stages`, depending on the format, so a crafted file can't take more than that.
- 2026-12-15 — Netpbm output — self-describing, trivial to parse and viewable; `trace_art.py` already reads PPM.

## Corrections
