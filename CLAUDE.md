<!--
  CLAUDE.md — starter template.
  Drop in at the project root as `CLAUDE.md`, then fill the < > placeholders.

  KEEP THIS LEAN. This file loads on EVERY turn. If something applies to only part
  of the codebase, or only sometimes, it does NOT belong here:
    - conditional / path-specific rules  -> .claude/rules/
    - explanatory architecture           -> docs/architecture.md (linked below)
    - detailed specs and plans           -> docs/plans/
  A good ceiling is roughly one screen. If it grows past that, move things out.
-->

# kento

A command-line tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine. It
takes the tracing settings as JSON and the original image, and works in two stages: pixel work (the ink grid and
masks, which it can also write as raw bytes) and curve fitting (SVG path data). The pixel stage comes first;
curve fitting follows once that stage is byte-identical across platforms. Its first user is comic-spec's
`trace_art.py`.

## Invariants

- **Same bytes everywhere.** The same original and settings give byte-identical output on macOS aarch64 and on
  Linux aarch64 and x86_64. `tests/fixtures/stages.sha256` holds the hash of every stage; a change that moves
  one is deliberate, re-blessed with `KENTO_BLESS=1`, and each moved hash is explained in the plan's Deviations.
- **kento's own image operations.** Every pixel operation is code in this crate. Decoding is the one exception
  (zune-jpeg for JPEG, `image` for PNG): a test checks zune-jpeg gives the same pixels with its SIMD off, and the
  stage hashes check both decoders on each platform. No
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
  is refused. Bad input or settings are refused with an `Error` and a message during validation; an `assert!` left
  in the code guards only a condition validation has already ensured.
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
- Run: `cargo run --release -- pixels <settings.json> <original> -o <dir> --stages`

## Conventions

- British English, direct and terse, in comments, docs and CLI messages. Dates as ISO `YYYY-MM-DD`.
- <Code style: point at the formatter rather than restating its rules.>
- Commit style: Conventional Commits, imperative mood, one concern per commit.
- Changelog: Keep a Changelog with SemVer and ISO dates, `CHANGELOG.md` at the root.
- <Anything non-obvious about how the project is laid out.>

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
- **Review before merge.** Run the `minnel:code-reviewer` subagent (`code-reviewer` if you
  copied Appendix A instead of installing the plugin) once on the final branch diff before
  any merge to the main branch, not after every change. Re-run it only where its
  description says; check any other fix against its finding yourself, and new work after
  the last re-run against the Definition of Done. There is no second reviewer; this is it.
  Pass `model: sonnet` when you start it. Commit the reviewer's memory notes
  (`.claude/agent-memory/`) on the branch: in a worktree, uncommitted notes are lost when
  the worktree is removed.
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
- Subagents: `.claude/agents/` (`code-reviewer`, `test-writer`), or the plugin's
  `minnel:code-reviewer` and `minnel:test-writer`
- Skills (procedures and rituals): `.claude/skills/`, or the plugin's `/minnel:<name>`;
  older-format commands in `.claude/commands/`

<!--
  Maintenance: treat this file as a living spec. When a rule goes stale, delete it —
  a contradicted instruction is worse than a missing one.
-->
