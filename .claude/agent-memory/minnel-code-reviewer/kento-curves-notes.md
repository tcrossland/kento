---
name: kento-curves-notes
description: Verified facts about kento's curve stage (read_pgm, loops port, comic-spec fixtures and pinned commit, float_roundtrip), how to check them, dated 2026-12-16
metadata:
  type: project
---

Stage 1 (boundary) verified on 6790a9c, Stage 2 (loops) on cefdf03, both 2026-12-16; recheck if src/netpbm.rs
`read_pgm`, src/loops.rs or `curves` in src/lib.rs has moved. Memory figures: [[kento-memory-notes]].

- `read_pgm`: fuzzed through the binary (4,000 mutations): no panic, nothing written on a refusal, agreed with an
  independent reader. It refuses a vertical tab as white space and ends a comment at LF only; neither matters for
  ImageMagick or Python output.
- `float_roundtrip`: the unit test `a_float_is_read_as_the_double_its_text_names` really guards it.
- Loops port matches Python's `loops`: 2,861 layers of random grids through the binary (2 to 256 inks, masks),
  no difference. To check: `git -C ../comic-spec show <sha>:scripts/trace_art.py` into the scratchpad and import
  it with `importlib` (put it in `sys.modules` first). `tests/fixtures/loops/make.py` regenerates byte-equal in a
  copy of `tests/` (Python 3.15.3).
- A loop's start corner never holds two edges (exhaustive to 4 x 5 and 5 x 4), so the start branch for two in
  `walk` is never taken; it mirrors Python's `ends.pop()`.
- comic-spec commits that kento's docs pin can be unpushed: 15e0d66 (Stage 2 fixtures) was only on the local
  `main` on 2026-12-16, and `read_pgm` was missing at origin's. Check any pinned SHA with `git branch -r
  --contains` and `git ls-remote origin` in ../comic-spec.
- comic-spec claims in the plan/ADR held (2026-12-16): 108 committed traces, keys only width, height, layers.
- Settings: `inks` is 2 to 256; `focus.boxes` are not checked for x0 < x1 (the plan said decide before Stage 3);
  `expect("a line or a spray has a key")` in `curves` is backed by `checked`.
- No test drives the `read_at_most` cap through the binary (open since Stage 1).
