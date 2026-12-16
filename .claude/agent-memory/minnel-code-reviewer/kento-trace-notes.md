---
name: kento-trace-notes
description: Verified facts about kento's path data and layers (curve Stage 4), how to fuzz them against Python, the i128 bound, dated 2026-12-16
metadata:
  type: project
---

Verified 2026-12-16 on 843a4db; recheck if src/path.rs, `traced` or `document` in src/trace.rs, or `curves` in
src/lib.rs has moved. Earlier stages: [[kento-curves-notes]].

- Traces equal Python's `trace()` on 2,500 random settings and grids (line and spray tolerances of their own,
  `least` under `min_area / detail^2`, box edges on half pixels, decimals 0 to 4). Method: call `trace()` per layer,
  not `document`, which can't express those settings; build the JSON by hand. `tests/fixtures/curves/make.py`
  regenerates byte-equal in a copy of `tests/`.
- `least.min(min_area)` in `traced` is unobservable (a loop under `min_area` is under any larger `least`), so a
  surviving mutant there is no gap.
- Path data is `i128` since 843a4db, and the bound in path.rs's module doc was re-derived and holds: ends within
  2^53 units, control offsets about 2^69 to 2^70, products in `straight` (always with an end offset) under 2^124.
  `document` writes one `String` whose capacity estimate covers the header. See [[kento-memory-notes]].
