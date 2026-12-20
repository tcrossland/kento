---
name: kento-starter-notes
description: kento init / settings-free trace / starter.rs review and re-run (2026-12-20): what was checked, memory at 150 MP, edge shapes, the lone .json path, the zero-frame check, lightest-first inks re-measured
metadata:
  type: project
---

Reviewed 2026-12-20 on 2eb657b (branch worktree-starter-settings, thorough). Re-check if `src/starter.rs`,
`starter`/`starter_inks` in src/lib.rs or the `trace` parser in src/main.rs have moved. See [[kento-survey-notes]].

- Checked and fine: `cargo test --locked` (267/24/26/6/12) passes on the committed tree, matching the plan's record.
  Starter on 12,000 x 12,500 PNGs (native, macOS): 8-bit RGB 0.60 GB, 16-bit RGBA 1.80 GB, for `init` and for
  settings-free `trace` alike (the starter's decode is freed before the trace decodes again). Edge shapes 16384x1,
  1x16384, 2x1, 1x2, 16384x2, 1601x1, 3x3 all give a valid frame and trace.
- The one-path `trace <x>` form takes any single path as the original, so `trace s.json -o t.json` (original
  forgotten) is now exit 1 "original: The image format could not be determined", not exit 2. Reported as Warning;
  fix is a `.json` check in the parser. Same hazard for `init s.json`.
- `starter_inks` calls `starter::survey_size(settings.frame)` before any size check: a hand-built `Settings` with
  frame[0] == 0 divides by zero in `scaled`. `settings::parse` refuses a zero frame, so only library users who build
  the struct reach it; the page and CLI go through parse.
- `kento init x -o x` overwrites the original (as other commands' `-o` would); not flagged.
- Page: a stale `starter` request that is refused after a newer open replaced `starting` falls through to
  `say(message, true)`; harmless. A crash of the worker leaves `starting` set but the `waiting` map re-posts it.
- Docs lag spots: CLAUDE.md's opening paragraph and Layout list do not name `init` or `starter`; CHANGELOG does not
  list `trace -o x.svg` now writing SVG (it wrote JSON before) under Changed.
- The stage hashes were blessed on macOS only; Linux x86_64/aarch64 agreement is proved by CI, not by the review.

Re-run 2026-12-20 on 2eb657b..011b659 (thorough): the three earlier findings are fixed and hold. `is_settings`
(`.json` in any case, in src/main.rs) makes a lone `trace s.json` / `init s.json` exit 2; the binary confirmed it, and
`.json` alone (no extension to Rust) and `x.json y.png` still fall through to exit 1 (fine). `starter_inks` now calls
`settings::within_size` first (also bounds the frame at MOST_SIDE, same as parse). Inks are the survey's order
(`survey.rs` sorts lightest first by luma, then bytes). Re-ran the old-vs-new order on the crop PNG and the wheat
field at 4 and 8 inks (`kento init`, reorder by pixel count, `kento score`): colour and structure lower (better) in all
four; accents worse by under 0.005 in three. `cargo test --locked` 268/24/26/6/12/1, fmt, clippy clean. No existing
hash line removed against main (only the init-* lines added). Open nit: plan Decisions sentence on accents is garbled;
CLAUDE.md Layout line now runs past the 120-column wrap; the Node stand-in's regex `/\.json$/i` differs from Rust's
`extension()` only for `.json` alone and a trailing slash.
