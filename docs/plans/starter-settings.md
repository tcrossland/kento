# Plan: starter settings   (approved 2026-12-20)

**Status:** done — all four stages, reviewed; awaiting merge

## Context

The settings file is the first thing that stops a newcomer: every general tracer runs on a picture alone, and
kento needs JSON first. The browser page already makes starter settings when it opens a picture (`open()` and
`suggest()`/`takeInks()` in `web/page/main.js`), but in JavaScript, with the browser's size for the frame. This
moves that choice into the crate, so the page and the command line give the same settings, adds
`kento init <original> -o settings.json`, and lets `kento trace <original> -o out.svg` run without a file and
write SVG.

## Goal

`kento init` writes starter settings, the same bytes on every platform; `kento trace` runs on them with no
settings file, and writes SVG when `-o` ends in `.svg`; the page opens a picture through the same crate code.

## Out of scope

- A starter key, line or spray (the page adds those from its own controls, and keeps doing so).
- Changing what existing settings mean: `version` stays 1, and no stage hash moves.
- Reading only the header for the frame: the starter decodes the picture, which the survey needs anyway.

## The starter settings (as the page makes them today)

- `frame`: the decoded picture's size, its longest side at most `LONGEST` = 1600, the other side scaled and
  rounded half up, at least 1. In integers: `(2·side·1600 + longest) / (2·longest)`, so no float decides it.
- `inks`: `kento survey` of the picture (default `rectify`) at `min(400, frame w)` × the frame's shape
  (same integer rounding), `--colours N` (N from `--inks`, default 4, 2 to 256), as `#RRGGBB`, lightest first
  as the survey lists them (see Decisions: the page sorted them commonest first). Refused if fewer than 2
  colours are found.
- `names`: `paper`, `ink-1`, `ink-2`, …
- `blocks`: width `min(300, frame w)`, height by the frame's shape, `median` 3, `mode` 3.
- `curves`: `grid` 2, `tolerance` 1.3, `min_area` 12.
- Written as the page writes it: `JSON.stringify(settings, null, 2)` plus a newline, keys in the order
  `version, frame, inks, names, blocks, curves`. A small `Serialize` struct with integers where the page has
  integers (so `12`, not `12.0`), through `serde_json::to_string_pretty`, then read back through
  `settings::parse`, so what `init` writes always passes the checks `trace` makes.

Two behaviour changes on the page, both for the better: the frame comes from kento's decoded size, so an
EXIF-rotated JPEG no longer gets a frame of the wrong shape (kento ignores EXIF orientation, the browser applies
it); and a frame side that rounds at an exact half may differ by one pixel from the float version.

---

## Stage 1 — starter settings in the crate   [done]
Suggested model: Opus 5.5 — it sets the public API and the same-bytes arithmetic; move down only if the API is
fixed in review first. (Judgement, not a measured run.)
- [x] `src/starter.rs`: `LONGEST`, `frame(width, height)`, `inks(...)` (survey size, sort, names) and the
      `Starter` struct and its text — files: `src/starter.rs`, `src/lib.rs`
- [x] `kento::starter(original: &[u8], inks: u32) -> Result<String, Error>`: decodes once and surveys the
      decoded picture through the same path `survey()` takes (rectify, resize, `window::median3`,
      `survey::surveyed`), so it equals `kento survey` at that size; and `kento::starter_inks(original,
      &Settings, inks)` for the page's ink count control, on the settings' frame and `rectify`
- [x] Unit tests: frame rounding (exact halves, sides at and over 1600, 1 × N), the JSON form against a
      literal, refusal of a one-colour picture and of `inks` out of 2 to 256
- Acceptance: `cargo test`, clippy and fmt clean; stage hashes unchanged.

## Stage 2 — the command line   [done]
Suggested model: Sonnet 5.5 — the design is settled, and the parser tests and hashes check it; move up if the
parser's one-or-two-paths form for `trace` gets tangled.
- [x] `kento init <original> -o <settings.json> [--inks N]`: synopsis, `COMMANDS`, help, `Asked::Init`;
      the original read with `read_at_most(MOST_BYTES)` — files: `src/main.rs`
- [x] `kento trace [<settings.json>] <original> -o <out> [--inks N]`: one path is the original, run on
      `starter`'s settings (the original decoded twice: once for them, once to trace); `--inks` refused with a
      settings file; `-o` ending `.svg` (ASCII case ignored) writes `svg::svg` of the trace, in either form
- [x] Parser tests in `src/main.rs`; integration tests in `tests/stages.rs`: `init` output hashed into
      `tests/fixtures/stages.sha256` for a JPEG, a PNG and a grey original (new lines, none moved); `init`'s
      inks equal `kento survey --colours 4 --size 400xH` sorted; `trace <original>` equals `init` then
      `trace`; `-o x.svg` equals `kento svg` of the JSON trace; refusals (two colours not found, `--inks` with a
      settings file, three paths)
- Acceptance: as Stage 1, plus `KENTO_BLESS=1` adds lines only (diff of `stages.sha256` shows no `-` line).

## Stage 3 — the page and its crate   [done]
Suggested model: Sonnet 5.5 — settled bindings; the page's async open flow needs care, so check it in the
browser pane. Move up to Opus 5.5 if `open()` needs restructuring beyond swapping the source of the settings.
- [x] Bindings `starter(original, inks)` and `starter_inks(settings_text, original, inks)` — files:
      `web/src/lib.rs`
- [x] `web/page/worker.js`: `starter` and `inks` requests; `web/page/main.js`: `open()` asks for the starter
      settings (with the ink count control's value) in place of `measured()` + `framed()` + the literal
      settings; `suggest()`/`takeInks()` take the crate's inks and names; drop `LONGEST`, `framed`, `measured`
      if nothing else uses them
- [x] `web/test/kento.mjs`: `init`, settings-free `trace`, and `.svg` output, so `KENTO_WEB=… cargo test --test
      stages` holds the page's build to the same hashes
- Acceptance: the stage test through `KENTO_WEB` passes; the page opens the bundled examples and a dropped
  picture, and the settings it saves equal `kento init`'s for the same picture and ink count.

## Stage 4 — docs and review   [done]
Suggested model: Sonnet 5.5 for the docs (house voice applies); the reviewer keeps `model: sonnet`, per the
working agreement.
- [x] README: a first trace with no settings file; `docs/architecture.md`: "Starter settings"; CHANGELOG
      Unreleased (Added: `init`, settings-free `trace`, SVG by extension; Changed: the page's starter settings
      come from the crate, with the EXIF frame fix); the backlog item, moved to Now when the plan began
- [x] `/minnel:premerge` at thorough depth (`high`, `model: sonnet`): it touches the CLI surface, untrusted
      input and the same-bytes invariant
- Acceptance: the Definition of Done, each command's result recorded below with its commit.

---

## Deviations
- 2026-12-20, Stage 1 — `kento::starter` returns the settings' text, which `trace` parses; it checks its own text
  with `settings::parse` and `traceable` before it returns it.
- 2026-12-20, Stage 2 — `--inks` gets its own parse (`count_of`, shared with `--colours`, `--accents` and
  `--more`). The test of `init` refusing its count before it reads the original is CLI-only, so CI's run through
  the page's build skips it, as it skips the others of that kind (`.github/workflows/ci.yml`).
- 2026-12-20, Stage 2 — the stage hashes gained ten lines (`init-*/settings.json` and `init-*/trace.json`); none
  moved. No fixture is over 1,600 pixels a side, so the frame's scaling is held by `starter`'s unit tests.
- 2026-12-20, Stage 3 — the page sends the picture's bytes with its `starter` request and opens the picture only
  when the settings come back, so a picture kento refuses leaves the one open before it open, with kento's
  message under the open controls. The bindings are named `starter` and `starter_inks`; `init` might clash with
  wasm-bindgen's own `init`. `web/test/kento.mjs` makes a settings-free `trace` from `starter` then `trace`.

- 2026-12-20, Stage 4 — checks run on the tree committed as `2eb657b`, before it was committed:
  - `cargo build --locked --release`: built.
  - `cargo test --locked`: 267 unit, 24 binary, 26 curve, 6 schema and 12 stage tests passed.
  - `cargo clippy --locked --all-targets -- -D warnings`, and with `--target wasm32-wasip2`: clean.
  - `cargo fmt --check`, and for `web/`: clean; `cargo clippy` for `web/` on `wasm32-unknown-unknown`: clean.
  - `KENTO_WASM=… cargo test --locked --release --test stages --test curves`: 26 and 12 passed.
  - `KENTO_WEB=web/test/kento.mjs cargo test --locked --release --test stages --test curves` with CI's skips:
    14 and 8 passed.
  - `KENTO_BLESS=1` added ten lines to `tests/fixtures/stages.sha256` and removed none.
  - The page, built with `web/build.sh` and served locally: opening the wheat field gave the inks
    `kento init --inks 3` writes, the ink count control at 5 gave `kento init --inks 5`'s, a 20,000 × 10 JPEG was
    refused under the open controls with the wheat field left open, and the console logged no error.
- 2026-12-20, Stage 4 — pre-merge review of `a361669..2eb657b`, thorough (`high`, `model: sonnet`), after a
  `/code-review high` bug hunt over the same range. The reviewer took 4 min 43 s and 93,203 tokens; the bug hunt's
  were not reported. Outcome: no Critical; two Warnings (`kento trace` or `init` given a lone settings file
  decodes it as an original, exit 1, where it was a usage mistake; the CHANGELOG should list `-o x.svg` now writing SVG under Changed) and three Suggestions
  (`CLAUDE.md` names neither `init` nor `starter`; `starter_inks` should check a hand-built frame's size before
  scaling it; `if` in place of `match` on a bool in `trace`, and the README status names `kento trace` twice).
  The new stage hashes were blessed on macOS only; CI shows Linux.
- 2026-12-20, Stage 4 — after the review: the inks laid lightest first (`4dcf661`, see Decisions; the ten
  `init-*` hash lines moved, no other); a lone `.json` path given to `trace` or `init` refused as a usage mistake,
  exit 2 (`a98d007`); `starter_inks` refuses a frame without area with a settings error (`9363991`); the
  CHANGELOG lists SVG by ending under Changed, and `CLAUDE.md` and the README name `init` and the starter
  (`3180470`). Checks run on `3180470`:
  - `cargo build --locked --release`: built.
  - `cargo test --locked`: 268 unit, 24 binary, 26 curve, 6 schema, 12 stage and 1 doc test passed.
  - `cargo clippy --locked --all-targets -- -D warnings`, and with `--target wasm32-wasip2`: clean.
  - `cargo fmt --check`, and for `web/`: clean; `cargo clippy` for `web/` on `wasm32-unknown-unknown`: clean.
  - `KENTO_WASM=… cargo test --locked --release --test stages --test curves`: 26 and 12 passed.
  - `KENTO_WEB=web/test/kento.mjs cargo test --locked --release --test stages --test curves` with CI's skips:
    14 and 8 passed.
  The page's code is unchanged since the browser check; its inks come from the crate, whose order the
  `KENTO_WEB` run holds to the same hashes.
- 2026-12-20, Stage 4 — pre-merge re-run over `2eb657b..011b659`, thorough (`high`, `model: sonnet`), after a
  `/code-review high` bug hunt over the same range, which found nothing important. The reviewer took 4 min 44 s
  and 62,518 tokens. Outcome: no Critical, no Warning; three Suggestions, two taken (the accents wording in
  Decisions, and `CLAUDE.md`'s layout line re-wrapped) and one left (the Node stand-in's `.json` test is a regex
  where the command line reads the path's extension; they differ only for a bare `.json` or a trailing slash). It
  re-measured the ink order on two fixtures at 4 and 8 inks and found lightest first better on colour and
  structure in all four. This is the branch's one re-run; later changes are checked against the Definition of Done.
- 2026-12-20, Stage 4 — CI's unit tests under Wasmtime failed on PR 67:
  `a_starters_inks_are_refused_for_a_frame_without_area` read its fixture by a path relative to the working
  directory, which Wasmtime doesn't share. It now embeds the fixture with `include_bytes!`, as the test beside it
  does. The checks above ran the stage and curve
  tests under Wasmtime but not the unit tests; `CARGO_TARGET_WASM32_WASIP2_RUNNER="wasmtime run --dir $PWD::$PWD"
  cargo test --locked --target wasm32-wasip2 --lib --bins` now passes, 268 and 22.

## Decisions
- 2026-12-20 — `--inks N` (default 4, 2 to 256) on `init` and settings-free `trace` — because the page keeps the
  count a person asked for when they open another picture, and needs the crate to honour it.
- 2026-12-20 — the starter's JSON comes from its own small struct, not a `Serialize` on `Settings` — because
  only six keys are written, in the page's order, and `Settings` would write every default.

- 2026-12-20 — the starter's inks are laid lightest first, the survey's order, not commonest first as the page
  laid them — because each ink's layer covers every later ink, so the layers between two inks share their edge
  and anti-aliasing blends them in; commonest first can put a dark ink between two light ones and darken their
  edge. On the Great Wave, the wheat field and the PNG crop at 4 and 8 inks, lightest first scored better on
  colour and structure in all six (the Great Wave at 8 inks, colour 7.60 to 6.87); accents moved by under 0.01
  either way: better on the Great Wave, slightly worse on most others. The ten `init` hashes moved with it, and no other.

## Corrections
