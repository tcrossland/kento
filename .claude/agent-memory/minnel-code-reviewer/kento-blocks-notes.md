---
name: kento-blocks-notes
description: Verified facts about kento's Stage 4 (src/blocks.rs, src/window.rs): libm cbrt determinism, brute-force checks, timing and memory at the limits, test gaps; dated 2026-12-15
metadata:
  type: project
---

Verified 2026-12-15 on the uncommitted Stage 4 tree over b171bb7; recheck if src/blocks.rs or src/window.rs moved.

- `libm::cbrt` (0.2.16, CORE-MATH port) calls `fma`: hardware `fmadd` on aarch64 (4 in the binary, in libm's cbrt),
  runtime-detected FMA or a software one on x86. A scratch crate hashing cbrt over all 16.7M x 3 Oklab arguments gave
  one hash for default features and for `force-soft-floats` (zero fmadd): the two fma paths agree. `libm::pow` has no
  fma. CI x86 runners have hardware FMA, so the software path is not run there. Method: two builds of one crate with
  `--features soft = ["libm/force-soft-floats"]`, FNV over `to_bits`.
- Brute-force checks against the release binary (PIL for PNGs, `python3 -I`): median (window 3 to 255), mode and sRGB
  nearest equal a Python sort/count on 8 shapes (1 x 9, 9 x 1, window over the picture, 256 inks), both spaces.
  Oklab nearest equals a Python `**(1/3)` implementation on 60,000 random pixels, 40 inks: 0 disagreements.
- Timing and memory (macOS aarch64, release): 100 MP blocks (16384 x 6103), 256 inks, median 7 + mode 7: 15 s,
  2.2 GB RSS; with 254 `only` entries and `--stages` 19 s, 2.8 GB; original 6000 x 16000 plus key at 100 MP: 24 s,
  3.4 GB RSS / 3.85 GB footprint. Windows of 255: 2.3 us a pixel (6 MP: 14 s, so about 4 min at 100 MP); a 1 x 16384
  picture at 255: 8 s from the window-area row start. Stages are always built, `--stages` only gates writing them.
- Test gaps: `a_box_on_the_whole_pixels_edge_is_exact` does not pin the single-rounding corner (mutating
  `i * frame / count` to `i * (frame / count)` leaves unit and stage tests green; 7 columns over 2 or 600 would pin
  it); `y1` exclusive is pinned only by the stage hash (jpeg-only), not by a unit test; no test with one free ink;
  no mode test with a window over the picture.
- Comment `Median`: "moves the candidate a step or two" is untrue for a sparse histogram (it scans bins).
- sed on macOS needs `sed -i ''`; I removed scratch with `chmod -R u+w` then `rm -r`.
