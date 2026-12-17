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
  it with `importlib` (put it in `sys.modules` first). `tests/fixtures/curves/make.py` regenerates byte-equal in a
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

Stage 3 (fit.rs, `outline`/`corners`/`fit`) verified 2026-12-16 on be97aa2; recheck if src/fit.rs has moved:
- Port equals comic-spec 3b6d115 (on origin/main) bit for bit: make.py regenerates the fixtures byte-equal, and a
  fuzz of 1,560 random grids (193k + 257k loops, focus boxes, tolerances, 88 smooth loops) through `kento curves
  --stages` against the Python with its two `**2` as products gave no difference. Method: exec the Python source
  into a `types.ModuleType` with `__file__` set, write blocks.pgm with a settings file whose blocks.width/height
  match, compare 2-corners and 3-cubics text.
- Mutation checks that survived every test: `boxed` with strict `<` (edge inclusion untested; the focus test's
  degenerate box touches no loop point, `on` is false); the smooth branch's tangent (`TANGENT + 1`), since no
  fixture loop has zero corners. Fixtures otherwise strong (1.4 MB of cubics).
- libm::acos differs from macOS Python's acos by 1 ulp for about 14% of lattice cosines; only the compare with 55
  degrees uses it, so it matters only for a turn at 55 to within an ulp. Python `hypot` equals sqrt(x*x+y*y) on
  8.2M sampled half-pixel pairs up to 16,384 px (nothing differs), though the committed test covers 2,000 px.
- Python's `x**2` is `pow` and differs from `x*x` on macOS; kento keeps `x*x`, make.py patches Python, and
  comic-spec's change is Stage 6. A focus box with x0 == x1 does hold points (edges are in), so "no point is ever
  in one" in settings.rs and the plan is true only for x0 > x1.
