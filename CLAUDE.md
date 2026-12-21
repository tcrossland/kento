# kento

A command-line tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine. It
takes the tracing settings as JSON and the original image, and works in two stages: pixel work (`kento pixels`:
the ink grid and masks, written as netpbm files) and curve fitting (`kento curves`: SVG path data, as a trace whose
format `schema/trace.schema.json` defines). `kento trace` runs both in one process, and `kento init` writes
starter settings for an original, which `trace` uses when it is given none. Beside them it makes the
measures that guide a choice of settings (ADR 0003): `kento rectify` writes the rectified original at any size,
`kento draw` draws a trace, `kento svg` writes it as an SVG, `kento compare` shows where two traces differ,
`kento score` scores a trace against its original, `kento survey` suggests a first palette, and `kento measure`
measures what kind of picture an original is. Its first user is comic-spec's `trace_art.py`.

## Invariants

- **Same bytes everywhere.** The same original and settings give byte-identical output on macOS aarch64 and on
  Linux aarch64 and x86_64. `tests/fixtures/stages.sha256` holds the hash of every stage; a change that moves
  one is deliberate, re-blessed with `KENTO_BLESS=1`, and each moved hash is explained in the plan's Deviations.
- **kento's own image operations.** Every pixel operation is code in this crate, or for JPEG in kento-jpeg, a crate
  of kento's own under the same rules. PNG, which `image` decodes, is the one exception. A test holds kento-jpeg's
  pixels to zune-jpeg's, and the stage hashes check both decoders on each platform. No
  image-processing crate with platform-specific vector paths (`imageproc`, `fast_image_resize` and the like).
- **Integers per pixel, floats only where every platform agrees.** Per-pixel work is integer. Floats (resize
  weights, Oklab, the corners' map) use only what IEEE 754 defines exactly or correctly rounded (`+ − × ÷`, and
  `sqrt`, `abs`, `floor`, `round`, `round_ties_even` and `mul_add`, as `clippy.toml` lists) and `libm`, and each
  result is rounded to an integer, or only compared, before it touches a pixel. The curve fitter (`src/fit.rs`) is
  Python's arithmetic step for step, so it uses no `mul_add`, which Python never fuses, and squares with `x*x`;
  Python's `x**2` is the platform's `pow`, so comic-spec squares by multiplying too.
  Transcendental functions come from the `libm` crate, never `f64::sin` and kin; `clippy.toml` refuses them.
- **The original is untrusted.** A file over 512 MiB is refused, and `kento` reads no further. One over 16,384
  pixels a side or 150 megapixels is refused from its header, before its pixels are decoded, and a truncated file
  is refused. A run of the curve stage is refused once it would pass its work limits (`fit::MOST_VISITS` points
  visited, `MOST_POINTS` held or in one loop, `MOST_TRACE_BYTES` of path data and `MOST_STAGE_BYTES` of stage
  text), counted the same on every platform. A trace given to `kento draw`, `kento svg` or `kento compare` is as
  untrusted: a file over `draw::MOST_TRACE_FILE` is refused unread past it, its form must be the schema's, and a
  drawing is refused once it would pass `MOST_DRAW_STEPS`. `kento score` draws its trace the same way, and the
  line mask it is given with `--line` is read through `read_at_most` and `read_pgm`, its size checked before
  anything is drawn. A picture it is given with `--picture` is read as an original is, through `read_at_most` and
  `decode` and their limits, and refused if any pixel isn't opaque or unless it is the frame's size, before the
  original is read. Bad input or settings are refused with an `Error` and a message during validation; an
  `assert!` left in the code guards only a condition validation has already ensured. The settings are untrusted
  too: a file over `settings::MOST_SETTINGS_FILE` is refused unread past it.
- **A library caller is as untrusted as a file.** Each entry point in `src/lib.rs` that takes settings to work from
  calls `settings::check` first, and refuses bad input with an `Error`, never a panic. No public value a caller can
  change reaches a writer unchecked: keep its fields private, or use the writer that checks. Each `# Errors` section
  names every refusal, including those found only after decoding.
- **Strict settings.** Unknown keys are refused: every settings struct with named fields has
  `deny_unknown_fields`. Sizes are in pixels. A change that alters what existing settings mean raises `version`,
  and kento keeps reading the earlier version until its callers have moved to the new one.
- **Permissive dependencies.** kento is Apache-2.0: add no dependency under copyleft or non-commercial terms, and
  read each new one's licence from its own `Cargo.toml` or LICENSE.

Architecture (components, diagrams, rationale): see `docs/architecture.md`.
Reference it on demand — do not paste it here, and do not `@`-import it (that pulls
the whole document into every turn).

## Commands

- Build: `cargo build --release`
- Test: `cargo test` (after a change meant to alter output: `KENTO_BLESS=1 cargo test --test stages`, then look at what changed)
- Lint / format: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- Run: `cargo run --release -- trace <settings.json> <original> -o <trace.json>`, or a stage at a time:
  `pixels <settings.json> <original> -o <dir> --stages`, then `curves <settings.json> <dir> -o <trace.json>`

## Conventions

- British English, direct and terse, in comments, docs and CLI messages. Dates as ISO `YYYY-MM-DD`.
- Tracked files name no other tracer and don't allude to one, archived plans excepted; a picture made elsewhere is
  "a tracer's rendered output".
- Code style: `cargo fmt` and clippy decide it; `clippy.toml` lists the float methods allowed.
- Commit style: Conventional Commits, imperative mood, one concern per commit.
- Changelog: Keep a Changelog with SemVer and ISO dates, `CHANGELOG.md` at the root.
- Releases: tag `vX.Y.Z`, and title the GitHub release `kento X.Y.Z`
  (`gh release create vX.Y.Z --title "kento X.Y.Z"`).
- Layout: `src/lib.rs` runs the two stages, a module a step: `decode`, `rectify`, `resize`, `blocks` and `key`
  for the pixels, `loops`, `fit`, `path` and `trace` for the curves. `draw` reads and draws a trace and compares
  two, `svg` writes one as SVG, `score` scores it, `survey` surveys a palette, `starter` chooses starter settings,
  and `measure` measures a picture's kind. Integration tests are in `tests/`, their pictures and expected output
  in `tests/fixtures/`, and `examples/` holds example programs for the library. `web/` is the browser page's crate
  (ADR 0004), a workspace of its own as `fuzz/` is, and `web/page/` the page. `bench/` traces public-domain artworks
  with comic-spec's settings, to time kento and for the gallery, whose site is in `site/`.

## Active plan

The active plan is named under "Now (this plan)" in `docs/backlog.md`.

## Working agreement

These rules govern *how* we work, not what the code does. Global working rules
(worktree hygiene, verify-before-asserting) live in `~/.claude/CLAUDE.md` or
`~/.claude/rules/` and apply alongside these; neither scope automatically overrides the
other, so keep them consistent.

- **Plan before you leap.** If the approach isn't obvious — a structural refactor, or
  anything touching an invariant in `CLAUDE.md` — drop into plan mode and agree the
  approach before editing. This is cheap; use it freely, even for a one-file change.
- **Persist a plan only when it must outlive the session.** Write `docs/plans/<name>.md`
  when the work is multi-stage or won't finish before the context compacts or you stop —
  that is what the file is for. Otherwise do the thinking and skip the file.
- **One plan file, status folded in.** Each plan is a sequence of Stages worked through
  in order; status (current stage, ticked steps, deviations, decisions) lives in the
  same file. After a compaction or restart, resume from the active plan.
- **Review before merge.** Run `/minnel:premerge`, which starts the `minnel:code-reviewer`
  subagent, once on the final branch diff before any merge to the main branch, not after every
  change. Re-run it only where that skill says; check any other fix against its finding yourself,
  and new work after the last re-run against the Definition of Done. There is no second reviewer;
  this is it. Run the reviewer on Sonnet (`model: sonnet`). Commit the reviewer's memory notes
  (`.claude/agent-memory/`) on the branch: in a worktree, uncommitted notes are lost when the
  worktree is removed.
- **Reviewer: bounds are derived, not probed.** When a risk depends on a bound, derive the bound from the
  validated limits or report it as an open question. Don't search for an input that triggers it.
- **Verify, don't assume.** Run the commands in `CLAUDE.md` to confirm a change works,
  and check it against the Definition of Done, before reporting it done.

## Where to find more

- Architecture: `docs/architecture.md`
- Design decisions (ADRs): `docs/design/`
- Plans (with folded status): `docs/plans/`
- Backlog: `docs/backlog.md`
- Changelog (user-facing, curated): `CHANGELOG.md` (repo root)
- Conditional rules + Definition of Done: `.claude/rules/`
- Subagents: Minnel's `minnel:code-reviewer` and `minnel:test-writer`; the reviewer's notes are in
  `.claude/agent-memory/`
- Skills (procedures and rituals): Minnel's `/minnel:<name>`
