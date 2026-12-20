---
name: kento-survey-notes
description: kento survey (src/survey.rs, lib.rs survey_checked, advisory plan Stage 4) as verified 2026-12-17 on 542d956; independent Wu port, focus-box bound at the picture's size, overflow check, mutants
metadata:
  type: project
---

Verified 2026-12-17 on 542d956 (claude/survey, first review; merged in PR #27); recheck if src/survey.rs has moved. See
[[kento-score-notes]], [[kento-memory-notes]].

- Correct as far as checked: an independent pure-Python Wu (exact Fractions, sparse cells summed per cube, not
  prefix sums) over `kento rectify` output + 3x3 median gave identical JSON on 150 random pictures (noise, few
  colours, blobs, grey, 3-level, 1x1 to 40x30, N from 1 to 256) and on 60 `--focus` cases with a frame unlike the
  picture size, boxes off the frame, overlaps (dedupe), and "no pixel" refusals. Method: write PNG with zlib, python
  without `-I` (it drops PYTHONPATH; `-I` cannot import sibling scripts).
- Overflow: 1e8 pixels spread over corners and 1e6 random colours, `quantised(&tally, 256)` in a debug scratch test,
  no overflow; the doc's bounds (over under 2e29, under 2.5e15) hold. A unit test now covers it (951a171).
- Fixed in 951a171: `--focus` boxes had no bound on their count; they are now bounded at the picture's size, since a
  box that rounds away in the frame can still be large at `--size`. Bound scaled boxes where the work is done.
- Measured: 150 MP 16-bit RGBA flat PNG to 100 MP, 256 colours: 5.4 s, 3.10 GB RSS / 3.47 GB footprint (doc 3.39).
- Mutants: the blue-before-green tie is killed by a unit test since 951a171. `lo + 1..hi` to `..=hi` and
  `.filter(m.w > 0)` to `>= 0` are equivalent. Two mutants (never stop on zero variance; don't zero a failed cut)
  hang rather than fail.
- `survey` is `pub` with an assert on colours, as `blocks::sorted` is: the project's precedent, kept honest by lib `survey_checked` running first.
- My grep for "failed" in cargo output matches "0 failed": classify a mutant by `FAILED` or a nonzero exit.

## `--hues` (survey::hues, claude/hue-survey, reviewed 2026-12-20 on fee8ce6; recheck if `hues` has moved)

- Independent Python port (rectify PPM + median3 + the method as written, floats via math.atan2/cbrt) matched the
  CLI byte for byte on 60 random pictures (blobs, noise, patches, one-hue ramps; 3-7 random or grey inks; N 1 to
  256), all non-empty; also the fixture pictures. The port reads the same spec, so it checks the code, not the design.
- Memory: the plan's "worst case" row is a JPEG of noise, few distinct colours. A uniform-random 8000x8000 PNG
  (nearly all 16.7M colours) took 1.23 GB without `--hues` and 1.58 GB with, 3 inks; 256 random inks 1.31 GB (fewer
  colours off in hue) but +6 s. The hue phase (`bins` of 32-byte `Off`, slack up to 2x, refs for groups and
  `vivid_apart`) is about 1.3 GB over the live smoothed picture, so under the decode peak at 100 MP (2.05 GB);
  Wasm at 64 MP fails below 1.35 GB for both, so no rise there.
- Surviving mutants (unit tests): `>` to `>=` in the vivid test, `<=` to `<` in the quartile spread and in the
  darker-half test, the chroma and a-b cut-offs, the nearest-ink tie `<` to `<=`, and both dedupes in the final
  loop (`palette.contains`, `given.contains`). Killed: the equal-bin tie, the flat-top climb, `FEWEST`.
- zsh does not word-split `$f`: pass flags as separate words when timing runs in a loop.

## `--hues` by area (claude/hues-by-area, 8a8b4a2, reviewed 2026-12-20; recheck if the final sort in `hues` has moved)

- Method that worked: build the parent in a scratch `git worktree` (own CARGO_TARGET_DIR, 12 s), run old with
  `--hues 256` on 78 random PNG/settings pairs, check new == stable partition of old by `count*2000 < pixels`, and
  new `--hues k` == its first k. 0 mismatches, 26 of 78 reordered. 1-ink settings error ("2 to 256 inks"): not a bug.
- The new unit test kills dropping the partition; the boundary mutant `<` to `<=` in `under` survives (no test at
  exactly one in 2,000). BSD sed fails on `&` and `|` edits: use python for mutants.
