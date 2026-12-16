---
name: kento-search-notes
description: The coarseness search (kento curves --budget, lib `search`) as verified at f81bce0, how to fuzz it against lone runs, the assert on tiny --finest (fixed in b682825), dated 2026-12-16
metadata:
  type: project
---

Reviewed 2026-12-16, range 96f780e..f81bce0 (claude/cranky-khayyam-743e54). Recheck if `Kept` or `search_within` in
src/lib.rs, `found`/`refitted` in src/trace.rs or `outlined_at`/`sharp` in src/fit.rs has moved. See
[[kento-curves-notes]], [[kento-memory-notes]].

- Equivalence holds: 1,200 binary runs (3 fixture cases, random coarseness, tolerances, min_area, focus, least or
  speck, finest 0.01 to 8, five budgets) gave `--budget` output byte-equal to a lone `kento curves` at coarseness
  `c0*by`, and never over budget. Method: `pixels` once from the case's settings, rewrite `curves` per run.
- `tests/fixtures/curves/make.py` regenerates byte-equal in a copy of `tests/` with comic-spec e05e3a7's
  trace_art.py: `python3 -I -B make.py trace_art.py target/release/kento` from the copy's root.
- Monotonicity the search leans on (areas and `least` never fall as coarseness grows, so a loop left out at the
  floor is left out later; `corners` takes no tolerance) was re-derived and holds for `least`, `speck` and neither.
- The assert in `Kept::tried` (`coarseness >= floor`) rests on `sqrt(lo*lo) == lo`, false once `lo*lo` underflows
  (finest under about 1.5e-154, which `--finest` accepts). Unreachable in practice (a try at 1e-85 traces as the
  finest does, so `hi` never falls that far), but the comment says "at least" without that, and validation does
  not ensure it. Fixed in b682825: `Kept::find` refuses a finest outside `FINEST` (0.001) to 8, and the re-run
  confirmed it.
- Kept per loop: `Found` is 72 bytes (an enum, so `Held` costs the same) plus a middles allocation; at most
  2^24/4 = 4,194,304 loops, so about 100 to 150 B a loop. The doc's "about 100 bytes a loop ... 150 MiB more" does
  not multiply out (4.19M x 100 B = 400 MB); the lone run's grid and edges are what the search frees.
- Peak search memory, derived: kept points 2^24 x 8 B, plus `best` and `tried` path data (256 MiB each) and the
  final document copy, plus one loop's cubics: about 2 GiB, under Wasm's 4. Measured rows are the author's; not
  re-measured by the reviewer.
- Exit codes: a bad `--budget` exits 2 (parser), a bad `--finest` exits 1 (library, after the settings are read).
