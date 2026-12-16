---
name: kento-memory-notes
description: Peak memory of kento on 150 MP originals, the 2026-12-16 memory cut, the work limits and loop cap, the worst passing loop (Hilbert recipe), how to measure
metadata:
  type: project
---

Measured 2026-12-16 on the uncommitted tree over 8f438af (512 MiB file limit, stages made only with `--stages`),
macOS aarch64, `/usr/bin/time -l`, flat 12,000 x 12,500 PNGs. Re-measure if `pixels` in src/lib.rs has moved.
See [[kento-review-notes]].

- Artwork-sized settings, without `--stages`, before to after: 8-bit RGB 1.54 to 0.68 GiB, 16-bit RGBA 2.66 to
  1.80, RGB padded to 512 MiB 2.04 to 1.18.
- Largest settings (9,798 x 10,206 blocks, 256 inks, `only`), without `--stages`: RGB 3.43 to 2.63 GiB, 16-bit
  RGBA 5.24 to 3.75.
- With `--stages` the peak is about unchanged. The 16-bit largest case varies 4.5 to 5.2 GiB between runs of
  either binary, so repeat a run before calling a difference a regression.
- `original = /dev/zero` exits at once at 0.50 GiB; a 512 MiB pipe on stdin costs the same as the file (no
  doubling overshoot).
- The peak at large settings is the resize's between-passes buffer, not sorting, so the `moded.clone()` in
  `blocks::sorted` with no `only` (declined at Stage 4) doesn't set the peak.
- The settings file is still read unbounded (`read` in src/main.rs).
- To compare with a base commit: `git archive <sha> | tar -x` into a scratch folder, `cargo build --offline
  --release`. Craft PNGs with stdlib zlib; no PIL needed.
- Memory ceilings written in the plan were understated at three reviews that measured (pixel Stage 3 and 7,
  curve Stage 2): the author measures typical worst cases, so build the adversarial one.
- Curve stage, cefdf03 (2026-12-16): a 16,384 x 6,103 comb (top row plus every other column) is one loop of 1e8
  corners, 1.1 GB peak for `loops::loops` alone against the plan's "200 MB on every grid". With `--stages`,
  1,000 x 1,000 noise of 256 inks takes 1.3 GB and writes 1.2 GB (all layers' texts are held until the end).
  Three 100 MP grids without loops: 502 MB.
- The comb is not the longest loop. An induced tree (top row; teeth every 3 columns; leaves on the left in odd rows
  from 3, on the right in even rows from 2) is one loop of 133,313,936 corners, 2.6 GB with `--stages` against the
  comb's 2.0 (027e25c, 2026-12-16). Use it as the worst single loop, and don't call it the maximum either.
- Fit stage, be97aa2 (2026-12-16): `--stages` now costs about 34 bytes a corner (a 4,096-wide comb of 9M corners
  peaked at 307 MB), so the 133M-corner tree is about 4.5 GB, extrapolated and not run, against the plan's 2.34 GB
  for an uncommitted build without `--stages`. Time there is the quadratic Douglas-Peucker (931 s, per the plan).
- Work limits, 44145bd (claude/work-budget, 2026-12-16): curve-stage grids are held to 100 MP (`settings::
  MOST_SIZE_PIXELS`), not the original's 150 MP. `loops::loops` yields one loop at a time but `walk` builds its whole
  `Vec<Corner>` (8 B a corner) before `hold` charges, so the pre-charge peak is that Vec's doubling: a loop over
  2^27 = 134,217,728 corners takes a 2 GiB capacity (3 GiB while it reallocates). The measured 133.3M-corner tree is
  0.7% under that step; the derived ceiling is 2WH+W+H = 200M edges at 100 MP, so the doc's "under 3 GiB" is not
  derived. `hold` is a cumulative count over the run, not a simultaneous one. Tests pass in debug (177/10/12/2/9).
- Loop cap, 6e0d93d (2026-12-16): `loops::next_within(most)` stops a walk at MOST_POINTS corners, so the pre-charge Vec
  is at most 128 MiB. The worst passing run is ONE loop of exactly 2^24 corners (`hold` is cumulative, so only one fits):
  a Hilbert curve of order 11 drawn 1 px wide on a 4,095 square, one ink, grid 1, decimals 0, min_area 0, tolerance 0,
  `kento curves`, passes at 1.53 GB native (3.5 s) and 2.47 GB in kento.wasm (5.9 s); with `--stages` it is refused
  at 2.63 GB. Tolerance 1.3: 0.60 GB. Derived: about 128 B a point (middles 8, cubics 64 x 1.5 while growing, u 8,
  corners 16). Combs and spirals hit MOST_VISITS near 2M corners (skeleton visits grow faster than N), so use a
  Hilbert curve (about 19 skeleton visits a point) for a big loop that passes. The doc's "second row is the most a
  run that passes can hold" (1,115 MB) was false by 2.2x; still under 4 GiB.
