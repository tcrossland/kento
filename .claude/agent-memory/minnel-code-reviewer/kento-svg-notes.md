---
name: kento-svg-notes
description: kento svg and the draw reader split (read/walk/formed), reviewed 2026-12-17 on 4d7fcca (claude/svg): equivalence method, memory, mutation, doc-wrap nits
metadata:
  type: project
---

Verified 2026-12-17 on 4d7fcca; recheck if `read`, `walk`, `formed` in src/draw.rs or src/svg.rs have moved. See [[kento-draw-notes]], [[kento-fuzz-notes]].

- Safe from escaping because: the fill is checked `#` + 6 capitals before `Ink::try_from`, names are not written, and
  `walk` accepts only M c l h v z, digits, `.`, `-`, space (every loop turn consumes a byte, so it is linear in the
  file). Mutant "formed skips walk" is killed by two unit tests (`path_data_not_in_the_schemas_form_is_refused`,
  `nothing_that_needs_escaping_gets_through`).
- `relative` in `walk` (checked_add on i128) can't fail in practice: 256 MiB of path data times numbers under 2^77
  stays under 2^104. The "too far" error comes from `Canvas::scaled`. So the cubic's error order is unchanged.
- Equivalence method (old 4bb6f7e vs new, both built from `git archive` in the scratchpad): mutate the fixture
  traces' `d` (swap, delete, insert, extreme tokens, bad fills, sides) and compare `draw` (plain and `--mask`) exit,
  stderr and output hash: 1,400 runs, no difference; `svg` refused what `draw` refused as out of form, same words,
  and accepted only what `draw` accepted or refused for size, reach or steps. A 7.2M-layer file and a 256 MiB
  path both passed.
- `kento svg` memory at the limits: 256 MiB path data 1.08 GB, 1.3 s, measured while `svg` still
  built each layer with `format!` (an extra copy of `d`; it appends into one sized `String` since e246de4);
  7.28M empty layers 1.4 GB, 2.2 s. Under 4 GiB.
- Pre-existing, still true: `draw --mask a` accepts a trace whose layer b is out of form (`drawn_layer` walks only
  the named layer); plain `draw` and `svg` refuse it.
- Doc nits seen on 4d7fcca, fixed in e246de4: CLAUDE.md line 8 and the architecture fuzz bullet past the
  120-column wrap; the fixtures README's `trace-0.svg` paragraph inside the "Made with" bullet, with no command to
  remake the SVGs (it now has its own Made with and Command).
- The branch was split after review into 5c36841 (refactor: read/walk) and e246de4 (feat: svg); draw.rs in e246de4
  is byte-identical to the reviewed 4d7fcca.
