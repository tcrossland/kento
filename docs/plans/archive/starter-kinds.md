# Plan: starter settings by kind   (approved 2026-12-20)

**Status:** done (2026-12-20) — parked after Stage 1: the kinds made better starters only by making them larger;
Stages 2–4 cut, and the backlog item parked

## Goal

`kento init --kind <kind>` writes full starter settings from comic-spec's four kinds (`print`, `painting`,
`impasto`, `woodcut`): smoothing, line, colour space and tolerances, never inks. `--hues N` joins `--inks N`.
With no `--kind`, `init`, `trace` without settings and the browser page choose the kind from `kento measure` by
comic-spec's thresholds, and say which and whether the call was close.

The kind is an option of `init`, not a settings key, so the written file stays the whole record and a retuned
kind changes no existing settings: `version` stays 1.

Source: comic-spec `origin/main` at f4e0f8b, `scripts/trace_art.py`: `KINDS`, the `Artwork` defaults, `sizes`,
`pixel_settings`, `curve_settings`, `STEPS`, and `suggested` with its thresholds, measured at 600 px wide.

## Out of scope

- A `photograph` kind: it waits on a bench of photographs to tune it, and moves to its own Later item.
- A kind selector in the browser page.

## Decisions

- 2026-12-20 — The grid's scale (the kinds' own widths, or the starter's 300 px) is settled by Stage 1's trial,
  not chosen up front.
- 2026-12-20 — Only `print` writes a line, its fill the survey's darkest colour, which stays an ink as well.
  comic-spec gives a painting a line only when the picture has one, and `impasto` and `woodcut` none.
- 2026-12-20 — With no `--kind`, the kind is chosen by measure; today's single starter goes.

---

## Stage 1 — Trial: the grid's scale   [done]

Model: Opus 5.5 (a judgement on scores and bytes, and where to stop).

- [x] For each of the bench's 19 artworks at its comic-spec kind, the starter's 4 surveyed inks held fixed,
      settings three ways: today's starter; the kind at its own widths at comic-spec's medium coarseness, 1.4;
      the kind's relative sizes at the starter's 300 px grid. Trace, score, and record colour, bytes and time.
- [ ] Settle where `--hues` inks are laid: after the survey's inks, or by lightness. (Skipped: the item was parked
      first.)
- Acceptance: a scale chosen from the figures, or the figures brought back if neither beats today's starter or
  the two are within noise.

## Stage 2 — `init --kind` and `--hues`   [done]

Cut: the item was parked after Stage 1.

Model: Sonnet 5.5 (settled design once Stage 1 fixes the numbers; tests pin each value). Opus 5.5 if Stage 1
leaves the scale open.

- [ ] `src/starter.rs`: a `Kind` and each kind's relative sizes as integers; `text` writes `space`, `blocks` and
      `curves` from it, and `print` also `key`, `line` and `curves.line`.
- [ ] `src/lib.rs` `starter` takes the choice (inks, hues, kind); `src/main.rs` options and usage for `init`
      and for `trace` without settings, refused beside a settings file as `--inks` is.
- [ ] Tests: each kind's settings, `--hues`, the refusals.
- Acceptance: `cargo test`, clippy and fmt pass; no existing stage hash moves.

## Stage 3 — The kind chosen by measure   [done]

Cut: the item was parked after Stage 1.

Model: Opus 5.5 (changes existing output and the page; hashes to explain).

- [ ] comic-spec's `suggested` and its thresholds in `src/starter.rs`, measured at 600 px wide on the same
      rectified pixels; a close call when a deciding measure is within 15% of its threshold.
- [ ] `init` and `trace` say the kind on stderr; the page's starter takes the same default and shows the kind.
- [ ] Stage hashes re-blessed with `KENTO_BLESS=1`, each moved hash explained under Deviations.
- Acceptance: tests pass; `kento init` names the kind comic-spec suggests on a bench artwork of each kind; the
  page opens a picture with the measured kind's starter.

## Stage 4 — Docs   [done]

Cut: the item was parked after Stage 1.

Model: Sonnet 5.5 (follows the existing pages).

- [ ] README, `docs/architecture.md`, `CHANGELOG.md` Unreleased, backlog (this item out, a `photograph` kind in
      Later), the plan archived.
- Acceptance: the Definition of Done, the review pending until merge.

## Deviations

- 2026-12-20 — Stage 1 stopped at its acceptance: on the bench's 17 originals, with the starter's 4 inks fixed,
  the kinds at their own widths (medium coarseness) beat 0.6.0's starter on colour on all 17, by a median 0.51,
  but at 4.1 times its bytes; at the starter's 300 px grid they beat it by 0.34 at 5.4 times. Fitted to the
  starter's bytes they lose (at its grid, on 11 of 13 that fit, median +0.27; at their own widths only one fits).
  comic-spec tuned the kinds for its levels' budgets, not a starter's size. The scale goes back for a decision.
- 2026-12-20 — The kinds' byte-free parts on the starter's own grid gave nothing measurable: Oklab on the 12
  paintings and impasto, better at no more bytes on 7, median −0.006; a print's line, worse on all 4 at the
  starter's bytes (median +0.26 colour), at 1.42 times the bytes before fitting.
- 2026-12-20 — Parked rather than let a kind make a starter a medium-level trace: a starter is for a first look
  and for the browser page, and comic-spec sizes its own traces by level. Stages 2–4 cut.

## Corrections
