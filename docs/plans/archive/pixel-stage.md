# Plan: the pixel stage   (approved 2026-12-15)

**Status:** done (2026-12-16)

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

## Stage 4 — Blocks   [done]
Suggested model: Sonnet 5.5 (well specified).
- [x] Median on a sliding histogram, a channel at a time, edge pixels repeated
- [x] Nearest ink: sRGB by integer distance, Oklab through `libm`; the first ink wins a tie
- [x] Mode per ink on the label grid; the lowest index wins a tie
- [x] `only`: a block kept to boxes gives its pixels outside them to the nearest free ink
- Acceptance: `blocks.pgm` for the fixtures identical across platforms; unit tests for each filter.

## Stage 5 — Line and spray   [done]
Suggested model: Sonnet 5.5 (well specified).
- [x] Grey as Rec. 709 luma on the encoded values, in integers
- [x] `key_smooth` median, the neighbourhood median, the difference clamped at 0, the threshold
- [x] The spray: the difference turned round, kept over the `spray_over` blocks (`kept_over`)
- Acceptance: `line.pgm` and `spray.pgm` identical across platforms; unit tests for each step.

## Stage 6 — Hook-up in comic-spec   [done]
Suggested model: Opus 5.5 (the Python side of the boundary, and the tracer's tests).
- [x] In comic-spec, in its own session and worktree: `trace_art.py` writes kento's settings and reads its
      output, behind a flag, with ImageMagick still the default
- Acceptance: comic-spec's tests pass with either flag; a trace made through kento renders.

## Stage 7 — Larger originals   [done]
Suggested model: Sonnet 5.5 (one constant and its tests, and a measurement), a judgement rather than a measured
run. Opus 5.5 if the memory measured calls for decoding less of the original (the region alone, or by strips).

Yoshida's three *Sailing Boats* scans from the Minneapolis Institute of Art are over the 100-megapixel limit,
though under 16,384 pixels a side: Evening 9,654 × 13,036 (125.8 MP), Night 9,649 × 12,988 (125.3 MP) and Mist
9,970 × 12,767 (127.3 MP). kento refuses all three; no other original comic-spec traces is over 56 MP.
- [x] Measure a run's peak memory and time through the `kento` binary, with and without `--stages`, on the
      three scans with their `trace_art.py` settings, fetched by the URL and SHA-256 each entry holds (the scans
      stay out of this repository)
- [x] Raise the original's limit to the smallest round figure that holds them with room, about 150 MP. Keep the
      `blocks`, `key` and corners sizes at 100 MP unless the measurement says otherwise: they share
      `MOST_PIXELS` today, so split it into two constants — files: `src/decode.rs`, `src/settings.rs`
- [x] Tests: an original just under the new limit is read and one just over it refused, from its header as
      now; the 12,000 × 9,000 cases in `src/decode.rs` and `src/settings.rs` move to sizes over the new limits
- [x] The figure everywhere it is stated: the size Decision below, `CHANGELOG.md`, `CLAUDE.md`'s invariants
      and `docs/architecture.md`
- Acceptance: the three scans run through `kento pixels` with their settings and give `blocks.pgm`, `line.pgm`
  and, for Night, `spray.pgm`; the peak memory at the new limit is measured and recorded in the size Decision;
  no stage hash moves.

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
- 2026-12-15, Stage 4 — `--stages` adds `4-median.ppm`, `5-mapped.pgm` and `6-mode.pgm`, and with `only`
  `5-free-mapped.pgm` and `6-free-mode.pgm`, the same two steps over the free inks, their values mapped back to
  indices in `inks`; the free pictures share 5 and 6 with the ones they stand beside, as both are made from the
  median. The grid after `only` is `blocks.pgm` itself, so it has no stage. Every stage is written when its step
  is off (a window of 0), as `2-rectified.ppm` is. New cases: `png-oklab`, `png-windows`, `png-no-windows`,
  `jpeg-only` and `jpeg-only-oklab`; the only changes to `stages.sha256` are 83 added lines, so every earlier
  hash stands.
- 2026-12-15, Stage 4 — A window in the settings is refused over 255 (`MOST_WINDOW`, in `src/window.rs`): the
  filters cost a window's area to start each row, and an odd `u32` such as 1,000,001 would have run for hours and
  overflowed the counts. It covers `key.smooth` and `key.window` too, which Stage 5 uses; comic-spec's are 7 or so.
- 2026-12-15, Stage 4 — A box holds a pixel when its corner `(x × frame width) / blocks width` (one rounding, as
  the product is an exact integer) lies in `x0 <= x < x1`. comic-spec computes `x × (frame width / blocks width)`,
  two roundings, so a corner that sits exactly on a whole number can come out a hair under it (column 49 of 98
  over a frame 2 wide is 0.9999…), and a box starting there would miss it; kento's is the exact one. Oklab's cube root is `libm::cbrt`, where comic-spec's `** (1 / 3)` is `pow`, so a pixel
  at a hair's difference between two inks can go to the other one. Every artwork is retraced after this plan.
- 2026-12-15, Stage 4 — Against ImageMagick 7.1.2-38's `-statistic median 7x7` on `3-blocks-sized.ppm` of
  `great-wave.jpg` at 300 × 200 (the `jpeg` case's settings), kento's `4-median.ppm` is identical in all 180,000
  bytes. A 3,859 × 2,594 blocks size with Oklab, a median and mode of 7 and `only` takes 1.6 to 1.9 s and 212 MB
  on macOS aarch64, from a 967,200-pixel original.
- 2026-12-15, Stage 4 — Huang's median, timed on macOS aarch64 in release (best of 5, `blocks.mode` 0, two inks,
  from `great-wave.jpg`): beyond the decode and resize, a median costs 0.05 s at windows 5 and 7 and 0.11 s at
  25 on a 1,200 × 800 picture; 0.49 s, 0.54 s and 1.23 s on 3,859 × 2,594; 4.5 s at 101 and 12.6 s at 255 there.
  Artwork settings in comic-spec work out at windows of 5 to 7 for blocks, and about 25 (`key_window`, from
  31.25 thousandths of an 800-wide key) for Stage 5's neighbourhood median, so Huang stays and Perreault–Hébert is
  not added. Benchmark Huang at Stage 5's windows on real keys; if it is too slow there, a constant-time median
  replaces it, with Huang kept in the tests as the oracle. At the limit (a 100-megapixel picture with a window of
  255) the median takes about 4 minutes, so 255 is a safety cap, not a size to use.
- 2026-12-15, Stage 4 — The review (`minnel:code-reviewer`, `sonnet`, `high`; its notes are in
  `.claude/agent-memory/`) found nothing Critical. Its Warning, that no test pinned the single-rounding box corner
  (the two-rounding form passed every test), is fixed with a case of 98 columns over a frame 2 wide. Also taken: a
  test of the box's bottom edge, one of a single free ink, the mode checked against counting each window on single
  rows and columns and windows past the picture, exact bit patterns for four Oklab colours, one message for a
  window over 255 whether odd or even, and a comment reworded. Not taken: a flat table in place of the colour
  cache (3 s for 100 megapixels with no windows), and moving `moded` into `grid` to save a spare copy.
  Checked by the reviewer: `libm::cbrt` agrees between hardware and software fused multiply-add over every colour
  kento can produce, and median, mode and nearest match a Python brute force byte for byte on 8 shapes.
  Largest settings on macOS aarch64: 16,384 × 6,103 blocks with 256 inks, median 7 and mode 7 took 15 s and 2.2 GB.
- 2026-12-15, Stage 4 — Definition of Done commands run on macOS aarch64 on the tree committed as 71963c9 (after
  the review's fixes, before commit): `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo build --locked --release`, `cargo test --locked` and `cargo test --locked --release` (91 tests each)
  passed. CI run 49534621878 passed on 732dc06 on Linux aarch64 and x86_64, so the stage hashes recorded on macOS,
  `blocks.pgm` and the new stages among them, hold on both. The review wasn't re-run: its one Warning was a missing
  test, now added.
- 2026-12-15, Stage 5 — `--stages` adds, when the settings have `key` with `line` or `spray`: `4-key-grey.pgm`,
  `5-key-smoothed.pgm`, `6-key-around.pgm`, `7-key-dark.pgm` and `7-key-light.pgm` (both made from the smoothed grey
  and the neighbourhood median, so they share 7; each only when `line` or `spray` asks for it) and
  `8-key-flecks.pgm` (the spray's threshold, before `kept_over`; 0 or 1). `line.pgm` and `spray.pgm` are outputs,
  not stages. The `key-` names keep them apart from the blocks' 4 to 6. Every stage is written when its step is off
  (`key.smooth` 0), as before. A `key` with neither `line` nor `spray` finds nothing, so `jpeg-key` and every
  earlier case write what they did; new cases `jpeg-line`, `jpeg-line-smooth`, `jpeg-spray` (the ink grid coarser
  than the key, with `only`) and `png-line-spray` (the grid finer); the only changes to `stages.sha256` are 58
  added lines. The key's grey is taken as soon as the key is resized and the colour key dropped, so the blocks work
  holds a third of the key's bytes.
- 2026-12-15, Stage 5 — Against ImageMagick 7.1.2-38's pipeline for the line (`-colorspace Gray`, `-statistic
  median`, `+clone`, `+swap -compose MinusSrc -composite`, `-threshold T%`) on `3-key-sized.ppm` of
  `great-wave.jpg` at 900 × 604 (543,600 pixels, window 25): `jpeg-line` (threshold 8%) differs in 434 pixels
  (0.080%; kento 67,176 ones, ImageMagick 67,348), and `jpeg-line-smooth` (`key.smooth` 5, 8.25%) in 813 (0.150%;
  49,867 and 50,680). Not expected to match: ImageMagick's `-colorspace Gray` is the same weights
  rounded differently (374 of the 543,600 grey values differ, none by more than 1), and its threshold works in
  16-bit quanta.
- 2026-12-15, Stage 5 — Huang's median at Stage 5's windows, timed on macOS aarch64 in release (best of 5) on a
  5,773 × 4,478 JPEG resized to a 1,600 × 1,241 key, with `line` and `spray`: 0.57 s in all at a window of 1 (the
  decode and resize, the rest), 0.62 s at 25 and 0.70 s at 51, so the neighbourhood median costs 0.05 s and 0.12
  s; with `key.smooth` 7 as well, 0.66 s and 0.74 s. Smooth artwork keeps Huang's candidate near still, so noise
  would cost more, but a 7,408 × 5,848 key with smooth 7 and a window of 51 took 6.8 s and 1.9 GB with `--stages`,
  and a 16,384 × 6,103 key (the limit) with smooth 7 and a window of 25 took 12.8 s and 2.4 GB. Huang stays;
  Perreault–Hébert is not added.
- 2026-12-15, Stage 5 — The review (`minnel:code-reviewer`, `sonnet`, `high`; its notes are in
  `.claude/agent-memory/`) found nothing Critical. It matched `line.pgm` and `spray.pgm` to its own Python version
  byte for byte on 40 random cases (keys 1 × 1 to 70 × 50, grids coarser and finer, smooth 0 to 5, windows 1 to 11,
  thresholds 0 to 100). Its Warnings are fixed: `kept_over` looks each ink up in a table of 256 rather than
  scanning `spray.over` for every pixel, the ImageMagick note above is reworded, a usage-text slip and a ragged doc
  wrap are mended, and a test pins the threshold's clamp. It wasn't re-run: the fixes change no output. It measured
  the largest settings with `--stages` (blocks and key both 16,384 × 6,103, smooth 7, window 25) at 20.7 s and
  3.1 GB.
- 2026-12-15, Stage 5 — Definition of Done commands run on macOS aarch64 on the tree committed as b0d9073 (after the
  review's fixes, before commit): `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo build --locked --release`, `cargo test --locked` and `cargo test --locked --release` (106 tests each: 93
  unit, 5 in `main.rs` and 8 stage) passed. CI run 49553640869 passed on 3196b95 on Linux aarch64 and x86_64, so the stage hashes recorded on macOS, `line.pgm`, `spray.pgm` and the `key-` stages among them, hold on both.

- 2026-12-16, Stage 6 — Built in comic-spec on its branch `claude/kento-tracer-594117` (020486d, 83a419a,
  on 3b6d115), not yet merged there: `scripts/trace_art.py --pixels kento` writes kento's settings v1 from an
  entry, runs kento and reads back `blocks.pgm`, `line.pgm` and `spray.pgm`; ImageMagick stays the default. An
  entry that sets `denoise` or `grade` is refused. comic-spec's tests passed with either engine (9,343 passed and 7
  skipped without kento, 9,350 with a release build), and *Bajo la ola* rendered with `great-wave` traced through
  kento. Its review (`minnel:code-reviewer`, `sonnet`, `high`, and a re-run) found nothing Critical.
- 2026-12-16, Stage 6 — Of comic-spec's 27 entries, kento read the 24 originals to hand and refused only the
  three *Sailing Boats* prints, from their headers, as over 100 megapixels (Stage 7). No original was refused for
  truncation or for data after its end-of-image marker: all 37 of comic-spec's private originals decode, and the
  three prints end in their marker. Every entry's settings pass kento's validation. Against ImageMagick, 0.1% to
  15% of the blocks' pixels go to another ink and the line is at most 1.18% apart, from the mode and resize
  Decisions; kento's traces are 0.2% to 17% from the committed ones, so every artwork is retraced before kento
  becomes the default.
- 2026-12-16, Stage 6 — Peak memory (largest resident set) and time of one artwork's pixel work, single-threaded,
  on macOS aarch64, ImageMagick 7.1.2-38 then kento: 5.3 MP 0.21 GiB in 21.6 s, 0.20 GiB in 1.1 s; 13.2 MP 0.50
  GiB in 43.3 s, 0.44 GiB in 1.3 s; 34.1 MP 0.99 GiB in 46.3 s, 0.74 GiB in 1.7 s; 55.6 MP 1.59 GiB in 76.7 s,
  1.01 GiB in 2.3 s. *Sailing Boats — Night* (125.3 MP), through a scratch build with the limit at 150 MP: 2.93
  GiB in 76.1 s, 1.63 GiB in 3.1 s. Stage 7's limit can be set from these.
- 2026-12-16, Stage 7 — The limit is 150 MP (the size Decision) and the sizes' limit its own constant,
  `settings::MOST_SIZE_PIXELS`. comic-spec's `kento_settings` (83a419a) wrote the three scans' settings; each scan,
  its SHA-256 checked, gives `blocks.pgm` and `line.pgm`, and Night `spray.pgm`. Night was on disk; Evening and
  Mist were downloaded to a scratch folder. The new test at the limit decodes a
  12,000 × 12,500 grey PNG whole, about 10 s in a debug build; the settings' tests pin 10,000 × 10,000 accepted
  and 10,001 × 10,000 refused, since their limit didn't move. The crafted files behind the Decision's figures were
  12,000 × 12,500: 8-bit RGB and 16-bit RGBA PNGs, and baseline, progressive 4:4:4 and progressive CMYK JPEGs,
  each run with `--stages`; the largest settings were `blocks` and `key` at 16,384 × 6,103, 256 inks, median and
  mode 7, `key.smooth` 7, window 25, with corners, levels and saturation. The highest figures came with `blocks`
  and `key` at 10,000 × 10,000 and 9,798 × 10,206, the original's own shape, where the picture between the resize's
  passes is largest, and `only` keeping 254 inks to boxes. `image`'s default 512 MiB allocation limit didn't refuse
  the 1.2 GB decode of the 16-bit PNG.
- 2026-12-16, Stage 7 — Definition of Done commands run on macOS aarch64 on the uncommitted tree over 4508866:
  `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo build --locked --release`,
  `cargo test --locked` and `cargo test --locked --release` (107 tests each: 94 unit, 5 in `main.rs` and 8 stage)
  passed. No hash in `stages.sha256` moved. CI on Linux has not run on it.
- 2026-12-16, Stage 7 — Pre-merge review, thorough: `/code-review high`, then `minnel:code-reviewer` (`sonnet`,
  `high`) on the uncommitted tree against 4508866: 490 s, 107,175 tokens, 24 tool uses. No
  Critical findings. Its two Warnings, the worst-case memory understated as a ceiling and `docs/architecture.md`
  left stale, are fixed, as are a module doc in `lib.rs` and the plan's close-out. The memory it found (stage
  pictures held without `--stages`, the copy in `rectified`, the unbounded file) is in the backlog.
- 2026-12-16, Stage 7 — After the review's fixes, the Definition of Done commands run again on macOS aarch64 on
  the uncommitted tree over 4508866: fmt, clippy, the release build and the tests in debug and in release (107
  each) passed; no hash moved.
- 2026-12-16, Stage 7 — Re-run on the fixes, light (`minnel:code-reviewer`, `sonnet`, `low`): 26 s, 39,715 tokens,
  7 tool uses; nothing Critical and no Warning.

## Decisions
- 2026-12-15 — Mode per ink, not per channel — on a grid of ink indices it is simpler, and it drops the second
  mapping that a per-channel mode needs; every artwork is retraced anyway.
- 2026-12-15 — Resize with Lanczos3 in fixed point — ImageMagick's filter family when shrinking, so less
  retuning, and exact on every platform.
- 2026-12-15 — Our own image operations, not `imageproc` or `fast_image_resize` — their platform-specific SIMD
  paths are the drift this project removes.
- 2026-12-15, raised 2026-12-16 — Originals up to 16,384 pixels a side and 150 megapixels, 450 MB once decoded;
  the `blocks`, `key` and corners sizes stay at 100 megapixels. The largest original comic-spec traces is 127.3
  MP (*Sailing Boats — Mist*), so 130 MP would leave 2% over it and 150 MP leaves 18%. Measured on macOS aarch64,
  the three *Sailing Boats* scans with their own settings peak at 1.61 to 1.63 GiB in 2.8 s, with or without
  `--stages` (`pixels` makes the stage pictures either way; `--stages` only writes them). A crafted 150 MP file
  costs more: with artwork-sized settings 2.0 GiB (baseline JPEG) to 4.1 GiB (16-bit RGBA PNG), and with the
  largest settings tried up to 7.4 GiB resident (8.4 GiB footprint) in about 40 s, varying by over 1 GiB with the
  file's content and from run to run. These are measurements, not a ceiling: on top of them the whole file is held
  in memory, and nothing bounds its length. A machine with 8 GB may swap or kill such a run.
  - 2026-12-16, after Stage 7: a file over 512 MiB is now refused (room for an uncompressed 8-bit RGB PNG of 150 MP),
    and stage pictures are copied out only with `--stages`. The memory figures above predate both.
- 2026-12-15 — Floats only where the settings are floats, and only IEEE 754's basic operations (`+ − × ÷`,
  `floor`, `round`), which every platform rounds alike; every per-pixel blend is integer. The corners' map is
  worked in `f64` and each sampling position rounded to 1/4096 of a pixel before blending.
- 2026-12-15 — Resize weights in 1/65,536, each output pixel's summing to exactly one (the rounding's remainder
  to its heaviest weight), and both passes summed exactly in integers with one rounding at the end, so the order
  of the passes changes nothing. Lanczos3 both ways, where ImageMagick enlarges with Mitchell.
- 2026-12-15 — Netpbm output — self-describing, trivial to parse and viewable; `trace_art.py` already reads PPM.

## Corrections
