# Plan: a browser page for kento   (approved 2026-12-17)

**Status:** done (2026-12-17)

## Goal

A page in the browser where anyone can open an image, move kento's settings and watch three pictures change:
the rectified original (before), the drawn trace (after), and where they differ (diff). The trace can be pinned
and compared with the next. The page offers the SVG and the settings that made it. kento runs in the visitor's
browser, so their image never leaves their machine. It is served by GitHub Pages from this repository, and it
gives the bytes CI makes ([ADR 0004](../../design/0004-a-browser-page-runs-kento-through-wasm-bindgen.md)).

## Out of scope

- A server: everything runs in the browser.
- Settings the page doesn't show as controls (`rectify`, `key`, `line`, `spray`, `only`). They can still be
  pasted as JSON, but the page draws no control for them.
- comic-spec's move to `kento compare` for its `--diffs`: a line for comic-spec's backlog, not done here.
- A framework or a bundler for the page.

---

## Stage 0 — The plan and ADR 0004   [done]
Suggested model: Sonnet 5.5 (prose from settled decisions).
- [x] This plan, named under "Now (this plan)" in `docs/backlog.md` — files: `docs/plans/browser-page.md`,
  `docs/backlog.md`
- [x] ADR 0004, the engine, with its alternatives — files: `docs/design/0004-*.md`
- Acceptance: a light review finds nothing Critical.

## Stage 1 — Difference pictures: `kento score --diff` and `kento compare`   [done]
Suggested model: Opus 5.5. The diff's scale is a judgement, the command reads untrusted input, and its output is
held to an invariant.

Two comparisons, each kento's own bytes: a trace against its original, graded, and a trace against another
trace, exact.

- [x] `score::difference(reference, drawn) -> Grey`: each pixel's Lab distance, as `colour` measures it
  (`lab`, `squared` in `src/score.rs`), as `round(255 · min(1, d / D))`, white the most different. `D` is a
  constant, chosen by measuring the fixtures' traces so a typical trace uses the range, and recorded here. Floats
  only through `sqrt` and `+ − × ÷`, rounded once before they touch a pixel — files: `src/score.rs`
- [x] `kento score <settings> <original> <trace> --diff <picture.pgm>`, built on `lib::traced` and `lib::score`,
  its refusals checked before the original is read — files: `src/lib.rs`, `src/main.rs`
- [x] `draw::compare(a, b, size) -> (Rgb, u64)`, and `kento compare <a.json> <b.json> -o <picture.ppm> [--size
  WxH]`, which prints the pixels that differ and their share as a line of JSON. The picture is `a` faded toward
  white where the two are the same, marked where they differ, with comic-spec's `difference_pixels`
  (`scripts/trace_art.py:1952`) fade (0.7, rounded half to even as Python's `round` is) and mark (`#E0102F`).
  comic-spec draws at its frame times `DIFF_SCALE`, which it passes as `--size`. Frames that differ are refused
  without `--size`. Both traces are read as `draw` reads one, and `MOST_DRAW_STEPS` covers both drawings — files:
  `src/draw.rs`, `src/main.rs`
- [x] Tests:
  - the diff: the same pictures give 0, black against white gives 255;
  - compare: a trace against itself, and two traces differing in one layer;
  - compare against comic-spec's `difference_pixels` on the fixture traces, byte for byte;
  - stage hashes for the diffs and for one compared pair;
  - command-line refusals.
- [x] Docs: README, architecture ("Scoring a trace", "Drawing a trace"), CHANGELOG
- Acceptance: the Definition of Done. The stage hashes only gain the new outputs. A thorough review finds nothing
  Critical. If the two halves prove large, they go on two branches, the comparison of traces first.

## Stage 2 — The `web/` crate   [done]
Suggested model: Sonnet 5.5. The pattern (`fuzz/`, the stage hashes) is settled, and the hashes check it. Moves
up to Opus if the build's output differs from a stage hash.
- [x] A crate of its own, as `fuzz/` is, with `kento = { path = ".." }` and `wasm-bindgen` pinned exactly, at the
  version kento's lock already holds for a test dependency (0.2.130 today); its own workspace and `Cargo.lock`,
  held to kento's lock by CI's lock-agreement step; built for `wasm32-unknown-unknown` with `+simd128` and never
  relaxed SIMD — files: `web/`, `.cargo/config.toml`, `.github/workflows/ci.yml`
- [x] Bindings, thin over `src/lib.rs`, each taking bytes and the settings as JSON text. They cover:
  - `rectified`, as RGBA, and `drawn`, as RGBA;
  - `survey`;
  - `trace`, with the search when a budget is given;
  - `svg`;
  - `scores`, `diff` and `compare`.

  A refusal reaches JavaScript as its `--errors json` line.
- [x] A Node test that loads the `--target nodejs` build, runs the stage fixtures and compares each output with
  `tests/fixtures/stages.sha256`, run by a `web` job in CI with `wasm-bindgen-cli` at the version read from
  `web/Cargo.lock` — files: `web/test/stages.mjs`, `.github/workflows/ci.yml`
- Acceptance: the Node test passes on the same hashes as the native builds and `kento.wasm`. A standard review
  finds nothing Critical.

## Stage 3 — The page   [done]
Suggested model: Opus 5.5 (interaction and visual judgement).
- [x] Plain HTML, CSS and JavaScript modules, with kento in a Web Worker — files: `web/page/`
- [x] Check every number before it reaches a binding: wasm-bindgen wraps a JavaScript number into a `u32`
  modulo 2^32 (2^32 + 64 arrives as 64), and a `u64` takes only a BigInt
- [x] Open an image by picker or drop, or one of kento's fixture pictures
- [x] Open an image from a URL, fetched by the page itself with no server of kento's in between. Its bytes pass
  through kento's own decoder, as a file's do, under the same limits. A host that doesn't allow cross-origin reads
  (CORS) is refused with a message saying so, and suggests downloading the image and opening the file. GitHub
  Pages and `raw.githubusercontent.com` allow them (`Access-Control-Allow-Origin: *`, checked 2026-12-17)
- [x] Controls:
  - the number of inks, with `survey` suggesting a palette and each swatch editable;
  - detail (the blocks' size);
  - smoothing (median, mode);
  - coarseness (tolerance, least area);
  - optionally a size budget.

  Changes are debounced, and a newer trace supersedes one still running.
- [x] Panes:
  - before, after and diff;
  - a wipe between before and after;
  - the scores;
  - pin a trace and compare the current one with it (`compare`), with both traces' scores;
  - the stage pictures on request.
- [x] Take away the SVG, the settings JSON, and the `kento trace` command that makes the same trace
- [x] A frame cap, set from a measurement, so a trace takes seconds
- Acceptance: checked in the browser at desktop width and 375 px, in light and dark. The SVG and settings it
  offers make the same SVG through `kento trace`. A standard review finds nothing Critical.

## Stage 4 — Publish   [done]
Suggested model: Sonnet 5.5 (workflow and docs, checked once deployed).
- [x] A workflow that builds `web/` and the page and deploys to GitHub Pages, on each release and on demand,
  never on a pull request. The page names the kento version it was built from — files:
  `.github/workflows/page.yml`
- [x] Pages enabled for the repository with the source "GitHub Actions", a step in the repository's settings
  that the maintainer takes
- [x] README: a link near the top and a line in "Try it". CHANGELOG Added.
- [x] The backlog item goes, when the plan closes once the live page is checked
- Acceptance: the live page traces a fixture. A standard review of the workflow, which holds deploy permissions,
  finds nothing Critical.

---

## Deviations
- 2026-12-17 — Stage 1: `draw::compare` returns `Compared { picture, changed }` with a `line()` for the JSON,
  not a tuple, so the page and the command line write the same line. The score's half is
  `lib::score_and_difference`, beside `lib::score`, which is unchanged. `score::difference` saturates by a
  comparison, `d < D`, rather than `min`. The stage hashes gain eight `score-*/diff.pgm` and four
  `compare-png-discs/*`, and no hash moved.
- 2026-12-17 — Stage 1 checks, on the tree of 6611994: `cargo fmt --check`, `cargo clippy --all-targets -- -D
  warnings` (native and `--target wasm32-wasip2`) and `cargo build --release`: clean. `cargo test`: 315 passed
  (258 unit, 18 bins, 24 curves, 6 schema, 9 stages). `kento.wasm` under Wasmtime, `--test stages --test curves`:
  33 passed.
- 2026-12-17 — Stage 1 review. `/code-review high` on 849d58c..bd072d6: one important finding, `compare`'s
  memory, and two nits. `minnel:code-reviewer`, thorough, same range: 6 min 17 s, 106,834 tokens, no Critical,
  two Warnings (compare's memory unrecorded and the architecture's claim of a drawing's most now false; a
  misplaced doc comment) and four Suggestions, all but `share` for a hand-built zero-area `Compared` fixed in
  0daf2c1. The reviewer measured compare's worst case at 2.50 GB natively, 1.6 times one drawing, not twice; I
  measured it again (2.50 GB, and 2,304 MiB of Wasm memory against 1,536 MiB for one drawing), and the code
  stays as it is, the bound recorded in the architecture. Checks on the tree of 0daf2c1: fmt and clippy clean,
  `cargo test --release` 315 passed. Light re-run on bd072d6..c979b3f: 13 s, 22,514 tokens, nothing Critical or
  Warning; its one Suggestion, a wording, is taken.

- 2026-12-17 — Stage 2: the Node test is `web/test/kento.mjs`, a stand-in for the command line over the
  bindings, not a test of its own (`web/test/stages.mjs`). With `KENTO_WEB` naming it, the stage and curve tests
  start it in place of the binary, as `KENTO_WASM` starts `kento.wasm`, so the page's build meets every recorded
  hash and comic-spec's expected files with no case written twice. In the web job, 19 of the 33 run (7 stage, 12
  curve); the 14 skipped test the command line's own behaviour. The bindings are a command each and give the
  command line's bytes (PPM, PGM, JSON, SVG), not RGBA, so the hashes check them; Stage 3 turns a picture into
  RGBA for a canvas. Beside those the plan lists, there are `pixels`, `curves` (with `Grids`), `rectify` and
  `measure`, which the stand-in needs. No binding gives kento's version: the crate can't read it without a change
  to kento's own crate, so Stage 4 takes it from the lock. `--work` has none, as `std::time` has no clock on
  `wasm32-unknown-unknown`.
- 2026-12-17 — Stage 2 checks, before committing: `cargo fmt --check` and `cargo clippy --all-targets -- -D
  warnings` for kento, and `cargo fmt --check` and `cargo clippy --target wasm32-unknown-unknown -- -D warnings`
  for `web/`: clean. `cargo test --release`: 315 passed. `kento.wasm`, `--test stages --test curves`: 33 passed.
  The web job's command, `KENTO_WEB=web/test/kento.mjs cargo test --release --test stages --test curves` with
  its 14 skips: 19 passed, the stage hashes in 17 s. The workflow file parses as YAML.
- 2026-12-17 — Stage 2 review, 030f95a..7bf8bcb, thorough (a CI guard changed): `/code-review high` found no
  important issues; the reviewer (Sonnet, high effort, 4 min 53 s, 104,873 tokens) found no Critical or Warning,
  and five Suggestions. Taken: `score` refuses a line or a diff without a trace, as the command line does; the
  web job passes the wasm-bindgen version through `env`; the local one-liner reads that version from the lock.
  Moved to Stage 3: checking every number before it reaches a binding. Left: a check that `web/pkg/` is newer
  than the build, and pinning Node, which the job prints. No re-run: no Warning was fixed. After the fixes,
  `web/` fmt and clippy are clean, and the stage hashes pass through Node.

- 2026-12-17 — Stage 3: `web/build.sh` builds the page (the module with `wasm-bindgen --target web` into
  `web/page/pkg/`, and the examples copied from the fixtures into `web/page/examples/`), and CI's web job runs it
  and checks the scripts parse, so Stage 4's workflow can call it. The examples are the Great Wave with
  `jpeg-line-spray`'s settings and the discs with `png-discs`'s. A new picture's settings: its frame is its own size,
  the longest side at most 1,600; the inks are surveyed at 400 pixels wide, the most common first as the paper;
  the grid is 300 wide at most, at the frame's aspect; smoothing 3 and 3; tolerance 1.3, least area 12, grid 2, as
  the fixtures have. The smoothing sliders step through windows 0, 3, 5, 7 and 9. The stage pictures are the
  pixel stage's own files, a grid's inks shown as greys. The type is the system's (Geist if installed), so the
  page asks no other host for anything. Nothing is remembered between visits.
- 2026-12-17 — Stage 3 checks, in the browser pane against `python3 -m http.server -d web/page`: the Great Wave
  opens traced and scored in 0.4 s; pin, then a change, marks the changed pixels with both scores; a picture by
  address takes the new-picture path at 1,200 × 806 with surveyed inks; an unreachable address gets the CORS
  message; a refused budget shows kento's message and one over 10^9 is stopped before the binding; a newer run
  supersedes one going; the stages show. At 375 pixels nothing scrolls sideways, and the scores and settings follow
  the trace; light and dark both read. The page's settings and SVG against the native build: `kento trace` then
  `kento svg` with the same settings on `great-wave.jpg` give an SVG of the same SHA-256 (ba0da436…, 18,145 bytes).
- 2026-12-17 — Stage 3 review, b26a49c..105fb15, standard: `/code-review medium` on b26a49c..a67fe9b found three
  bugs, fixed in 105fb15 (a trapped request re-sent for ever, a pin pairing a trace with the last scores, a survey
  answering for the next picture). The reviewer (Sonnet, medium effort, 45 s, 46,086 tokens) found no Critical,
  two Warnings and three Suggestions. Fixed: a worker that can't start is no longer started for ever; a thrown
  string that isn't JSON is posted as a crash. Taken: a run with fewer than two inks says why; the architecture
  says the browser reads the picture for its size before kento's limits apply. Left: a note on surveyed inks
  overwriting a swatch edit made during the survey, which `open()` replacing the worker keeps to one picture.
- 2026-12-17 — Stage 3 re-run, 105fb15..fad775d, standard (Sonnet, medium effort, 16 s, 25,271 tokens): no
  Critical or Warning, both Warnings fixed as described, three Suggestions. Taken in the next commit: once the page
  gives up on a worker it runs nothing until a picture is opened, which resets the count and starts afresh. Left:
  counting a worker script that fails to load, which nothing restarts, so it doesn't loop. Checked after: the
  page loads and traces, and opening the discs traces them.

- 2026-12-17 — Stage 4: Pages was already on, with the source "GitHub Actions", and its `github-pages`
  environment let only `main` deploy. A release's run is on its tag, so the environment also needs tags `v*`, a
  rule in the repository's settings that the maintainer adds. Deploying by hand runs only from `main`. The
  workflow pins `actions/upload-pages-artifact` at v5.0.0 (2026-04-10) rather than v5.0.1, released the day it
  was written, and `actions/deploy-pages` at v5.0.1 (2026-09-01); both MIT, read from their own repositories.
  The page names its build from `Cargo.lock`'s version (no binding gives it, as Stage 2 records): a release's
  version, checked against its tag, or `main`'s version and commit. The backlog's line goes when the plan closes.
- 2026-12-17 — Stage 4 review, 75204bb..2ee01f0, thorough (deploy permissions): `/code-review high` found one
  important issue, the `v*` tag rule the `github-pages` environment needs before a release can deploy, a setting
  for the maintainer. The reviewer (Sonnet, high effort, 1 min 56 s, 55,148 tokens) rated it a Warning, with no
  Critical and three Suggestions. Taken: a run started by hand builds `github.sha`; the workflow says that every
  published release deploys, an older line's included, and that the deploy doesn't wait for `release.yml`. No
  re-run: the Warning is a setting, not a code fix. Still open: the tag rule, the first deploy by hand from `main`
  after merging, and the live page's check.
- 2026-12-17 — Stage 4, a fix found in use: a YouTube address seemed to do nothing. The page refused it, but the
  refusal went to the status line under the picture, which already showed the same message. Problems opening a
  picture now show under the address field, emptied first so a repeated message still shows, and a YouTube or
  Vimeo address is refused as a video's page. Checked in the browser pane: both messages show there, and a good
  open clears them.
- 2026-12-17 — Stage 4: a YouTube video's address now opens its thumbnail from `i.ytimg.com`, which sends
  `Access-Control-Allow-Origin: *` (read with curl): `maxresdefault.jpg`, 1,280 by 720, or `hqdefault.jpg` when a
  video has no full-size one. The id is read from `watch?v=`, `youtu.be/`, `/shorts/`, `/embed/`, `/live/` and
  `/v/` addresses, and must be 11 characters. A YouTube address naming no video, and a Vimeo one, are still refused
  as a video's page. Checked in the browser pane: the example video's still opened and traced.
- 2026-12-17 — Stage 4: an MP4's address (36 MB, with `Access-Control-Allow-Origin: *`) was fetched whole before
  it was refused, with "Fetching the picture…" and no progress meanwhile. A file is now refused from its first 12
  bytes unless they are a JPEG's or a PNG's, the message naming a video (MP4, QuickTime, WebM, AVI), WebP, GIF,
  AVIF or HEIC; a fetch shows the MiB it has so far. The same check runs on a file opened from the disc. Two
  messages given within 60 ms could show the older one, its timer firing last; a newer one now cancels it.
  Checked in the browser pane: the MP4 refused in about 0.1 s, and the Great Wave by its address still opened.
- 2026-12-17 — Stage 4, asked: could an article's address open its first picture? Not from a static page. The
  Guardian's article sends no `Access-Control-Allow-Origin`, so the browser won't let the page read it, and reading
  it through a proxy would send the address to a server, which the page promises not to do. The picture's own
  address works: `i.guim.co.uk` sends `Access-Control-Allow-Origin: *`, and `fetch` asks for `*/*`, so it is
  served as a JPEG, not the WebP a browser's own request gets. That one opened and traced at 1,200 by 1,200. The
  messages for an address the page can't read, and for one that answers with a web page, now say to copy the
  picture's own address.
- 2026-12-17 — Stage 4 re-run, 71f755d..9ce57f3, standard, for the page changes after the first review:
  `/code-review medium` found no important issues; the reviewer (Sonnet, 35 s, 33,314 tokens) found no Critical or
  Warning, and five Suggestions, left for a later change. Recorded in #45's description rather than here, so as
  not to start CI again before the merge. #45 merged as 9bdfe99.
- 2026-12-17 — Stage 4 accepted: the Page workflow, started by hand on `main` at 9bdfe99, built in 1 min 39 s and
  deployed in 10 s. The live page, https://tcrossland.github.io/kento/, traced the Great Wave in 0.4 s and the
  discs in 0.2 s, named its build "kento 0.3.0, main at 9bdfe99f715b", and opened and traced a YouTube video's
  still from that origin. The `v*` tag rule for the `github-pages` environment, which a release's deploy needs,
  is still the maintainer's to add.

## Decisions
- 2026-12-17 — The diff's white point, `score::DIFFERENCE_AT`, is 0.5 in Lab on `colour`'s scale: half of black
  from white. On the curve fixtures' 16 traces against their references, half the pixels are under 0.03, nine in
  ten under 0.2 and 99 in 100 under 0.56 (each case's 99th from 0.25 to 0.68), so the typical error shows dark
  to mid-grey and about one pixel in a hundred is white.
- 2026-12-17 — The page runs kento through a wasm-bindgen crate, held to the stage hashes — see ADR 0004.
- 2026-12-17 — GitHub Pages from this repository, deployed by CI — no server to run, and the page is public
  beside the code it shows.
- 2026-12-17 — The diff picture is kento's own (`score --diff`), not the page's — the same bytes everywhere, and
  of use on the command line and to comic-spec.
- 2026-12-17 — Comparing two traces (`kento compare`) is part of this plan, not a later item — pinning a trace
  and seeing what a change did is what the page most needs, and comic-spec's `--diffs` does the same in Python.

## Corrections
