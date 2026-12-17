---
name: kento-score-notes
description: kento score (src/score.rs, lib.rs traced/score/mapped, advisory plan Stage 3) as verified 2026-12-17 on 82e613f; IM checks, SSIM brute force, Wasm memory beyond the doc, draw-step limit, surviving mutants
metadata:
  type: project
---

Verified 2026-12-17 on 82e613f (claude/scores, not pushed, no CI); recheck if src/score.rs has moved. See
[[kento-draw-notes]], [[kento-memory-notes]], [[kento-wasm-notes]].

- Correct as far as checked: `colour`, `structure`, focus (two boxes, half-even rounding) and mapped colour/focus
  equal ImageMagick 7.1.2-38 on png-line-spray (6.5352 vs 6.53495; DSSIM 0.07709 vs 0.07709; focus 14.894 vs
  14.8935; mapped 3.1704 / 4.9683). `dissimilarity` equals a naive f64 SSIM (same Gaussian weights, clamped
  edges) to 1.3e-14 on 12 sizes from 1x1 to 40x6 and on a sub-region (ring buffer and edge repeat are right).
  Every divide is guarded, so scores are finite; `serde_json` writes NaN as `null` and never errs, so the
  `.expect("scores are finite numbers")` in main.rs guards nothing.
- Memory beyond the doc's "a little over half of 4 GiB" (measured with `wasmtime -W max-memory-size`): trace score of
  a flat 16-bit RGBA PNG 12,000 x 12,500 (9 MB file, 150 MP) to a 10,000 x 10,000 frame with `--line`: native 3.9 GB
  RSS / 4.1 GB footprint, Wasm passes at 3.5 GiB, fails at 3.25. Ink-grid score of the same at 10,000 x 10,000
  blocks: native 4.0 GB, Wasm passes at 3.5 GiB. `kento rectify` alone is 3.4 GB there; score adds the held drawing
  (300 MB). Corners/levels/saturation lower the peak (2.7 GB). A noise PNG 150 MP: 3.35 GB, 27 s native, 64 s Wasm.
  Worst input for the pixel path is the 16-bit RGBA decode, so build that one, not a JPEG of noise.
- A draw costs 2 steps per pixel per layer plus the path, so at 100 MP (frame max) a trace of 22 layers is refused
  ("drawing would take more than 4294967296 steps"), 21 pass. The plan's Decision "no work limit ... not by the
  trace's content" is wrong. `--line` parses and draws the trace twice (two step budgets).
- Mutants that survive the unit tests (kill only by stage hashes): swap kx/ky or drop the scaling in
  `score::mapped` (no unit test of `mapped`); `lone = drawn - within(original, traced)` (all test line pairs have
  equal counts: add a 5-row trace against a 1-row original at r 1); `.max(1)` to `.max(0)` in `regions`. Killed:
  near 9 to 8, `<=` to `<`, tie rule, ACCENTS_IN, round half away, reach - 1.
- comic-spec's `line_difference` makes `Disk:{r:.2f}`; kento tests d <= r exactly. They differ at 381 of the widths
  1..16384 (IM at width 1331: r 1.9965 gives Disk:2.00, keeps a pixel 2 away; kento says far). Checked with
  magick. Suggest rounding r to hundredths or saying so.
- `focus_checked` sums box areas (overlaps count twice): two 60% boxes are refused by score while `kento trace`
  accepts the same settings. Neither README nor --help says boxes are limited.
- Doc spots that went stale with this stage: CLAUDE.md overview, layout and untrusted-input invariant (also left
  stale at Stage 2); README and --help "every score 0" with `kept` 1.
- Method: scratch copy by `git archive HEAD | tar -x`, own CARGO_TARGET_DIR, `cargo test --offline --lib score::`;
  mutate with python replace of the original text; 16-bit RGBA PNG from zlib with a repeated row is 9 MB.
