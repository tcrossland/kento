---
name: kento-measure-notes
description: kento measure (src/measure.rs, advisory plan Stage 5) as verified 2026-12-17 on ea43e60; IM re-check method, edge sizes, memory/time, Wasm least memory, surviving mutant
metadata:
  type: project
---

Verified 2026-12-17 on ea43e60 (claude/measures, first review); recheck if src/measure.rs has moved. See
[[kento-survey-notes]], [[kento-memory-notes]].

- Correct as far as checked: comic-spec's pipeline (scripts/trace_art.py `measured`, `gradient`) re-run with
  ImageMagick 7.1.2-38 on `kento rectify` PPM output (so the resize is not in the comparison) for 4 fixtures x 6 sizes
  (600x400, 97x61, 40x300, 5x5, 3x3, 1000x800): max difference 0.0021 (great-wave 40x300), grey and 3x3/5x5 exactly 0.
  Matches the plan's "within 0.005". Method: python (no `-I`), `magick -statistic median 9x9/3x3`, `-colorspace HCL`.
- Edge sizes 1x1, 2x2, 1xN, Nx1, 3x1, 16384x1, 16384x6103 all run, finite JSON; 16385x1 and 0x5 refused with a message.
- `spread` <= 1 by monotone rounding: total's running sum >= top's at every step (same terms added, fl is monotone).
- Max gradient is sqrt(2)*255 = 360.6, so edge and texture never pass 0.7071: docs saying "over its full scale of 510" /
  "each 0 to 1" are loose (comic-spec's divisor, not a true full scale). Caller's /code-review had this; confirmed.
- Measured: 10,000 x 10,000 noise JPEG (70 MB, ImageMagick `+noise Random`) 7.8 s, 2.275 GB native (rectify alone 1.87 GB,
  2.8 s); doc says 8.8 s, 2.27 GB. Wasm: same JSON bytes as native; least max-memory-size passes at 1,792 MiB, fails at
  1,728 (doc says 1,920, so the doc is 128 MiB high, safe side).
- `measure` applies the settings' rectify levels/saturation (it calls `picture`); comic-spec measures bare, so the caller
  must pass bare settings. Not stated in README or --help.
- Mutant surviving the unit tests: gradients taken on `key::grey(picture)` without `window::median3` (the ramp test
  says a median keeps a ramp). The stage hashes catch it (measure-* all move), so it is covered only by integration.
- Plan's EDGED = .072 proposal checked by hand against the table: consistent.
