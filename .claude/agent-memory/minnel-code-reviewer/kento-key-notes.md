---
name: kento-key-notes
description: Verified facts about kento's Stage 5 (src/key.rs: grey, smooth, around, line, spray, kept_over), brute-force and ImageMagick checks, memory at the limit, small gaps; dated 2026-12-15
metadata:
  type: project
---

Verified 2026-12-15 on the uncommitted Stage 5 tree over 5f8c180; recheck if src/key.rs or `pixels` in src/lib.rs moved.

- Brute force: a pure-Python re-implementation (luma, sorted-window median with clamped edges, difference clamped,
  threshold as `10000 d > 255 * hundredths` with Decimal half-up, `kept_over` by `y*gh//h`, `x*gw//w`) matched
  line.pgm and spray.pgm on 40 random cases (key 1 x 1 to 70 x 50, grids 1 x 1 to 140 x 100, smooth 0 to 5, window 1
  to 11, thresholds 0, 0.01, 19.996, 99.99, 100). 0 differing pixels. No numpy on this Mac; `python3 -I`, scratch
  script reads the `3-key-sized.ppm` stage.
- ImageMagick 7.1.2-38 (`/opt/homebrew/bin/magick`): its `-colorspace Gray` of an sRGB picture is the same luma as
  `key::grey` to within 1 level (374 of 543,600 pixels differ, none by more than 1), so the plan's "not this luma"
  overstates it; the line differs from IM's pipeline in 434 of 543,600 pixels (jpeg-line), as the plan says.
- Largest settings (blocks and key both 16,384 x 6,103, smooth 7, window 25, line and spray, `--stages`, small JPEG
  original): 20.7 s, 3.08 GB RSS, 3.5 GB footprint on macOS aarch64. Plan's 2.4 GB figure is for the key alone.
- `stages.sha256` is checked as a whole file against the found text, so "only gains lines" is read from
  `git diff` (`^-` lines), not from the test.
- Gaps seen: `kept_over` scans `allowed` (a Vec, up to 256) per fleck pixel, so a noisy key at 100 MP with a
  wide `over` is slow (a 256-entry lookup would fix it); `thresholded`'s clamp has no test; the `over` list is not
  checked for duplicates (harmless).
- Wording found: usage text says "the sprays' inks" (should be "the spray's"); the lib.rs module doc line wrap is
  ragged after the Stage 5 edit; CLAUDE.md's Invariants section is still the template placeholder text, so the
  determinism invariant is quoted from the brief, not from CLAUDE.md.
