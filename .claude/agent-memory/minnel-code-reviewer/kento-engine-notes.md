---
name: kento-engine-notes
description: engine-api plan Stages 1 and 2 reviews: settings::check at every lib.rs entry point, focus_checked frame guard regression, doc-staleness spots; dated 2026-12-20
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

Stage 2 review 2026-12-20 (80481b9..d706d06; Rgb/Grey accessors, `pub(crate)` narrowing, `focus_checked` bound):

- A guard added to a shared public helper changes what every caller accepts. `score::focus_checked` gained
  `within_size` on the frame, and `lib::mapped` (and `kento score` with no trace) passes the unbounded
  `settings.frame`, which only scales boxes there. Reproduced: frame [20000, 15000] scored on 80481b9, refused on
  HEAD. Method: `git archive <old> | tar -x` into the scratchpad, build with `CARGO_TARGET_DIR` set, run both.
  Fix is u128 counts in `focus_checked` (widths up to 2^32 make `margined` pass u64), not a frame bound; keep a
  no-area refusal if wanted. Frame has no bound in `settings::check` except `MOST_UNITS` when curves exist.
- The `entry` fuzz target and the `entry_points` table only reach `check`, `pixels` and `curves`; neither runs
  `mapped`, `traced*` or `score*`, so guards there are covered by unit tests alone.
- CHANGELOG bullets for this plan still list every struct and helper (see the one-short-line rule).

Stage 3 review 2026-12-20 (d8cfe2b..a795545; `Grids`, `curves_from`, `Trace`, `svg_json`/`drawn_json`):

- `Pixels::files()` re-encodes the public, mutable `pixels.grids` with `netpbm::pgm_of(.., self.last)`, whose doc says
  "a picture the crate made": a caller who swaps in a grid with a pixel over `last` (or a mask over 1) gets a debug
  panic or, in release, a PGM `read_pgm` refuses. `netpbm::pgm` (Result) is the checked form. A typed value that
  re-enters a byte writer must use the checked writer, or keep its fields private.
- `Trace` fields are private, so "always in schema form" holds: only `draw::read` (via `formed`) and the curve stage
  make one. The typed `drawn` skips `read` but path data is checked while drawing, so nothing is lost. `drawn`/`svg`
  typed forms are covered only by `tests/library.rs` (not by the `draw` fuzz target, which uses the `_json` forms).
- `curves_from` `given()` moves each grid out on first ask; `each_layer` asks for each name once, so a second ask
  would say "none was given". Check this if `each_layer` ever reads a grid twice.
- Long doc line in `src/svg.rs` module comment (167 columns) that rustfmt leaves; the CHANGELOG Breaking bullet lists
  six changes in one line (the short-line rule).

Stage 4 review 2026-12-21 (a795545..440f54f; doctests, examples, architecture table, README): `# Errors` docs on
`lib.rs` entry points and the architecture "What it checks after the settings" table omit `Error::Settings` from
`rectify::cropped` (region not inside the original), which `pixels`, `picture` (so `score*`, `survey*`,
`starter_inks`, `measure`), `mapped` and `trace` can return after `settings::check` passes. Confirmed by reading
`rectify::rectified`; `starter` uses default rectify so cannot. Docs-only commits; checks cited from the plan's
Deviations, not rerun.
