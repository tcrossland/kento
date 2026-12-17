# Plan: the advisory measures   (approved 2026-12-16)

**Status:** done (2026-12-17)

## Goal

kento makes the rectified reference, draws a trace, scores it, surveys a palette and measures a picture's kind,
each the same bytes on every machine, so comic-spec's `scripts/trace_art.py` can drop ImageMagick and
`rsvg-convert` ([ADR 0003](../../design/0003-kento-takes-the-advisory-measures.md)).

## Out of scope

- Wavelet denoising (`denoise`): no artwork entry sets it. The backlog keeps it.
- Matching ImageMagick's numbers: kento's are its own, and comic-spec rewrites its baseline.
- comic-spec's switch-over: its own later work, once a kento release carries these commands. kento's side ends
  with the hand-over list in Stage 6.
- Writing PNG, putting panes side by side, and other picture handling comic-spec does with a stdlib PNG writer.
- `far_apart` and `further`, which choose among the surveyed colours: they stay in Python.

## The boundary

Every new command reads the settings file the tracing commands read. `inks` and `blocks` are required only by
`pixels`, `curves` and `trace`, which refuse settings without them before decoding; a survey runs before an
artwork has inks. A call's own size, count or switch is a flag. `version` stays 1, since no existing setting
changes meaning.

Every new output is integers until the last step where it can be. Floats use only `+ − × ÷` and `sqrt`, and
`libm`, summed in a fixed order, and are rounded or only compared before they touch a pixel. JSON numbers are
written by `serde_json`, whose shortest round-trip formatting (`ryu`) is pure Rust and the same on every
platform. Each command gets stage-test cases hashed in `tests/fixtures/stages.sha256`, and no existing hash
moves.

Suggested models are judgement, not measured runs.

---

## Stage 1 — The rectified picture at any size   [done]
Suggested model: Sonnet 5.5 (a settled design on existing functions, easy to check). Opus 5.5 if making `inks`
and `blocks` optional reaches past `settings.rs` and `lib.rs`.
- [x] `kento rectify <settings.json> <original> -o <picture.ppm> [--size WxH]`: decoded, rectified
      (`rectify::rectified`) and resized (`resize::resized`) to `--size`, the frame's size by default, as binary
      PPM — files: `src/lib.rs`, `src/main.rs`
- [x] The size refused at 0, or over 16,384 pixels a side or 100 megapixels, as the settings' sizes are
- [x] `inks` and `blocks` optional when parsed; `pixels`, `curves` and `trace` refuse settings without them
      before decoding; the ink count and every ink index checked whenever inks are given or needed — files:
      `src/settings.rs`, `src/lib.rs`
- [x] Tests: flag parsing and refusals; stage cases at the frame's size and at another; `rectify` at the blocks
      size gives `pixels`' `3-blocks-sized.ppm`; settings without inks rectify and are refused by `pixels`
- [x] README, architecture and CHANGELOG
- Acceptance: the Definition of Done; the new hashes the same on every CI platform and in Wasm; no existing hash
  moved.

## Stage 2 — Drawing a trace   [done]
Suggested model: Opus 5.5 (fixed-point coverage, flattening and the bounds on untrusted input are design
choices). Sonnet 5.5 would do once the rasteriser's design is written down.
- [x] `kento draw <trace.json> -o <picture.ppm> [--size WxH]`: a trace kento writes (schema version 1; a `grade`
      or any other unknown key refused), each layer filled even-odd and laid bottom-up in sRGB; the trace's own
      size by default, each axis scaled on its own — files: `src/draw.rs`, `src/main.rs`, `src/error.rs`
- [x] Path numbers read as exact integers in units of 10^-4, scaled to 1/256 pixel with one rounding; a point more
      than 2^32 pixels off the canvas refused
- [x] Cubics flattened at t = i/n in exact integers, n the least power of two within 1/16 pixel by Wang's bound,
      at most 1,024, walked by forward differences
- [x] Coverage by FreeType's cell scheme, signed area per cell in integers, folded even-odd; one rounding per pixel
      when laying
- [x] One layer alone, its coverage from 0 to 255 (`--mask <layer>`), for the line score
- [x] Bounded by `MOST_TRACE_FILE`, the size limits and `MOST_DRAW_STEPS`; the worst cases' time and memory
      measured and recorded in the architecture page
- Acceptance: a square, a hole and a disc drawn to hand-worked coverage; hashes the same everywhere; the fixture
  traces drawn and looked at beside rsvg-convert's.

## Stage 3 — Scores   [done]
Suggested model: Opus 5.5 (Lab and SSIM defined in floats every platform agrees on, and how they are written).
- [x] `kento score <settings.json> <original> [<trace.json>] [--line <line.pgm>]`, JSON on standard output
- [x] The reference: Stage 1 at the frame's size. The trace: drawn by Stage 2
- [x] `colour`: RMSE in CIELAB (D65), normalised as ImageMagick documents, times 100; sRGB to linear by a table
      made with `libm::pow`, `f(t)` by `libm::cbrt`
- [x] `structure`: DSSIM, (1 − SSIM)/2, with Gaussian 11 × 11 weights (σ 1.5) in fixed point, window sums in
      integers, per channel then the mean
- [x] `accents`: `colour` over the reference's most saturated 1% after a 3 × 3 median, by Oklab chroma, the
      earlier pixel first among equals
- [x] `focus`: over `curves.focus.boxes`, colour as the root mean square and structure as the mean, weighted by
      area
- [x] `--line`: `kept` and `stray` against the trace's line drawn at the mask's size, each dilated by a disk of
      radius 1.5 thousandths of the width (at least 1), tested in integers
- [x] Without a trace: the picture mapped to the inks at the blocks size against `3-blocks-sized.ppm`
      (comic-spec's `mapped_colour` and `mapped_focus`)
- Acceptance: identical pictures score 0; hand-worked cases for each score; the JSON's bytes hashed and the same
  everywhere; the fixtures' scores set beside ImageMagick's in Deviations.

## Stage 4 — Palette survey   [done]
Suggested model: Opus 5.5 (the quantiser's integer form and its ties). Sonnet 5.5 if Wu's quantiser ports
directly.
- [x] `kento survey <settings.json> <original> --size WxH --colours N [--focus]`, JSON on standard output
- [x] A 3 × 3 median (`window::median`), then Wu's variance-minimising quantiser with integer moments, its
      variances compared exactly in integers, ties broken in a fixed order
- [x] Each pixel counted to its nearest colour (integer sRGB distance, the first wins); colours with their counts,
      lightest first
- [x] `--focus`: only the pixels in `curves.focus.boxes`, each counted once
- Acceptance: a picture of N flat colours gives them back exactly; hashes the same everywhere; the fixtures'
  palettes set beside ImageMagick's in Deviations.

## Stage 5 — Kind measures   [done]
Suggested model: Sonnet 5.5 for the code; Opus 5.5 for the re-check if any artwork's kind moves.
- [x] `kento measure <settings.json> <original> --size WxH`, JSON on standard output, all five measures
- [x] `colour`: the median of HCL chroma, max − min of the channels, in integers
- [x] `line`: the share of pixels darker than their 9 × 9 median by over 9% (`key::grey`, `key::medianed`,
      `key::darker`, `key::thresholded`)
- [x] `edge`, `texture`, `spread`: from squared gradients by central differences after a 3 × 3 median, integers
      sorted exactly and square-rooted at the end; comic-spec's `gradient` goes
- [x] Re-check the kinds: kento's and ImageMagick's measures on comic-spec's sixteen traced artworks, read from
      its cache without changing comic-spec, and each artwork's kind under both recorded in Deviations
- Acceptance: hand-worked cases; hashes the same everywhere; the sixteen kinds unchanged, or new thresholds
  proposed for comic-spec to take.

## Stage 6 — Docs, memory and the hand-over   [done]
Suggested model: Sonnet 5.5 (documentation and measuring).
- [x] Each new command's worst case measured in `kento.wasm` with `max-memory-size` (ADR 0002)
- [x] Architecture and README describe every new command
- [x] A hand-over list for comic-spec: each ImageMagick and `rsvg-convert` call and the command that replaces
      it, the stdlib PNG writer, rewriting the baseline, re-checking `STRUCTURE_BAR` and `COLOUR_BAR`, and
      dropping `--pixels magick`
- Acceptance: the Definition of Done; the release is cut when the maintainer says.

---

## Hand-over to comic-spec

What `scripts/trace_art.py` changes to drop ImageMagick and `rsvg-convert`, once a kento release carries these
commands. The functions are comic-spec's as of 2026-12-17. Pass every size in full (`--size 400x253`): Python's
`round` is half-to-even, and kento rounds no size it is given.

| comic-spec | Today | With kento |
|---|---|---|
| `reference` | `rectify()` then `-resize W×H!` at the frame's size | `kento rectify -o <picture.ppm>`, at the frame's size by default. kento refuses `denoise`, so `altered(denoise=0)` changes nothing |
| `staged`'s `1-rectify.png` | the same at twice the frame's width | `kento rectify --size W×H` |
| `drawn`, `score`, `difference`, `saturated` | rsvg draws the trace; ImageMagick takes RMSE in Lab and DSSIM, and makes the accents mask after a 3 × 3 median | `kento score <settings> <original> <trace>`: `colour`, `structure` and `accents`. No picture or mask is written |
| `focus_score`, `focus_difference` | rsvg draws the trace; ImageMagick crops each box | the same call's `focus` |
| `line_reference`, `line_score`, `line_difference` | ImageMagick writes the mask as PNG; rsvg draws the line; ImageMagick thresholds, dilates and takes means | the mask from `kento pixels` (`line.pgm`), or written as a PGM by Python, then `kento score … --line <line.pgm>`: `kept` and `stray` |
| `mapped_colour`, `mapped_focus`, and so `palette_scores` | `quantise` by ImageMagick, then its RMSE in Lab | `kento score <settings> <original>`, no trace, on the `drafted` settings: `colour`, and `focus` |
| `surveyed` | a 3 × 3 median and `-colors N` at `SURVEY_WIDTH` | `kento survey --colours N --size 400×H` (`max(POOL, N)` with accents); each share is a colour's count over `pixels` |
| `focus_surveyed` | the boxes' smoothed pixels in a strip, then `-colors POOL` | `kento survey --colours POOL --size 400×H --focus` |
| `measured`, `gradient` | three ImageMagick calls, and `gradient` in Python | `kento measure --size 600×H` on the `bare` settings (no `levelled`, saturation 100); `gradient` goes |
| `drawn_pixels` (`--diffs`) | rsvg draws, then ImageMagick resizes to W × H | `kento draw <trace> -o <picture.ppm> --size W×H`, the size exactly, so no resize |
| `staged`'s `4-<level>.png` | rsvg draws, then ImageMagick puts it beside the reference | `kento draw --size W×H`, the panes put side by side in Python |
| `staged`'s grids and masks, `diff_picture`, `line_reference` | ImageMagick writes PNG | a PNG writer on the standard library (`zlib` is imported already) |
| `quantise`, `_mapped` and `key` under `--pixels magick` | ImageMagick sorts the pixels | dropped with `--pixels magick`. `denoise` stays refused, as kento has none |

Then:

- Write `scripts/trace_art.baseline.csv` again from kento's scores.
- Re-check `STRUCTURE_BAR` and `COLOUR_BAR`, which are the noise between two builds of ImageMagick. kento's scores
  have none, so what the bars guard against is comic-spec's choice.
- Change `EDGED` from .075 to .072 with `kento measure` (Stage 5's Deviations): it sorts all 24 cached artworks as
  their entries say. `LINED` stays at .075.
- Drop ImageMagick from the tracer's install text (`docs/tracing.md`), its `SystemExit`s and CI: `ci.yml`'s
  install and version check, and `trace-check.yml`'s install of ImageMagick and librsvg, its version check and
  `imagemagick.txt`. `ci.yml` and `pages.yml` keep librsvg for comic-spec's own PNG output.

## Deviations
- 2026-12-16, Stage 1 — checks run on macOS aarch64 on the tree of commit 4d75fe6: `cargo build --release` clean;
  `cargo test` 217 passed (183 unit, 11 command line, 12 curves, 2 schema, 9 stages); `KENTO_BLESS=1 cargo test
  --release --test stages` added six `rectify-` hashes and moved none; `cargo clippy --all-targets -- -D warnings`
  and `cargo fmt --check` clean. In Wasm: `cargo clippy --target wasm32-wasip2 --all-targets -- -D warnings`
  clean, the unit tests under Wasmtime 51.0.1 passed (183 and 9), and the stage and curve tests on `kento.wasm`
  passed against the same hashes.
- 2026-12-16, Stage 1 — pre-merge review of 96f780e..HEAD (271ad72), thorough (`high`): Claude Code's `/code-review`
  at `high` (in this session; no separate duration or tokens), then `minnel:code-reviewer` on `sonnet` (198 s,
  82,067 tokens). No Critical findings. Two Warnings fixed: binary-level tests that `pixels`, `trace` and
  `rectify` refuse what they need before reading the original, and the architecture page's settings row and exit
  codes. Suggestions taken: a dead value in `rectify_hashed`, `null` read as absent said in `settings.rs`, a
  refused default size named as the frame, and this plan moved on to Stage 2. Left: `CLAUDE.md`'s two-stage
  overview.
- 2026-12-16, Stage 1 — review re-run of 271ad72..2c58b1a, light (`low`), `minnel:code-reviewer` on `sonnet` (8 s,
  21,246 tokens): no Critical, no Warning; both earlier Warnings confirmed fixed. Checks for these commits, on the
  tree of e93fa68: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean; `cargo test` 218
  passed (13 curves now); the stage and curve tests on `kento.wasm` passed.
- 2026-12-16, Stage 1 — merged main (the coarseness search) in a6e0d02. Its `search` and the merged curve stage ask
  for `sortable` before reading the paper's ink, and a library test checks that `search` refuses settings without
  blocks. Checked by hand against the Definition of Done, as the review's one re-run was spent, on the tree of
  a6e0d02: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean; `cargo test` 229 passed
  (192 unit, 12 command line, 14 curves, 2 schema, 9 stages), no stage hash moved; Wasm clippy clean, and the
  stage and curve tests on `kento.wasm` passed.
- 2026-12-17, Stage 2 — `--layer <name>` became `--mask <layer>`, since it writes a mask (one layer's coverage, 0
  to 255) rather than a layer laid white on black, and `--size` is optional, the trace's own size by default.
  A run is held to a step count of its own, `MOST_DRAW_STEPS`, besides the trace's length: a short trace of long
  lines on a large canvas costs far more than its bytes.
- 2026-12-17, Stage 2 — checks run on macOS aarch64 on the tree of 6d34961: `cargo build --release` clean; `cargo test` 247 passed (208 unit,
  13 command line, 15 curves, 2 schema, 9 stages); `KENTO_BLESS=1 cargo test --release --test stages` added 20
  `draw-` hashes and moved none; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean. In
  Wasm: clippy clean, the unit tests under Wasmtime 51.0.1 passed (208 and 11), and the stage and curve tests on
  `kento.wasm` passed against the same hashes. The README's commands run as written. Each curve fixture drawn at
  400 pixels wide differs from `rsvg-convert`'s drawing by 0.04 to 0.18 levels in 255 on average, at most 26, in
  1% to 8% of the bytes, all at edges; by eye the two are the same.
- 2026-12-17, Stage 2 — pre-merge review of 7ff7cf2..7cb73a6, thorough (`high`): Claude Code's `/code-review` at
  `high` (in this session; no separate duration or tokens), then `minnel:code-reviewer` on `sonnet` (798 s,
  135,589 tokens). No Critical findings. Warnings: the step count leaves out parsing and scaling, so
  256 MiB of short lines takes 10.4 s in `kento.wasm` against the documented 4 s, with an allocation per line
  uncounted; and `CLAUDE.md` doesn't name `draw` or the trace's limits. Suggestions: the memory table understates
  a trace of millions of empty layers (1.42 GB in Wasm); the even-odd fold is of a pixel's mean winding, which the
  docs should say; a unit test of clipping at the top and bottom; fills in capitals and at least one layer, as the
  schema has them; the real side named when one is over 2^32; the 257 MiB test file removed; `coverage` returning
  no `Result`.
- 2026-12-17, Stage 2 — the review's findings, all fixed:
  - Warning 1: each byte of path data and each point read and scaled are now charged, and the per-line `Vec`,
    the `i128` digit arithmetic and the `i128` scaling product have 64-bit paths with the same results. The
    reviewer's two 256 MiB traces now take 3.6 s and 4.8 s in `kento.wasm` (were 7.0 s and 10.4 s), at 88% and
    92% of the limit. The 6d34961 commit message keeps the first claim; the architecture page and Decisions carry
    the corrected one, with every worst case timed again.
  - Warning 2: `CLAUDE.md` names `rectify` and `draw`, the trace's limits under the untrusted-input invariant, and
    `draw` in its layout.
  - Suggestions: the memory table gains 7.2 million empty layers (1,423 MB in Wasm); the fold's limits are in the
    module doc and the architecture page; a unit test clips at all four edges and fails on both of the reviewer's
    mutants; fills must be capitals and a trace must have a layer; a side over 2^32 is named as it is, by
    `settings::within_sides`; a number past 64 bits is refused as too long; the 257 MiB test file is removed;
    `coverage` returns no `Result`.
- 2026-12-17, Stage 2 — checks on the tree of 98faa5f (2d7b36e changes only `CLAUDE.md`): `cargo build
  --release` clean; `cargo test` 248 passed (209 unit, 13 command line, 15 curves, 2 schema, 9 stages), no stage
  hash moved; `cargo clippy --all-targets -- -D warnings`, the same for `wasm32-wasip2`, and `cargo fmt --check`
  clean. In Wasm: the unit tests under Wasmtime 51.0.1 passed (209 and 11), and the stage and curve tests on
  `kento.wasm` passed against the same hashes.
- 2026-12-17, Stage 2 — review re-run of 7cb73a6..c1b4f93, thorough (`high`): `/code-review` at `high` (in this
  session), then `minnel:code-reviewer` on `sonnet` (242 s, 61,895 tokens). No Critical findings; the earlier
  fixes confirmed, both clipping mutants killed. Warnings, fixed since and checked against their findings by hand,
  as the branch's one re-run is spent:
  - `Path::number` added the decimals to the whole part unchecked in 64 bits, so `1844674407370955.9999`
    panicked in a debug build and wrapped in release. The sum is checked now and falls back to 128 bits, and a
    test reads the numbers either side of the boundary.
  - Refusals quoted the trace's name, fill or unknown key unbounded: a 250 MB fill wrote a 700 MB message, 2.1 GB
    and 7.3 s in Wasm. A refusal now quotes at most 64 characters, cut before they are escaped (160 of serde's
    message), and says how long the text was: the same fill takes 0.8 s and 586 MB in Wasm.
  Suggestions taken: the reading time is stated for the most layers a file can hold (1.4 s native, 1.6 s in
  Wasm), and `CLAUDE.md`'s layout rewrapped. Numbers from 20 to 30 digits, read before, are now refused as too
  long: past 64 bits a point lies about 2,000 times past the largest canvas a trace may have.
- 2026-12-17, Stage 2 — checks on the tree of 417b758: `cargo build --release` clean; `cargo test` 250 passed (211
  unit, 13 command line, 15 curves, 2 schema, 9 stages), no stage hash moved; `cargo clippy --all-targets -- -D
  warnings`, the same for `wasm32-wasip2`, and `cargo fmt --check` clean. In Wasm: the unit tests under Wasmtime
  51.0.1 passed (211 and 11), and the stage and curve tests on `kento.wasm` passed against the same hashes.
- 2026-12-17, Stage 2 — merged as PR #25 (23c3c0f) once CI passed on 44f9790: Linux x86_64 and aarch64 and
  Wasm, so the 20 `draw-` hashes are the same on every platform.
- 2026-12-17, Stage 3 — SSIM's four factors are made in `f64` from exact `u64` pieces (the window sums' products
  and differences), each converted once, rather than each factor an exact `i128` made `f64` once, as planned:
  converting 128-bit integers took 3.6 s of a 100-megapixel score. Identical windows still give exactly 1, as
  each pair of factors is made by the same steps.
- 2026-12-17, Stage 3 — the accents' 3 × 3 median is a network of 19 exchanges (`score::median3`), not
  `window::median`, whose histogram took 4.6 s at 100 megapixels. A test checks the two give the same bytes.
- 2026-12-17, Stage 3 — added: settings whose focus boxes cover more than four times the frame's area in all are
  refused before the original is read, by `score` with or without a trace. Nothing bounded the boxes' count, and
  each is scored as a picture of its own. (Amended after the review: at first once the frame, which refused two
  overlapping boxes `trace` accepts. Amended after the re-run: each box and the frame are counted with 5 pixels
  more every way.)
- 2026-12-17, Stage 3 — `kento score` scored beside ImageMagick 7: the same two pictures (kento's reference and
  drawing at the frame's size) through comic-spec's own `difference` and `line_difference`, ImageMagick's in
  brackets. Every score matches to the digits comic-spec prints, but for two that differ by 0.01:

  | Case | colour | structure | accents | line kept, stray |
  |---|---|---|---|---|
  | jpeg-line-spray | 9.75 (9.75) | 0.2229 (0.2229) | 14.20 (14.20) | 0.914, 0.000 (0.914, 0.000) |
  | jpeg-only | 10.58 (10.58) | 0.2586 (0.2586) | 15.59 (15.59) | |
  | progressive | 8.93 (8.93) | 0.2411 (0.2411) | 11.70 (11.70) | |
  | jpeg-444 | 8.06 (8.06) | 0.2182 (0.2182) | 12.74 (12.74) | |
  | jpeg-grey | 8.66 (8.66) | 0.2156 (0.2156) | 6.37 (6.37) | |
  | png-line-spray | 6.54 (6.53) | 0.0771 (0.0771) | 1.58 (1.59) | 0.868, 0.000 (0.868, 0.000) |
  | png-no-windows | 5.27 (5.27) | 0.0710 (0.0710) | 1.58 (1.59) | |
  | png-discs | 2.93 (2.93) | 0.0225 (0.0225) | 10.84 (10.84) | |
- 2026-12-17, Stage 3 — checks on the tree of 890f916: `cargo build --release` clean; `cargo test` 262 passed
  (221 unit, 14 command line, 16 curves, 2 schema, 9 stages); `KENTO_BLESS=1 cargo test --release --test stages`
  added 16 `score-` hashes and moved none; `cargo clippy --all-targets -- -D warnings`, the same for
  `wasm32-wasip2`, and `cargo fmt --check` clean. In Wasm: the unit tests under Wasmtime 51.0.1 passed (221 and
  12), and the stage and curve tests on `kento.wasm` passed against the same hashes. The README's commands ran as
  written on `kento.wasm`. The 100-megapixel timings and Wasm memory are in the architecture page.
- 2026-12-17, Stage 3 — review of 23c3c0f..82e613f, thorough (`high`): `/code-review` at `high` (in this
  session, five nits), then `minnel:code-reviewer` on `sonnet` (937 s, 145,882 tokens). No Critical findings.
  Four Warnings: the architecture page understates the Wasm memory (a flat 16-bit RGBA PNG of 150 megapixels
  needs 3.5 GiB, not a little over half of 4 GiB); its decision that a score's work depends only on the frame is
  false for the trace (layers times pixels, and `--line` draws twice); CLAUDE.md doesn't name `kento score`;
  and the README and `--help` say every score is 0 for the same picture, where `kept` is 1. Suggestions: unit
  tests for the ink grid's box scaling, `stray`'s direction and a box's least pixel; the focus-area bound
  undocumented; comic-spec's line disk rounds r to hundredths; and the `expect` on the JSON guards nothing.
- 2026-12-17, Stage 3 — the review's findings, all fixed:
  - The line's r is now comic-spec's, `f"{max(1.0, 1.5 * w / 1000):.2f}"`, rounded from the `f64`'s exact
    value in integers; it equals Python's at every width from 1 to 16,384, and at width 1331, where r is 2.00,
    ImageMagick through comic-spec's `line_difference` keeps a line two rows off and kento now does too. No stage
    hash moved: the fixtures' masks are narrow enough that r is 1 either way.
  - The focus boxes may cover four times the frame in all. The architecture page's timings are measured again
    with four boxes over the whole frame, and with a flat 16-bit RGBA PNG of 150 megapixels for the most memory:
    3,456 MiB in `kento.wasm`.
  - CLAUDE.md, the README and `--help` name `kento score`, `kept`'s 1, the boxes' bound and the second drawing
    `--line` makes; the decision on work limits is amended.
  - Unit tests for the ink grid's box scaling, `stray`'s direction and a box under a pixel; the reviewer's three
    surviving mutants, one of them a box's least pixel, now each fail one. `score` checks in debug builds that
    each score is finite, and the `expect` on the JSON says what it guards.
  - Checks on the tree of e147ecc: `cargo build --release` clean; `cargo test` 264 passed (223 unit, 14 command line,
    16 curves, 2 schema, 9 stages); clippy native and `wasm32-wasip2`, and `cargo fmt --check`, clean; the Wasm
    unit tests (223 and 12) and the stage and curve tests on `kento.wasm` passed.
- 2026-12-17, Stage 3 — review re-run of 445d1a8..d9937ea, thorough (`high`): `/code-review` at `high` (in this
  session, four nits), then `minnel:code-reviewer` on `sonnet` (830 s, 73,147 tokens). No Critical findings; the
  first review's fixes confirmed, ten mutants killed, the reach equal to Python's at every width, and the table's
  native JPEG rows measured again within 0.4 s. One Warning: the focus bound counts area, but a box's SSIM costs
  per row whatever its width, so 40,000 boxes 1 pixel wide and 10,000 tall, within the bound, took 185 s
  natively against the table's 62 s. Suggestions: the 25 s a box adds holds for the trace rows only; the
  `--line` mask's size is checked after the colour drawing, not before anything is drawn as CLAUDE.md says;
  CLAUDE.md's edited lines unwrapped; a mutant counted twice in the plan; "which" ambiguous in the README; and
  the finiteness comment wider than its check.
- 2026-12-17, Stage 3 — the re-run's findings fixed in 6246418 and checked against them by hand (the review's one
  re-run is spent):
  - Each focus box and the frame are counted with 5 pixels more every way, SSIM's window reach. Four whole-frame
    boxes still pass. At the bound, on the 100-megapixel JPEG with its trace and `--line`: 3,640 boxes 1 × 10,000
    take 36.2 s natively and 68.9 s in `kento.wasm`, the same JSON; 3,640 boxes 10,000 × 1 take 24.3 s; and
    3,312,400 boxes of 1 pixel take 22.3 s. One thin box more is refused. A unit test refuses seven thin boxes
    covering 28 of a frame's 32 pixels.
  - The `--line` mask's size is checked before the trace is drawn; the architecture page gives the ink grid's
    cost a box apart from the trace's; CLAUDE.md's edited lines are rewrapped; the plan's mutant count, the
    README's "which" and the `main.rs` comment are corrected.
  - Checks on 6246418: `cargo build --release` clean; `cargo test` 264 passed (223 unit, 14 command line,
    16 curves, 2 schema, 9 stages); clippy native and `wasm32-wasip2`, and `cargo fmt --check`, clean; the Wasm
    unit tests (223 and 12) and the stage and curve tests on `kento.wasm` passed. No stage hash moved.

- 2026-12-17, Stage 3 — merged as PR #26 (ca6a923) once CI passed on 67b2c54: Linux x86_64 and aarch64 and
  Wasm, so the 16 `score-` hashes are the same on every platform.
- 2026-12-17, Stage 4 — `kento survey <settings.json> <original> --colours N [--size WxH] [--focus]`: `--size`
  takes the frame's size when it isn't given, as `rectify`'s does, and the JSON gives each colour's count of
  pixels and the pixels counted, all integers, rather than shares; comic-spec divides.
- 2026-12-17, Stage 4 — the histogram is six bits a channel (65³ cells, 11 MB of moments), not Wu's five: at five,
  the grey fixture gave 28 colours when 64 were asked for, since a grey picture has one cell a level of the top
  bits; at six it gives 56 (ImageMagick 37), and flat colours 4 levels apart rather than 8 come back apart.
- 2026-12-17, Stage 4 — the 3 × 3 median is Stage 3's `median3`, moved to `window.rs`, which a test holds equal to
  `window::median(_, 3)`.
- 2026-12-17, Stage 4 — with `--focus` a pixel in two boxes is counted once, as the plan says; comic-spec's
  `focus_surveyed` puts the boxes' rows end to end, so it counts an overlap twice.
- 2026-12-17, Stage 4 — `kento survey` beside ImageMagick 7.1.2-38: kento's rectified picture at 400 pixels wide,
  then comic-spec's `-statistic median 3x3 +dither -colors N`, against `kento survey` at the same size. ΔE76 from
  each of kento's colours to the nearest of ImageMagick's:

  | Case | 8 colours: mean, most | 64 colours: mean, most | Colours at 64: kento, ImageMagick |
  |---|---|---|---|
  | jpeg-line-spray, jpeg-only | 4.0, 8.1 | 2.6, 7.8 | 64, 64 |
  | progressive | 4.1, 9.6 | 2.8, 6.6 | 64, 64 |
  | jpeg-444 | 5.2, 7.6 | 3.0, 11.2 | 64, 64 |
  | jpeg-grey | 4.4, 10.6 | 0.7, 6.2 | 56, 37 |
  | png-line-spray, png-no-windows | 1.8, 3.0 | 1.7, 5.2 | 64, 64 |
  | png-discs | 2.6, 7.1 | 0.9, 7.7 | 64, 49 |

  The shares differ more than the colours: on the Great Wave at 8 colours kento's lightest takes 27% of the
  picture where ImageMagick's takes 42%, as kento cuts the paper's tones into two. On the discs, a picture of flat
  colours, the main colours match to the byte (#F7E8D0, #6F9FB5, #1B2A4A) with shares within 0.2%.
- 2026-12-17, Stage 4 — the worst case, a 100-megapixel JPEG of noise at 256 colours, takes 7.6 s and 2.05 GB
  natively and 16.3 s and 1,920 MiB in `kento.wasm`; a 150-megapixel 16-bit PNG takes 3,008 MiB in `kento.wasm`.
  The JSON is the same natively and in Wasm.
- 2026-12-17, Stage 4 — checks on 542d956: `cargo build --release` clean; `cargo test` 278 passed (235 unit,
  15 command line, 17 curves, 2 schema, 9 stages), 18 `survey-` hashes added and none moved; clippy native and
  `wasm32-wasip2`, and `cargo fmt --check`, clean; the Wasm unit tests (235 and 13) and the stage and curve tests
  on `kento.wasm` passed.
- 2026-12-17, Stage 4 — review of ca6a923..08b0849, thorough (`high`): `/code-review` at `high` (in this
  session; one security finding and two nits), then `minnel:code-reviewer` on `sonnet` (1,274 s, 123,798 tokens).
  No Critical findings. One Warning: `--focus` work grows with the number of boxes, and `score::focus_checked`
  on the frame would not bound it, since a box that rounds away at the frame can fill the picture at `--size`;
  bound the scaled boxes at the picture's size, or build the mask in time linear in pixels and boxes.
  Suggestions: a test for the green-before-blue cut tie; an overflow test at 10⁸ pixels; the architecture page's
  "128 bits" for variances (both comparisons use 192); `surveyed` and `within` could be `pub(crate)`; "are one
  colour" overstates it, as one cell's pixels can go to two palette colours; the `median3` test still in
  `score.rs`; and a clearer message for `--focus` with no boxes. An independent Python port of Wu's quantiser
  matched the JSON on 210 cases.
- 2026-12-17, Stage 4 — the review's findings, all fixed in 951a171:
  - `--focus` boxes are refused once they cover more than four times the picture at its size (see Decisions);
    a refusal test covers whole-frame boxes and boxes that round away in a frame of one pixel. Settings with no
    focus boxes get their own message.
  - Unit tests for the green-before-blue cut tie (it fails on the reviewer's mutant) and for overflow at 10⁸
    pixels in a test build.
  - `surveyed` and `within` are `pub(crate)`; the `median3` test moved to `window.rs`; the architecture page says
    both comparisons are in 192 bits; README, `--help` and the architecture page say colours alike in the top
    six bits share a box, as a cell's pixels may still be counted under two colours.
- 2026-12-17, Stage 4 — checks on 951a171: `cargo build --release` clean; `cargo test` 279 passed (236 unit,
  15 command line, 17 curves, 2 schema, 9 stages), no hash moved; clippy native and `wasm32-wasip2`, and
  `cargo fmt --check`, clean; the Wasm unit tests (236 and 13) and the stage and curve tests on `kento.wasm`
  passed. The fixes are checked against the findings by hand: no Critical finding, so no re-run is due.
- 2026-12-17, Stage 4 — merged as PR #27 (e75a18c) once CI passed on 52cdbfb: Linux x86_64 and aarch64 and
  Wasm, so the 18 `survey-` hashes are the same on every platform.
- 2026-12-17, Stage 5 — `kento measure <settings.json> <original> [--size WxH]`: `--size` takes the frame's size
  when it isn't given, as `rectify`'s and `survey`'s do. The JSON holds the five measures as floats from 0 to 1,
  in comic-spec's order, as `Measures` reads them.
- 2026-12-17, Stage 5 — `colour`'s median is the chroma at rank n / 2, comic-spec's middle as `gradient` takes it;
  ImageMagick's `fx:median` is its own. The line and the gradients are on 8-bit grey (`key::grey`, Rec. 709 luma
  rounded), where ImageMagick's line works on Q16 HDRI floats.
- 2026-12-17, Stage 5 — the kinds re-checked on every comic-spec artwork whose original is in its cache, 24 rather
  than the sixteen the thresholds were set on (soup-can, aneto-caldo and avecrem have none cached). ImageMagick
  7.1.2-38 through comic-spec's own `measured`, against `kento measure` on `pixel_settings` of the same bare
  artwork at 600 × round(600·h/w), each sorted by comic-spec's `suggested`; "close" is its close call:

  | Artwork | Entry | ImageMagick: colour / line / edge / texture / spread | Kind | kento | Kind |
  |---|---|---|---|---|---|
  | great-wave | print | 0.129 / 0.090 / 0.129 / 0.008 / 0.555 | print | 0.129 / 0.091 / 0.129 / 0.008 / 0.555 | print |
  | mona-lisa | painting | 0.121 / 0.006 / 0.027 / 0.010 / 0.330 | painting | 0.122 / 0.006 / 0.027 / 0.010 / 0.330 | painting |
  | pop-mona | print | 0.140 / 0.044 / 0.077 / 0.010 / 0.479 | print (close) | 0.141 / 0.042 / 0.075 / 0.010 / 0.475 | painting (close) |
  | takiyasha-left | print | 0.155 / 0.111 / 0.103 / 0.022 / 0.401 | print | 0.153 / 0.114 / 0.103 / 0.022 / 0.401 | print |
  | takiyasha-centre | print | 0.137 / 0.098 / 0.099 / 0.012 / 0.465 | print | 0.137 / 0.099 / 0.099 / 0.012 / 0.465 | print |
  | takiyasha-right | print | 0.133 / 0.092 / 0.103 / 0.006 / 0.570 | print | 0.133 / 0.093 / 0.103 / 0.006 / 0.570 | print |
  | red-fuji | print | 0.258 / 0.079 / 0.116 / 0.009 / 0.541 | print (close) | 0.259 / 0.080 / 0.116 / 0.009 / 0.541 | print (close) |
  | young-woman | painting | 0.038 / 0.001 / 0.018 / 0.006 / 0.436 | painting | 0.039 / 0.001 / 0.018 / 0.006 / 0.437 | painting |
  | wheat-field | impasto | 0.135 / 0.068 / 0.057 / 0.018 / 0.330 | impasto (close) | 0.137 / 0.071 / 0.057 / 0.018 / 0.330 | impasto (close) |
  | grande-jatte-study | impasto | 0.096 / 0.010 / 0.036 / 0.014 / 0.305 | impasto (close) | 0.094 / 0.010 / 0.036 / 0.014 / 0.305 | impasto (close) |
  | rhinoceros | woodcut | 0.036 / 0.208 / 0.117 / 0.033 / 0.341 | woodcut | 0.035 / 0.210 / 0.117 / 0.033 / 0.341 | woodcut |
  | madame-x | painting | 0.091 / 0.001 / 0.011 / 0.003 / 0.518 | painting | 0.090 / 0.001 / 0.011 / 0.003 / 0.515 | painting |
  | sudden-shower | print | 0.096 / 0.110 / 0.064 / 0.015 / 0.376 | print | 0.094 / 0.113 / 0.064 / 0.015 / 0.375 | print |
  | glittering-sea | painting | 0.155 / 0.020 / 0.031 / 0.007 / 0.475 | painting | 0.157 / 0.020 / 0.031 / 0.007 / 0.474 | painting |
  | sailing-boats-evening | painting | 0.125 / 0.018 / 0.025 / 0.006 / 0.498 | painting | 0.125 / 0.018 / 0.025 / 0.006 / 0.497 | painting |
  | sailing-boats-night | painting | 0.123 / 0.004 / 0.014 / 0.006 / 0.352 | painting | 0.122 / 0.004 / 0.014 / 0.006 / 0.351 | painting |
  | sailing-boats-mist | painting | 0.098 / 0.012 / 0.022 / 0.008 / 0.366 | painting | 0.098 / 0.012 / 0.022 / 0.008 / 0.364 | painting |
  | taj-mahal-mist | painting | 0.065 / 0.016 / 0.032 / 0.006 / 0.535 | painting | 0.063 / 0.017 / 0.032 / 0.006 / 0.534 | painting |
  | hirosaki-castle | impasto | 0.266 / 0.050 / 0.058 / 0.017 / 0.330 | impasto (close) | 0.267 / 0.053 / 0.058 / 0.017 / 0.330 | impasto (close) |
  | yomei-gate | painting | 0.196 / 0.034 / 0.051 / 0.010 / 0.395 | painting | 0.196 / 0.036 / 0.051 / 0.010 / 0.394 | painting |
  | toshogu-shrine | painting | 0.062 / 0.016 / 0.039 / 0.009 / 0.398 | painting | 0.063 / 0.018 / 0.039 / 0.009 / 0.397 | painting |
  | harvesters | painting | 0.180 / 0.065 / 0.069 / 0.015 / 0.399 | painting (close) | 0.180 / 0.067 / 0.070 / 0.015 / 0.399 | painting (close) |
  | mada-primavesi | painting | 0.115 / 0.028 / 0.039 / 0.011 / 0.389 | painting (close) | 0.114 / 0.029 / 0.039 / 0.011 / 0.389 | painting (close) |
  | dance-class | painting | 0.103 / 0.011 / 0.033 / 0.006 / 0.476 | painting | 0.102 / 0.012 / 0.033 / 0.006 / 0.475 | painting |

  The largest differences are 0.0021 in colour, 0.0030 in line, 0.0024 in edge, 0.0002 in texture and 0.0043 in
  spread. One kind moves: pop-mona, a print by its entry, is a print by ImageMagick's edge (0.0772, over `EDGED`
  of 0.075) and a painting by kento's (0.0747). The highest edge of a painting is harvesters' 0.0695. Proposed for
  comic-spec when it moves to `kento measure`: `EDGED = .072`, which sorts all 24 as their entries say, pop-mona
  and harvesters both as close calls.
- 2026-12-17, Stage 5 — the worst case, a 100-megapixel JPEG of noise, takes 8.8 s and 2.27 GB natively and
  17.7 s and 1,920 MiB in `kento.wasm`; a 150-megapixel 16-bit PNG takes 3,008 MiB in `kento.wasm`. The JSON is
  the same natively and in Wasm.
- 2026-12-17, Stage 5 — the architecture page's "128 or 192 bits" for the survey, left over from Stage 4's review
  fix, now says 192.
- 2026-12-17, Stage 5 — checks on 50b6708: `cargo build --release` clean; `cargo test` 287 passed (242 unit,
  16 command line, 18 curves, 2 schema, 9 stages), 8 `measure-` hashes added and none moved; clippy native and
  `wasm32-wasip2`, and `cargo fmt --check`, clean; the Wasm unit tests (242 and 14) and the stage and curve tests
  on `kento.wasm` passed. The README's example ran as written on `kento.wasm`.
- 2026-12-17, Stage 5 — review of e75a18c..ea43e60, thorough (`high`): `/code-review` at `high` (in this
  session, two nits), then `minnel:code-reviewer` on `sonnet` (368 s, 92,461 tokens). No Critical findings and no
  Warnings. Suggestions: the architecture page's "originals are to hand" means nothing to a reader; `edge` and
  `texture` are over comic-spec's 510 and never pass about 0.71, where the docs say each measure runs to 1; say
  in the README and `--help` that the settings' levels and saturation are applied, as comic-spec measures the
  bare original; and a unit test that `measured` takes the gradients after the 3 × 3 median, which only the stage
  hashes catch today. The reviewer set kento beside comic-spec's pipeline on kento's own rectified picture at six
  sizes (within 0.0021), and found `kento.wasm` runs the 100-megapixel case in 1,792 MiB.
- 2026-12-17, Stage 5 — the review's Suggestions, all taken in bd6e6b4: the docs, README and `--help` say `edge` and
  `texture` are at most √2 / 2 and that the settings' levels and saturation apply; the architecture page drops
  "to hand"; and a unit test of one dark pixel in a flat field, which the line finds and the 3 × 3 median clears
  before the gradients, fails on the reviewer's mutant. No Critical finding, so no re-run is due. The Wasm memory
  is left at 1,920 MiB, this session's own measure at 64 MiB steps, on the safe side of the reviewer's 1,792.
- 2026-12-17, Stage 5 — checks on bd6e6b4: `cargo build --release` clean; `cargo test` 288 passed (243 unit,
  16 command line, 18 curves, 2 schema, 9 stages), no hash moved; clippy native and `wasm32-wasip2`, and
  `cargo fmt --check`, clean; the Wasm unit tests (243 and 14) and the stage and curve tests on `kento.wasm`
  passed.
- 2026-12-17, Stage 5 — merged as PR #28 (8edabae) once CI passed on ab62b0c: Linux x86_64 and aarch64 and Wasm,
  so the 8 `measure-` hashes are the same on every platform.
- 2026-12-17, Stage 6 — draw, score, survey and measure had their worst cases measured in their own stages;
  `kento rectify` had none. Measured on macOS aarch64, the Wasm memory the least `max-memory-size` that runs, to
  64 MiB: a 100-megapixel JPEG of noise at 10,000 × 10,000, 4.5 s and 1.97 GB natively and 5.7 s and 1,920 MiB in
  `kento.wasm`; the same at 16,384 × 6,103, 4.0 s and 1.50 GB, and 5.1 s and 1,472 MiB; a flat 16-bit RGBA PNG of
  150 megapixels at 10,000 × 10,000, 3.2 s and 2.53 GB, and 4.2 s and 3,008 MiB. Each PPM is the same natively
  and in Wasm. The architecture page has them under "Making the reference".
- 2026-12-17, Stage 6 — the README, the architecture page's command paragraphs, sections and module table, and
  `--help` already describe every command; read through, nothing changed but rectify's new section.
- 2026-12-17, Stage 6 — the hand-over list is a section of this plan, so it is archived with it, and names
  comic-spec's functions rather than its line numbers. No CHANGELOG line: nothing a user sees changes.
- 2026-12-17, Stage 6 — checks on 6aa0f23: `cargo build --release` clean; `cargo test` 288 passed (243 unit,
  16 command line, 18 curves, 2 schema, 9 stages), no hash moved; clippy native and `wasm32-wasip2`, and
  `cargo fmt --check`, clean. No code changed since bd6e6b4, so the Wasm test runs there still stand.
- 2026-12-17, Stage 6 — review of 8edabae..6bc51fc, light (`low`), `minnel:code-reviewer` on `sonnet` (18 s,
  23,970 tokens); no `/code-review` at this depth. No Critical findings and no Warnings. It found every function and constant the
  hand-over names in comic-spec's script, and the rectify table matching these Deviations. Suggestions: say
  `EDGED` moves from .075 to .072, beside `LINED` on its line, taken; and check the hand-over's claims about
  comic-spec's workflows and `docs/tracing.md`, which it did not read. Those were read in this session:
  `ci.yml` installs ImageMagick and checks its version, `trace-check.yml` installs ImageMagick and librsvg and
  writes `imagemagick.txt`, and `pages.yml` installs librsvg alone. No re-run is due.
- 2026-12-17, Stage 6 — merged as PR #29 (229c8ff) once CI passed on 796d6f1: Linux x86_64 and aarch64 and Wasm.
  comic-spec's switch-over waits for a kento release that carries these commands; that work is comic-spec's.
## Decisions
- 2026-12-16 — kento draws traces itself rather than scoring a picture `rsvg-convert` drew — because the drawn
  trace is half of every score, and `--levels` decides on the structure score; with rsvg's raster neither is the
  same on every machine.
- 2026-12-16 — `denoise` stays deferred — because no artwork entry sets it, and comic-spec can drop its
  ImageMagick engine while refusing `denoise`.
- 2026-12-16 — One settings file, with `inks` and `blocks` required only for sorting, and each call's own size or
  count as a flag — because the survey runs before an artwork has inks, and a size that changes from call to
  call isn't a property of the artwork.
- 2026-12-16 — kento computes all five kind measures, the gradient ones included — because their squared
  gradients are integers, so the sort is exact, and comic-spec then hands over no picture to measure.
- 2026-12-17 — kento's drawing scales each axis on its own, to the size asked for exactly — because the
  reference is made at the size asked for, and a drawing that keeps the trace's aspect lands a pixel off and
  needs a resize before it is compared.
- 2026-12-17 — A drawing's steps are weighted from their measured costs in `kento.wasm`: 1 a byte of path data
  and a pixel laid or emptied, 40 a point read and scaled, 12 a line and 6 a cell piece — because one count then
  bounds the time whichever work a trace asks for: 2^32 steps take at most 4.8 s there, as `MOST_VISITS` does for
  the curve stage. (Amended after the review: the first weights left out reading and scaling the points.)
- 2026-12-17 — A score's windows are centred on every pixel, the picture's edge pixels repeated beyond it, as
  ImageMagick's edge virtual pixels do — because a focus box may be smaller than a window, and every box must have
  a score.
- 2026-12-17 — A score's focus boxes may cover the frame four times in all, overlaps counted each time — because
  each is scored as a picture of its own, and a bound on their total area bounds the work they add, while boxes
  that overlap, or a box over the whole frame beside others, still pass. Each box and the frame are counted with
  the 5 pixels SSIM's windows reach beyond them every way, because a box's structure costs a row's margin
  whatever its width: by area alone, 40,000 boxes a pixel wide and 10,000 tall passed and took 185 s natively.
  (Amended after the review: at first once. Amended after the re-run: the margin.)
- 2026-12-17 — `kento score` has no work limit of its own beyond those of the frame, the focus boxes and the
  drawing — because its pixel work is set by the frame and the boxes, both bounded by the settings, and the trace's
  drawing is held to `MOST_DRAW_STEPS` as `kento draw`'s is (at 100 megapixels, 21 layers), twice with `--line`,
  which draws the line layer again. (Amended after the review: it said the trace's content set none of the work.)
  At 100 megapixels, with four boxes over the whole frame, it takes 62 s natively and 145 s in `kento.wasm`.
- 2026-12-17 — A survey's focus boxes may cover the picture four times in all, overlaps counted each time, counted
  at the size asked for and with no margin — because the mask is made there, a row's fill for each row of each
  box, and a box that rounds away in the frame may still cover the picture at a larger size, so the score's bound
  in the frame would not hold it. A fill is at least a pixel wide, so area alone bounds the work. (Added after the
  review.)

## Corrections
- 2026-12-17 — retro: 0 escaped of 6 fixes since e1ce2a9 (b682825, from the coarseness search's branch, counts in
  that plan's)
