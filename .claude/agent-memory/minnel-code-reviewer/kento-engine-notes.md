---
name: kento-engine-notes
description: engine-api plan Stage 1 review: settings::check at every lib.rs entry point, what check lets through, doc-staleness spots; dated 2026-12-20
metadata:
  type: project
---

Reviewed 2026-12-20 on cb535b7..cfd346d (branch claude/engine-api-settings-cb5f7f). Recheck if `settings::check` or
the `entry_points` table in `src/lib.rs` tests has moved.

- `settings::check(&Settings)` is the old `checked` body; `parse` calls it. JSON cannot carry NaN or infinity
  (serde_json refuses), so `parse` never sees them; a caller-built `Settings` can. Every float field is refused for
  NaN by a `contains`/`<=` test except `curves.focus.boxes` (only `abs() > MOST_REACH` and `>=`, both false for NaN)
  and `blocks.only[].boxes` (no check at all). NaN in a focus box is harmless: `score::regions` casts it to 0
  (`as i64` saturates), and `fit::boxed` compares false. `only` boxes are only compared in `blocks::kept_to_boxes`.
- The comment in `score::regions` ("boxes are within settings::MOST_REACH") is false for NaN until `check` refuses a
  non-finite coordinate.
- Only `lib.rs` functions take `&Settings` among public items (`blocks::sorted` and `key::found` are in
  `pub(crate)` modules), so "every entry point" is complete. The table test reads `include_str!("lib.rs")` for
  line-start `pub fn`, so an indented or `pub(crate)` one is not seen.
- Entry points that delegate (survey, measure, score, trace, ...) reach another checked one, so removing their own
  direct `check` call leaves the table passing; the author's bite check was on `mapped` only (it does not delegate).
- `starter_inks` lost its `within_size` frame check: a frame over MOST_SIDE is now `Error::Asked` from
  `picture_size`, or accepted when the survey's 400-wide size fits (as `parse` accepts it). `starter::scaled`
  cannot overflow or exceed `side` for any frame with area (worked through).
- Docs that still say only `settings::parse` checks: `docs/architecture.md` (the "Every command reads one settings
  file" paragraph, and "Settings are checked in full by `settings::parse`" under Errors and exit codes). The plan
  defers architecture to Stage 4.
- CHANGELOG entries for this plan run long and list every struct; the user's public-docs rule asks for one short line
  each, with no exhaustive lists.
