---
name: kento-score-notes
description: kento score (src/score.rs, lib.rs traced/score/mapped, advisory plan Stage 3) as verified 2026-12-17 on 82e613f; IM checks, SSIM brute force, memory at 150 MP, draw-step limit, the box-margin lesson
metadata:
  type: project
---

Verified 2026-12-17 on 82e613f, re-reviewed on d9937ea (merged in PR #26); recheck if src/score.rs has moved. See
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
  The pixel path's ceiling comes from the 16-bit RGBA decode, not a JPEG of noise: derive a bound from that.
- A draw costs 2 steps per pixel per layer plus the path, so at 100 MP (frame max) a trace of 22 layers is refused
  ("drawing would take more than 4294967296 steps"), 21 pass. `--line` parses and draws the trace twice (two step budgets).
- Fixed in e147ecc (re-review 2026-12-17, d9937ea): `score::reach_hundredths` equals Python's
  `f"{max(1.0, 1.5*w/1000):.2f}"` at every width 1..16384 (checked by dumping it from a scratch test); all ten
  mutants of it, `mapped`, `regions`, `lone`, `near` and `focus_checked` are killed by the unit tests now.
- Fixed in 6246418: by area alone, 40,000 boxes 1 wide x 10,000 tall took 185 s native, as per-box work is SSIM's
  11-row ring. Boxes and frame are now counted with 5 px margin each way. Derive a box bound with its margin.
- Tiny-box count (100,000 1-px boxes, 600x400 frame) costs 0.04 s: per-box allocation is not a problem.
- Mutants: `cargo test --offline --lib score::` in a scratch copy ([[kento-review-notes]], Habits), mutated by a
  python replace of the original text. A 16-bit RGBA PNG from zlib with a repeated row is 9 MB.
- Multi-trace score (claude/score-several-traces, f8d2acc, reviewed 2026-12-18; recheck `score` in main.rs): the
  check pass is `draw::checked` = `formed` (`read` + `walk` with a no-op step), which does NOT scale points, so
  `Canvas::scaled`'s "a point lies too far from the canvas" (frame-dependent, `MOST_REACH`) is only found when a
  trace is drawn: a later trace gives it after the original is read (`h1000000000` in a 4-unit trace at 600 px).
  Docs claimed only draw steps were left. Also `kento::traced` checks the `--line` size inside the first trace's
  `about`, so it is named `trace` with several (confirmed). Later-trace peak = reference (3 B/px) + one draw,
  about 1.9 GB at 100 MP by derivation, below the rectify peak. `scored_against`'s size refusal has no test.
