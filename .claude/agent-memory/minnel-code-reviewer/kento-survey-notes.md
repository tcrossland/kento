---
name: kento-survey-notes
description: kento survey (src/survey.rs, lib.rs survey_checked, advisory plan Stage 4) as verified 2026-12-17 on 542d956; independent Wu port, focus-box cost bound gap, overflow check, mutants
metadata:
  type: project
---

Verified 2026-12-17 on 542d956 (claude/survey, first review); recheck if src/survey.rs has moved. See
[[kento-score-notes]], [[kento-memory-notes]].

- Correct as far as checked: an independent pure-Python Wu (exact Fractions, sparse cells summed per cube, not
  prefix sums) over `kento rectify` output + 3x3 median gave identical JSON on 150 random pictures (noise, few
  colours, blobs, grey, 3-level, 1x1 to 40x30, N from 1 to 256) and on 60 `--focus` cases with a frame unlike the
  picture size, boxes off the frame, overlaps (dedupe), and "no pixel" refusals. Method: write PNG with zlib, python
  without `-I` (it drops PYTHONPATH; `-I` cannot import sibling scripts).
- Overflow: 1e8 pixels spread over corners and 1e6 random colours, `quantised(&tally, 256)` in a debug scratch test,
  no overflow; the doc's bounds (over under 2e29, under 2.5e15) hold. Worth adding as a unit test.
- Focus-box cost: `survey::within` fills once per box, so time is the sum of box areas (about 21 GB/s: 400
  whole-frame boxes at 100 MP cost 1.9 s more); settings validation bounds each coordinate only, never the count.
  `score::focus_checked(boxes, frame)` is NOT a sufficient fix: it clips at the frame, so a box such as
  [0.6,0,1,1] on a 1x1 frame is dropped there (rounds to nothing) yet is 4000 x 10000 px at `--size 10000x10000`
  (2000 of them: +6.7 s). Bound it on the scaled boxes at the picture's size, or build the mask in O(pixels).
- Measured: 150 MP 16-bit RGBA flat PNG to 100 MP, 256 colours: 5.4 s, 3.10 GB RSS / 3.47 GB footprint (doc 3.39).
- Mutants surviving the unit tests: blue-before-green tie (`!b.exceeds(g)` to `g.exceeds(b)`; no test has green and
  blue equal and over red). `lo + 1..hi` to `..=hi` and `.filter(m.w > 0)` to `>= 0` are equivalent. Two mutants
  (never stop on zero variance; don't zero a failed cut) hang rather than fail.
- Doc nits: "colours alike in the top six bits are one colour" holds for the palette, but each full colour goes to
  its nearest palette entry, so one cell's pixels can split. `survey` is `pub` with an assert on colours, as
  `blocks::sorted` is: the project's precedent, kept honest by lib `survey_checked` running first.
- My grep for "failed" in cargo output matches "0 failed": classify a mutant by `FAILED` or a nonzero exit.
