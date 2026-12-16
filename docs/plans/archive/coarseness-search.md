# Plan: the coarseness search   (approved 2026-12-16)

**Status:** done (2026-12-16)

## Goal

`kento curves <settings.json> <dir> -o <trace.json> --budget <bytes> [--finest <by>]` finds the finest trace of at
most `budget` bytes as comic-spec's `within` does, and writes the same trace and the same coarseness `by`. It
reads the grids and finds each layer's loops once, where comic-spec runs `kento curves` once a try and each run
finds every loop again: on `yomei-gate` that was 17.2 s of 22.7 s, fitting 1.5 s of it
([curve-fitting plan](curve-fitting.md), Stage 6).

Done means: the search writes the same trace bytes and the same `by` as comic-spec's Python `within`, checked
against fixtures made from comic-spec by `tests/fixtures/curves/make.py`; the loops kept between tries are
measured against the memory a grid at the limit allows; no stage hash moves; the Definition of Done is met.

## Out of scope

- comic-spec's side: `curve_settings` sending the sizes at coarseness 1 with `coarseness` and `speck`, `run_kento`
  reading standard output, and a new release pin.
- `kento trace --budget`, and `found_levels`' stepping of a found coarseness (`_up`).
- Stopping a try once it is over budget: a later layer could still be refused, and Python's search would then
  fail where kento's would go on.

## What `within` computes

- `lo, hi = finest, 8.0`. The try at `hi` first: over budget, the search is refused (the coarsest trace is N
  bytes). Then the try at `lo` (the entry's own settings when `lo` is 1): within budget, it returns `(text, lo)`.
- Seven times: `mid = sqrt(lo*hi)`; within budget, `best, by, hi = text, mid, mid`, else `lo = mid`. It returns
  `(best, by)`, and `by` is 8.0 if no `mid` fitted.
- A try at `by` is `coarser(art, by)`, coarseness `B = c0*by`, `c0` the entry's own. `sizes` makes each tolerance
  `r*B` and each area `(r*B)*B`, `r` its size at coarseness 1. The line's and the spray's least area in a focus
  is `max(min_area(B)/(d*d), finest*FOCUS_SPECK)` (`curve_settings`, `layers`).
- `len(text)` counts characters; kento's trace is ASCII (names are checked plain), so that is its bytes.

## Models

Suggested per stage; judgements, not from a measured run.

| Stage | Model | Why |
|---|---|---|
| 1 | Sonnet 5.5 | Settled design; equivalence tests check it. |
| 2 | Opus 5.5 | The cache must charge each try exactly as a lone run would: subtle, and easy to get wrong quietly. |
| 3 | Sonnet 5.5 | `make.py` has the pattern; Opus 5.5 if the regenerated fixtures differ. |
| 4 | Sonnet 5.5 | Measurement and prose; Opus 5.5 if the cache doesn't fit the memory. |

---

## Stage 1 — `coarseness` and `speck` in the settings   [done]

- [x] `curves.coarseness` (default 1) and `curves.line.speck` / `curves.spray.speck`, validated; `speck` refused
      beside `least` — files: `src/settings.rs`
- [x] Each tolerance used is `tolerance*coarseness`, each area `min_area*coarseness*coarseness`; the least in a
      focus `max(min_area(c)/(d*d), speck)` — files: `src/lib.rs`
- [x] Tests: a coarseness `c` traces as `tolerance r*c` and `min_area (r*c)*c` at coarseness 1; a `speck` as the
      `least` it works out to
- Acceptance: `cargo test` passes with `tests/fixtures/stages.sha256` and the curve fixtures unchanged.

## Stage 2 — The search in the library   [done]

- [x] Split `trace::traced` into finding a layer's loops (walk, area at a floor, midpoints, focus test, sharp
      corners) and fitting found loops; the plain run still streams a loop at a time and charges as now — files:
      `src/trace.rs`, `src/fit.rs`
- [x] `search`: `within`'s loop over the loops found once, each try charged to its own run's allowance; a new
      `Error::Budget` — files: `src/lib.rs`, `src/error.rs`
- [x] Tests: each try equals `curves` at its coarseness, bytes and refusals; the bisection's branches; the
      refusal over budget
- Acceptance: unit tests pass; the plain run's output and work counts unchanged.

## Stage 3 — Command line and comic-spec's fixtures   [done]

- [x] `--budget <bytes>`, `--finest <by>`, the `{"by":…}` line on standard output, `--stages` and `--work`
      refused beside `--budget` — files: `src/main.rs`
- [x] `make.py` also runs comic-spec's `within`, `coarser` and `sizes`, writing `budget-*.json` and their list:
      `png-line-spray`, `png-discs` and `jpeg-only`; the finest fitting, a bisection, a budget too small;
      `c0 = 1.4` and `finest = 0.25` among them — files: `tests/fixtures/curves/`
- [x] Regenerated against comic-spec's last commit with a Python fitter, every existing fixture byte-identical;
      the README pins the commit — files: `tests/fixtures/README.md`
- [x] `tests/curves.rs` runs each listed search and compares the trace and `by`
- Acceptance: the curve tests pass natively and with `KENTO_WASM` on a fresh `kento.wasm`.

## Stage 4 — Measure, document   [done]

- [x] Peak memory and time of a search on a 100-megapixel grid built to keep just under 2^24 points at the
      finest coarseness (many small patches; one long loop), against a plain run, natively and under `wasmtime`
- [x] Time on `yomei-gate`'s `high` grids: nine plain runs against one search (on *The Great Wave* instead; see
      Deviations)
- [x] `docs/architecture.md`, the usage, `CHANGELOG.md` (Unreleased), the backlog
- Acceptance: the Definition of Done; `/minnel:premerge` before merge.

## Deviations

- 2026-12-16, Stage 1 — Checks on the tree committed with this entry: `cargo build --release` passed;
  `cargo test` passed (182 unit, 10 binary, 12 curve, 2 schema, 9 stage), `stages.sha256` and the curve
  fixtures untouched; `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --check` clean. The `speck`
  test needed a focus over the whole crop and specks of 8 and 4 before the floor changed what is kept at 1.7.
- 2026-12-16, Stage 2 — The plain run keeps `trace::traced` as it was, streaming a loop at a time; the search
  uses `trace::found` and `trace::refitted`, which share its area test (`Tracing::sizes_up`) and the fit after the
  corners (`fit::fitted`). A loop the finest try holds but never keeps (a small patch out of every box) is kept
  as its area and point count alone; the others as their midpoints, focus test and sharp corners (`fit::Sharp`,
  indices as `u32`). `curves` and the search share how layers and grids are walked (`each_layer`) and how a
  layer is traced (`Frame::tracing`). Tests: each try equals a lone run at its coarseness, bytes and length, on
  the crop at coarsenesses 1 and 1.4 with a focus and specks; with each of the visits, points and path bytes one
  short of a lone run's, a try is refused with the lone run's message; the search equals `within` made of lone
  runs over six budgets, two of them met by halving; finding the loops is refused one point under what the
  finest try holds.
- 2026-12-16, Stage 2 — Checks on the tree committed with this entry: `cargo build --release` passed; `cargo test`
  passed (188 unit, 10 binary, 12 curve, 2 schema, 9 stage), `stages.sha256` untouched; `cargo clippy
  --all-targets -- -D warnings` clean natively and for `wasm32-wasip2`; `cargo fmt --check` clean.
- 2026-12-16, Stage 3 — comic-spec's `main` (8fa5ecc) no longer has a Python fitter: bbb6950 fits every trace
  with kento. The fixtures are made from its parent, e05e3a7, whose `within`, `coarser`, `sizes`, `Sizes`,
  `FOCUS_SPECK` and `FINER` are the same as on `main` (compared function by function with `ast`). That
  trace_art.py already squares by multiplying, in a form `make.py` didn't know, so `make.py` now rewrites a power
  only where it finds one. Regenerated from it, every existing fixture is byte-identical. The searches: 12, over
  `png-line-spray` (at 1.4 from 0.25, and at 1 from 1), `png-discs` (1 from 1) and `jpeg-only` (2 from 0.25), each
  with the finest trace's length, halfway, and one byte under the coarsest: four find the finest, four halve to a
  mean, four are refused. kento writes each trace and `by` as `within` does, natively and in Wasm.
- 2026-12-16, Stage 3 — Checks on the tree committed with this entry: `cargo build --release` passed; `cargo test`
  passed (188 unit, 11 binary, 13 curve, 2 schema, 9 stage); `cargo clippy --all-targets -- -D warnings` clean
  natively and for `wasm32-wasip2`; `cargo fmt --check` clean; the curve and stage tests with `KENTO_WASM` on the
  `kento.wasm` built from this tree passed (13 and 9).
- 2026-12-16, Stage 4 — Memory and time, on macOS aarch64 with the release build and wasmtime 51.0.1, are in
  `docs/architecture.md` under the work limits. The grids, 10,000 pixels a side at tolerance 1 and least area 1
  unless said: 4,194,172 single pixels (16,776,688 points, the most loops a run allows, so the most kept per
  point); 2,042,041 squares of 2 × 2 (16,336,328 points); and a Hilbert curve of order 11 at spacing 2 on a
  4,095-pixel grid, one loop of exactly 2^24 corners, at tolerance 0 (two tries) and 0.3 (nine tries). Each
  search wrote the bytes of a lone run at its `by`, natively and in Wasm. Many small loops cost the search about
  100 bytes a loop beyond their points: the single pixels need 512–576 MiB of Wasm linear memory against a lone
  run's 384–448 MiB. One long loop costs it nothing more: at tolerance 0.3 the search passes with 1.25 GiB of
  linear memory where a lone run fails. Natively the nine-try search reached 3,582 MB resident against a lone
  run's 887 MB, but a counting allocator wrapped round the binary measured its live heap at most 1,013 MB against
  1,006 MB, and 29 MB at the end: macOS's allocator keeps the pages each try's cubics freed. Nothing here comes
  near Wasm's 4 GiB.
- 2026-12-16, Stage 4 — Timed on *The Great Wave* (the vendored 1,200-pixel JPEG) in place of `yomei-gate`,
  whose original would have to be downloaded. comic-spec's `within` at `main` 8fa5ecc, with `$KENTO` set to the
  release binary, against `kento curves --budget` on the same grids: all nine calls gave the same trace and
  `by`. At each level's own budget, 0.20–0.22 s against 0.10–0.13 s; `high` from 0.25, 1.16 s against 0.38 s;
  each level at a third of its budget, a full bisection, 0.88–0.94 s against 0.12–0.18 s. A large artwork's
  saving will be measured once comic-spec calls the search.
- 2026-12-16, Stage 4 — The usage and `CHANGELOG.md` were written in Stage 3. The backlog keeps the item under
  Now until the plan closes. comic-spec's side (`curve_settings` sending sizes at coarseness 1 with `coarseness`
  and `speck`, `run_kento` reading `by` from standard output, a new release pin) is comic-spec's work, so it is
  not in kento's backlog.
- 2026-12-16, Stage 4 — Checks on the tree committed with this entry (its code is e98dfe8's; only docs changed):
  `cargo build --release` passed; `cargo test` passed (188 unit, 11 binary, 13 curve, 2 schema, 9 stage),
  `stages.sha256` and the curve fixtures untouched; `cargo clippy --all-targets -- -D warnings` clean natively
  and for `wasm32-wasip2`; `cargo fmt --check` clean; the curve and stage tests with `KENTO_WASM` on the
  `kento.wasm` built from this tree passed (13 and 9).
- 2026-12-16, Stage 4 — Pre-merge review, thorough, of 96f780e..f81bce0: `/code-review high` (inline, four nits),
  then `minnel:code-reviewer` (`sonnet`, `high`): 279 s, 99,649 tokens, 19 tool uses. No Critical. It re-ran the
  native checks, regenerated the fixtures from comic-spec e05e3a7 byte for byte, and compared 1,200 `--budget`
  runs with lone runs at their `by`. One Warning: the assert that each try is at least the finest rested on
  `lo * lo` not underflowing, which `--finest` didn't ensure below about 1.5e-154. Fixed: a search's finest is
  now from `FINEST`, 0.001, to 8. Suggestions fixed: the architecture's cost of many small loops (about 400 MB
  kept, 64–192 MiB more in Wasm once the grid is freed), the changelog lines cut to what changed, and
  `MOST_COARSENESS`'s doc saying a search reaches 8,000 times a size. Left as it is: a `--finest` out of range
  exits 1, refused by the library before any grid is read, where a bad `--budget` exits 2.
- 2026-12-16, Stage 4 — Checks on the tree committed with the fixes: `cargo build --release` passed; `cargo test`
  passed (188 unit, 11 binary, 13 curve, 2 schema, 9 stage), `stages.sha256` and the curve fixtures untouched;
  `cargo clippy --all-targets -- -D warnings` clean natively and for `wasm32-wasip2`; `cargo fmt --check` clean;
  the curve and stage tests with `KENTO_WASM` on the `kento.wasm` built from this tree passed (13 and 9).
- 2026-12-16, Stage 4 — Re-run on the fixes, standard, of f81bce0..69ccb53: `/code-review medium` (inline, two
  wrapping nits, fixed in 69ccb53), then `minnel:code-reviewer` (`sonnet`, `medium`): 56 s, 25,870 tokens, 3 tool
  uses. No Critical or Warning; it confirmed the `FINEST` bound and the rewrapping. Its note on the assert is
  marked fixed.
- 2026-12-16 — Merged in PR 22 as 0c2c170, after CI passed on Linux x86_64 and aarch64 and in Wasm. comic-spec
  doesn't call the search yet: its `curve_settings` must send base sizes with `coarseness` and `speck`, and
  `run_kento` must read `by` from standard output. That work is comic-spec's.

## Decisions

- 2026-12-16 — The settings stay version 1 and gain two optional fields. `curves.coarseness` (default 1) scales
  each tolerance by it and each area by it twice, in that order, as `sizes` does; `x*1.0` is exact, so settings
  without it mean what they did and no hash moves. `speck` on the line or the spray makes the least area in a
  focus `max(min_area(c)/(d*d), speck)`, comic-spec's floor; `least` stays an override, and the two are refused
  together. The alternative, a version 2 whose `least` is the floor, would have kento read two versions.
- 2026-12-16 — `by` goes to standard output as one JSON line, `{"by":…}`, after the trace is written. serde_json
  writes the shortest digits that read back as the same double, so Python's `json` reads `within`'s value.
- 2026-12-16 — Each try has a run's allowance and is charged as a lone run at its coarseness is: a try a lone run
  would refuse is refused by the same limit. The search makes at most nine tries, so its work is bounded by nine
  runs'.
- 2026-12-16 — What is kept between tries: each layer's loops that pass the area test at the finest coarseness a
  search can try, `c0*finest` (every try is at least that coarse, and each area threshold grows with the
  coarseness), each as its twice-area, its midpoints, whether it touches a focus box, and its sharp corners with
  the skeleton's visits, which no tolerance changes. Keeping them is charged against `MOST_POINTS` and the loop
  cap, refused as a lone run would be. Python's search fails there too, since its try at `finest` holds every
  kept point and every try walks every loop, though it may name another limit first; that order isn't
  reproduced. The best try is kept as layers and written once.

## Corrections
