---
name: kento-engine-notes
description: The library API (engine-api plan, Stages 1 to 4, PR 81): what the entry-point table and the entry fuzz target don't reach, the shared-guard lesson, why a Trace is always in form, the refusal only decoding finds; dated 2026-12-21
metadata:
  type: project
---

Reviewed 2026-12-20 and 2026-12-21 on cb535b7..440f54f (merged in PR 81). Every finding was fixed on the branch:
738a708, bce5ff2, e17d86e and f9222a7. Recheck if `settings::check` or the `entry_points` table in `src/lib.rs` tests has moved.

- Only `lib.rs` functions take `&Settings` among public items (`blocks::sorted` and `key::found` are in
  `pub(crate)` modules), so "every entry point" is complete. The table test reads `include_str!("lib.rs")` for
  line-start `pub fn`, so an indented or `pub(crate)` one is not seen.
- Entry points that delegate (survey, measure, score, trace, ...) reach another checked one, so removing their own
  direct `check` call leaves the table passing; `mapped` doesn't delegate.
- JSON cannot carry NaN or infinity (serde_json refuses), so `parse` never sees them; a caller-built `Settings` can. A
  new float field needs a test in `check` that is false for NaN, such as `contains`, not only `abs() > MOST`.
- A guard added to a shared public helper changes what every caller accepts. `score::focus_checked` once gained a bound
  on the frame, and `lib::mapped` passes `settings.frame` unbounded, so settings scored before were refused. Method:
  `git archive <old> | tar -x` into the scratchpad, build with its own `CARGO_TARGET_DIR`, run both.
- The `entry` fuzz target reaches only `check`, `pixels`, `curves` and `curves_from`; none runs `mapped`, `traced*` or
  `score*`, so guards there are covered by unit tests alone. The typed `drawn` and `svg` are covered by
  `tests/library.rs`, not by the `draw` target, which uses the `_json` forms.
- A typed value that re-enters a byte writer must use the checked writer (`netpbm::pgm`), or keep its fields private,
  as `Pixels` does for `files()`.
- `Trace` fields are private, so "always in schema form" holds: only `draw::read` (via `formed`) and the curve stage
  make one. The typed `drawn` skips `read`, but path data is checked while drawing, so nothing is lost.
- `from_grids` moves each grid out on first ask; `each_layer` asks for each name once, so a second ask would say "none
  was given". Check this if `each_layer` ever reads a grid twice.
- `rectify::cropped` refuses a region outside the original with `Error::Settings` after `settings::check` has passed, so
  a new function that rectifies an original names it under `# Errors` and joins the test
  `a_region_outside_the_original_is_refused_by_every_function_that_rectifies_one`.
