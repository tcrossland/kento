# Plan: the pixel stage   (approved 2026-12-15)

**Status:** in progress — Stage 4 of 6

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

## Stage 2 — Rectify   [done]
Suggested model: Opus 5.5 (matching ImageMagick's meaning, with careful floating point).
- [x] `levelled`: black and white points, as `-level`
- [x] `saturation`: as `-modulate 100,S`, in HSL
- [x] `corners`: our own homography solve and bilinear sampling, edge pixels repeated beyond the picture
- Acceptance: each operation tested against hand-worked values; stage hashes identical across platforms.

## Stage 3 — Resize   [done]
Suggested model: Opus 5.5 (filter design and exactness); Sonnet 5.5 if fixed point lands on the first try.
- [x] Lanczos3, separable, weights computed through `libm` and applied in fixed point
- Acceptance: a flat picture stays flat, the weights of each output pixel sum to one in fixed point, and the
  hashes are identical across platforms.

## Stage 4 — Blocks   [current]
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
- 2026-12-15, Stage 2 — `levelled` and `saturation` read their percentages to a hundredth (`round(p × 100)`) and
  then work in integers, rounding half up; the settings refuse levels that meet once so read, and saturation over
  1,000%. `saturation` uses the closed form of HSL's chroma scaling, `L + k(v − L)` a channel at a time, with no
  HSL round trip. On `great-wave-crop.png` both match ImageMagick 7.1.2-38's `-level 14%,90%` and
  `-modulate 100,160` byte for byte. `corners` differs from ImageMagick's EWA by up to 21 levels at edges, as
  bilinear sampling does; the geometry matches.
- 2026-12-15, Stage 2 — `--stages` still writes one `2-rectified.ppm` for the whole of rectify: each operation is
  unit-tested with hand-worked values, and every Stage 1 hash stays as it was. New stage cases: `png-corners`,
  `png-levelled`, `png-saturation` and `jpeg-photograph` (region, corners, levels and saturation together).
- 2026-12-15, Stage 2 — No transcendental maths is needed here, so `libm` waits for Stage 3. `clippy.toml` bans
  the standard library's `f64` and `f32` functions that call the platform's maths library from now on.
- 2026-12-15, Stage 2 — Definition of Done commands run on macOS aarch64 on the tree committed as 52daa5f, and
  again on bff33ae: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release`,
  `cargo test` and `cargo test --release` (58 tests each) passed; the Stage 1 hashes didn't change. The review
  found nothing Critical; its Warning, a degenerate quad passing the convexity check through rounding, is fixed
  with a least turn at each corner. CI run 49526768471 passed on bff33ae on Linux aarch64 and x86_64, so the
  hashes recorded on macOS hold on both.
- 2026-12-15, Stage 3 — `--stages` writes `3-blocks-sized.ppm` and, with `key`, `3-key-sized.ppm`: both are made
  from stage 2, so they share its successor's number. Every existing case gains the first; a new case,
  `jpeg-key`, writes the second. Every earlier hash is unchanged.
- 2026-12-15, Stage 3 — Against ImageMagick 7.1.2-38's `-filter Lanczos -resize WxH!` on the same rectified
  pictures (shrinking `great-wave.jpg` to 300 × 200 and 900 × 604, enlarging the PNG crop to 300 × 200), kento's
  resize differs by at most one level, in under 1 pixel in 10^5. `libm` 0.2.16 is added (MIT, read from its own
  `Cargo.toml` and `LICENSE.txt`); its `sin` is the FreeBSD port, the same code on aarch64 and x86_64.
- 2026-12-15, Stage 3 — The `blocks` and `key` sizes are now refused over the original's limits. The review found
  a 96-megapixel original resized to the largest sizes peaking at 5.5 GB, the picture between the passes being
  3.1 GB. The resize now goes first whichever way keeps that picture smaller (both orders give the same bytes, and
  a test checks it), sizes its buffers up front, and `pixels` drops each picture once the next is made. Measured
  on macOS aarch64 with `--stages`: that case now peaks at 2.96 GB in 5.2 s; the same original at 300 × 200 at
  1.55 GB; a 99-megapixel JPEG at 1600 × 1956 and 3200 × 3911 at 1.74 GB in 3.6 s.
- 2026-12-15, Stage 3 — Weights in 1/65,536 lose up to half a level at extreme shrinks (16,384 to 1 or 2 pixels)
  against unrounded weights, per the review; at the ratios artworks use (10,000 to 1,600) the loss is 0.01 of a
  level. Pass 1's i32 has room for 1/2^20 if that ever matters.
- 2026-12-15, Stage 3 — Definition of Done commands run on macOS aarch64 on the tree committed as d56ced1, and again on a4eedf1:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and
  `cargo test --release` (68 tests each) passed. The review found nothing Critical; its Warnings (memory at the
  limits, and tests that didn't pin the filter's widening or the pass order) are fixed. It wasn't re-run: the
  stage hashes didn't move. CI run 49530106384 passed on a4eedf1 on Linux aarch64 and x86_64, so the resized
  stages' hashes recorded on macOS hold on both.

## Decisions
- 2026-12-15 — Mode per ink, not per channel — on a grid of ink indices it is simpler, and it drops the second
  mapping that a per-channel mode needs; every artwork is retraced anyway.
- 2026-12-15 — Resize with Lanczos3 in fixed point — ImageMagick's filter family when shrinking, so less
  retuning, and exact on every platform.
- 2026-12-15 — Our own image operations, not `imageproc` or `fast_image_resize` — their platform-specific SIMD
  paths are the drift this project removes.
- 2026-12-15 — Originals up to 16,384 pixels a side and 100 megapixels — room for a large museum scan (the Met's
  Great Wave is 3,859 × 2,594). The decoded picture is 300 MB at the limit; the review measured a run's peak at
  1.2 to 2 GB with `--stages`, depending on the format, so a crafted file can't take more than that. Since
  Stage 3, settings that resize to the largest sizes take it to about 3 GB.
- 2026-12-15 — Floats only where the settings are floats, and only IEEE 754's basic operations (`+ − × ÷`,
  `floor`, `round`), which every platform rounds alike; every per-pixel blend is integer. The corners' map is
  worked in `f64` and each sampling position rounded to 1/4096 of a pixel before blending.
- 2026-12-15 — Resize weights in 1/65,536, each output pixel's summing to exactly one (the rounding's remainder
  to its heaviest weight), and both passes summed exactly in integers with one rounding at the end, so the order
  of the passes changes nothing. Lanczos3 both ways, where ImageMagick enlarges with Mitchell.
- 2026-12-15 — Netpbm output — self-describing, trivial to parse and viewable; `trace_art.py` already reads PPM.

## Corrections
