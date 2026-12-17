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
