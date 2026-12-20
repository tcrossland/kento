---
name: kento-picture-notes
description: kento score --picture (traced_picture in lib.rs, picture arm of score in main.rs), reviewed 2026-12-20 on b5a3ed3; alpha drop, check order, doc claims verified
metadata:
  type: project
---

Reviewed 2026-12-20 on b5a3ed3 (branch claude/score-picture); recheck `traced_picture` if it has moved. See
[[kento-score-notes]], [[kento-memory-notes]].

- Verified: README/architecture numbers for `rsvg-convert` on png-line-spray are right (colour 6.53675 vs 6.53515,
  structure +0.00003, same accents). `kento svg` writes an opaque background path, so the doc's example is RGB; an
  SVG without one (strip the first `<path>`) gives an RGBA PNG and colour 52.46 vs 6.54 with `-b '#F7E8D0'`: `decode`
  `png()` calls `into_rgb8()`, which keeps the stored RGB (black) of alpha-0 pixels. Raised as a Warning: the
  original's decode also drops alpha (documented in `decode`), but for a picture "any renderer will do" misleads.
- Order in the picture arm of `score` (main.rs): reads the picture (up to 512 MiB) BEFORE `picture_size` and
  `focus_checked`, which `traced_picture` does after the read; the trace arm checks first. Bounded, so no invariant
  breach. The frame-size check also comes after a full decode (up to 150 MP, derived peak ~1.65 GB for 16-bit RGBA,
  below the original's own peak), though the header knows the size.
- Memory: picture file is a temporary dropped before the original is read; held drawn = 3 B/px of frame as for a trace.
- web/test/kento.mjs stand-in has no `--picture`, so the two new tests are rightly in the `--skip` list of ci.yml's
  web job; the Wasm (wasmtime) job runs them. Docs that still list refusal kinds without `picture`: the exit-code
  table and the `error.rs` row in docs/architecture.md.
