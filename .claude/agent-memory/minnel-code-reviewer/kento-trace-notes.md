---
name: kento-trace-notes
description: Verified facts about kento's path data and layers (curve Stage 4), how to fuzz them against Python, test gaps and the unproven i64 bound, dated 2026-12-16
metadata:
  type: project
---

Verified 2026-12-16 on 5fc726e; recheck if src/path.rs, `traced` or `document` in src/trace.rs, or `curves` in
src/lib.rs has moved. Earlier stages: [[kento-curves-notes]].

- Traces equal Python's `trace()` on 2,500 random settings and grids (line and spray tolerances of their own,
  `least` under `min_area / detail^2`, box edges on half pixels, decimals 0 to 4). Method: call `trace()` per layer,
  not `document`, which can't express those settings; build the JSON by hand. `tests/fixtures/curves/make.py`
  regenerates byte-equal in a copy of `tests/`.
- `least.min(min_area)` in `traced` is unobservable (a loop under `min_area` is under any larger `least`), so a
  surviving mutant there is no gap. Gaps that are real: a given `least` under `min_area / detail^2`, and `straight`
  with both control points at one place on the chord.
- path.rs says `i64` holds a stray control point; not established. A control is within 4 chords of an end
  (`least_squares` in src/fit.rs), a chord at most the grid's diagonal, and frame x grid x 10^decimals at most 2^53,
  so |x units| <= 2^53 x (W + 4 sqrt(W^2 + H^2)) / W, about 2^69 at W = 1, H = 16,384. Whether the fitter makes
  such a point is open. Release builds have no overflow checks.
- `document` held the trace about four times over (930 MB for a 224 MB trace, 4,096 x 4,096 checkerboard,
  `min_area` 0); one `String` took it to 486 MB. See [[kento-memory-notes]].
