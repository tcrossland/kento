# Plan: curve fitting   (approved 2026-12-16)

**Status:** done (2026-12-16)

## Goal

A `kento curves` command that turns the pixel stage's ink grid and masks into a trace: one closed outline per
patch and per hole, fitted with cubic Béziers and written as SVG path data, a layer per ink and per mask. It is
a port of the fitter in comic-spec's `scripts/trace_art.py` (`loops`, `corners`, `fit`, `outline`, `path_data`,
`trace`, `layers`, `document`). Given the same grids and sizes, kento's text is the same as Python's, character
for character, on each of comic-spec's 27 artworks at its four levels of detail, and the same bytes on every
platform. `kento trace` then runs both stages in one go.

## Out of scope

- **Lenses for thin strokes** (`strokes`, `lens`, `key_stroke`) and **graded layers** (`graded`, `grade`): no
  artwork entry sets either (checked 2026-12-16 against comic-spec's `main` at 15e0d66). Port each when an entry
  needs it. Without grades every trace is a version 1 file.
- **The search for a level's coarseness** (`within`, `found_levels`, the byte budgets) and the scoring: they stay
  in `trace_art.py`, which calls `kento curves` once per try with the sizes it wants.
- **Relative sizes.** comic-spec turns shares of the width into pixels (`sizes`) and passes those, as it does for
  the pixel stage.
- **A better fitter.** Any change to what is drawn waits until the port is proven and Python's fitter is gone:
  until then every difference from Python is a bug in the port.
- **Retracing and retuning the artworks with kento's pixels,** and tightening comic-spec's `--check`: comic-spec's
  work, and it can come before or after this plan. The fitter's proof needs only that both fitters get the same
  grids.

## The boundary

As sketched before Stage 1; what Stage 1 settled, and where it differs, is under Decisions:

```
kento curves <settings.json> <dir> -o <trace.json> [--stages <dir>]
kento trace  <settings.json> <original> -o <trace.json>
```

- `curves` reads `blocks.pgm`, and `line.pgm` and `spray.pgm` when the settings ask for them, from a directory
  `kento pixels` wrote. The grids are untrusted input like the original: a PGM that is cut short, isn't the size
  the settings give, or holds a value that is no ink is refused with an `Error`.
- It writes the trace comic-spec's renderer reads today: `{"width", "height", "layers": [{"name", "fill", "d"}]}`,
  compact, with a newline at the end. The paper is the frame's rectangle; each later ink's layer covers every
  ink after it; then the line and the spray.
- The settings stay version 1 with one schema for both commands. `curves` adds an optional section, and the inks
  gain names. Roughly:

  ```json
  "names": ["paper", "sky", "wave"],
  "curves": {"grid": 2, "decimals": 0, "tolerance": 1.95, "min_area": 12.0,
             "focus": {"boxes": [[640, 115, 795, 455]], "detail": 3},
             "line": {"fill": "#1B2A4A", "tolerance": 0.9, "min_area": 4.0, "least": 1.2},
             "spray": {"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2.0, "least": 0.6}}
  ```

  Tolerances and areas are in pixels of the grid they apply to, `focus.boxes` in the frame's units as `only`'s
  boxes are, and every value is checked before a grid is read.
- `--stages` writes what the fitter made on the way, as text, so two platforms or the two fitters can be compared
  at the first step where they part: each loop's corners, the indices of its sharp corners, and its cubics before
  rounding, each float as its 16 hexadecimal digits.

## Where the two fitters could part

The fitter is float arithmetic throughout, and the text is only the same if each decision along the way goes the
same way. These are the places to get right, and Stages 2 to 4 each carry a test for theirs.

| In Python | In kento | Why it matters |
|---|---|---|
| `dict` order in `loops`: the next loop starts at the first corner still held, `ends.pop()` takes the last edge added | corners kept in the order first met, each with its edges in the order added | the order of the subpaths in `d` |
| `max(..., key=)`, first of equals wins; `sorted(keep)` | the same tie rule, written out | which point is the far point, which corner is the worst |
| `math.hypot`, `math.dist` | `(x*x + y*y).sqrt()` | the inputs are differences of half-pixels, so the sum is exact and `sqrt` is correctly rounded; Stage 3 checks Python gives the same double |
| `math.degrees(math.acos(c)) > angle` | `libm::acos`, then the same multiplication | Python calls the platform's `acos`; a last-bit difference shows only if an angle falls on 55° |
| `x**2` | `x*x` | Python calls `pow`; equal unless a platform's `pow(x, 2)` is not exact |
| `round()`, halves to even, in `path_data`'s snap | `f64::round_ties_even`, never `round` | a coordinate that lands on a half |
| left-to-right evaluation, no fused multiply-add | the same order, and no `mul_add` in the fitter | every sum in `_least_squares` and `bezier` |
| JSON floats written by `json.dumps` | `serde_json` with its `float_roundtrip` feature | without it a parsed tolerance can be one unit in the last place off |
| `f"{v:.{decimals}f}"` in `_number` | integer arithmetic on the whole units | none expected: a check that the float never enters |

Rule when they can't be made to agree: kento's arithmetic is the definition, since it must be the one every
platform shares. The case is recorded under Deviations, and Python is changed to match in comic-spec before the
comparison in Stage 6 is run again.

## Models

Suggestions by judgement, not from measured runs. A reviewer keeps the model the working agreement gives it.

| Stage | Model | Why | What would move it |
|---|---|---|---|
| 1 | Fable 5.2 | design: the boundary, the settings, who owns the format | Opus 5.5 if the sketch above is accepted as it stands |
| 2 | Sonnet 5.5 | integer work with a slow reference to test against | Opus 5.5 if loop order proves hard to match |
| 3 | Opus 5.5 | settled design, many places to get subtly wrong | Fable 5.2 if a float difference from Python resists diagnosis |
| 4 | Sonnet 5.5 | integers and text; the expected output is known | — |
| 5 | Sonnet 5.5 | wiring, checked by hashes | — |
| 6 | Opus 5.5 | the Python side of the boundary, and tracking any artwork that differs to its cause | Sonnet 5.5 if all 108 match on the first run |
| 7 | Sonnet 5.5 | composition of two tested stages, and docs | — |

---

## Stage 1 — The boundary, the settings and the trace format   [done]
Suggested model: Fable 5.2.
- [x] Decide which repository owns the trace format and its JSON Schema: kento, as the writer, with the schema
      at `schema/trace.schema.json` and comic-spec testing its reader against a copy —
      files: `docs/design/0001-kento-owns-the-trace-format.md`
- [x] Settle the `curves` settings and the commands sketched above, and record the choices under Decisions:
      one settings file or two, where `tolerance/detail` and the focus's least area are worked out, what
      `--stages` writes
- [x] The settings parsed and checked: `names`, `curves` and its parts, unknown keys refused, every float finite
      and within stated bounds, `decimals` and `grid` bounded; `kento pixels` accepts and ignores the section —
      files: `src/settings.rs`
- [x] `serde_json`'s `float_roundtrip` feature on, with a test that floats as Python writes them (`1.95`,
      `0.30000000000000004`, `1e-06`) parse to the same doubles — files: `Cargo.toml`, `src/settings.rs`
- [x] Reading a binary PGM, with its refusals — files: `src/netpbm.rs`
- [x] `kento curves` parses its arguments, reads the settings and the grids, and writes a trace holding the
      paper's layer alone — files: `src/main.rs`, `src/lib.rs`
- Acceptance: the decisions are recorded; bad settings and bad grids are refused with messages, each with a test;
  no pixel-stage hash moves.

## Stage 2 — Loops   [done]
Suggested model: Sonnet 5.5.
- [x] `--stages <dir>` on `kento curves`, writing each layer's loops as text (left from Stage 1, see Deviations)
- [x] `loops`: the closed boundaries of the pixels at or above a level, as pixel corners, patches clockwise and
      holes anticlockwise, turning right where two patches meet at a corner, in Python's order — files:
      `src/loops.rs`
- [x] `area` in integers (twice the signed area, so nothing is halved) and the `min_area` test against it
- [x] `midpoints`, held as whole half-pixels until the fit needs floats
- [x] Unit tests carrying over the cases in comic-spec's `tests/test_trace.py` for `loops` and `area`, and one
      against a slow reference that walks each boundary separately
- [x] Expected loops for the fixtures' grids, made with comic-spec's Python at a commit named in
      `tests/fixtures/README.md` together with the command that made them
- [x] Measure the time and peak memory on the largest grid the settings allow (100 megapixels), and hold the
      edges in arrays indexed by corner, not a hash map, if the measure asks for it
- Acceptance: the loops of every fixture's `blocks.pgm`, `line.pgm` and `spray.pgm` match Python's, in order;
  the hashes are the same on every platform CI runs.

## Stage 3 — Corners and the fit   [done]
Suggested model: Opus 5.5.
- [x] Decide whether a focus box with its corners the wrong way round is refused (Python's `boxed` finds nothing
      in one), and measure the fit on a single loop of 133 million corners
- [x] `corners`: Douglas-Peucker from the first point and the point furthest from it, then the turns over 55°
      — files: `src/fit.rs`
- [x] `fit`: Schneider's least squares, four Newton steps when the error is within sixteen times the bound, the
      split at the worst point with one tangent shared there, and the fallback to control points a third of the
      chord along, on an explicit stack in Python's order
- [x] `outline`: loops of ten points or fewer as straight segments, a loop with no corner fitted as one run,
      and a run with a point in a focus box fitted `detail` times closer
- [x] `round_ties_even` added to the functions `CLAUDE.md`'s float invariant names; no `mul_add` in this module
- [x] A test over every pair of half-pixel differences up to 2,000 each way that Python's `math.hypot` and kento's
      `sqrt` of the sum give the same double; the Python half is run once and its result recorded under
      Deviations
- [x] `--stages` writes the corner indices and the cubics, floats as hexadecimal digits, and the fixtures'
      expected files come from Python as in Stage 2
- Acceptance: for every fixture, each cubic's eight floats equal Python's bit for bit, and the hashes are the
  same on every platform CI runs. A difference that can't be closed is handled by the rule above and recorded.

## Stage 4 — Path data and layers   [done]
Suggested model: Sonnet 5.5.
- [x] `path_data`: the snap to whole units with halves to even, relative segments from the last rounded end,
      `h`, `v` and `l` for a cubic that is exactly a line once rounded, a segment that goes nowhere left out,
      a command's letter written once for a run, and nothing for a subpath that never leaves its start —
      files: `src/path.rs`
- [x] `_number` and `_joined` in integers: no leading zero, no trailing zeros, a space only where no minus sign
      parts two numbers
- [x] `trace`: a subpath per loop kept, with the focus's smaller least area for a loop with a point in a box
- [x] `layers` and `document`: the paper, each ink covering the later ones, the line and the spray with their
      own sizes, written as compact JSON with a newline
- [x] Unit tests carrying over comic-spec's cases for `path_data`, `_number`, `_straight` and `trace`
- Acceptance: `kento curves` on every fixture writes the trace Python's `document` writes from the same grids
  and sizes, byte for byte, at `decimals` 0 and 1 and with and without a focus.

## Stage 5 — Stage hashes and CI   [done]
Suggested model: Sonnet 5.5.
- [x] Curve cases in `tests/stages.rs`: each runs `kento pixels` then `kento curves --stages`, and every file
      is hashed into `tests/fixtures/stages.sha256` — cases with a hole, patches meeting at a corner, a loop
      under ten points, a focus, a line and a spray, and both values of `decimals`
- [x] A test that each case's trace is the file Python made, kept beside the fixtures, so the hashes can't be
      blessed away from Python unnoticed
- [x] Refusals tested through the binary: a missing grid, a grid of the wrong size, a value that is no ink
- [x] A CI job for `wasm32-wasip2`: the unit tests under Wasmtime as cargo's runner, then `kento.wasm` run under
      `wasmtime` on every stage case and curve fixture, against the same `stages.sha256` and expected files. The
      tests that start `kento` with `Command` can't run inside Wasm, so a native step runs the binary. A NaN's bits
      are Wasm's one nondeterminism, so none may reach the output (backlog item)
- [x] `docs/architecture.md` gains the curve stage: its steps, its modules and how each stays the same
      everywhere; `README.md` and `CHANGELOG.md` (Unreleased) gain the command
- Acceptance: CI is green on Linux aarch64 and x86_64 and on `wasm32-wasip2` for the pull request, and on macOS
  aarch64 after the merge, all against one hash file.

## Stage 6 — Hook-up in comic-spec, and every artwork   [done]
Suggested model: Opus 5.5.
- [x] Before the hook-up, decide in an ADR how comic-spec runs kento: a native binary as a subprocess, `kento.wasm`
      under the `wasmtime` Python package (backlog item), or PyO3. Measure first: `kento.wasm` against native on
      the largest artwork, in time and in peak memory against wasm32's 4 GiB; and read the `wasmtime` package's
      licence from its own metadata
- [x] kento's first release, cut by the maintainer, with `kento.wasm` attached and its SHA-256 given, for comic-spec to
      pin ([ADR 0002](../../design/0002-comic-spec-runs-kento-wasm.md)). `.github/workflows/release.yml` builds,
      tests and attaches it when a release is published
- [x] In comic-spec, in its own session and worktree: `--curves kento` beside `--pixels`, with Python's fitter
      still the default. Both stages run `kento.wasm` in process through the `wasmtime` package (ADR 0002), with
      `$KENTO` naming a native build as the override; `--pixels kento` moves to it too. `trace_art.py` writes
      the `curves` settings from an entry (`sizes`, the focus, the layers' inks), points `kento curves` at the
      folder `kento pixels` wrote, and reads the trace back; it reads the grids into Python only for a step it
      still does itself (`--stages` pictures). An entry that sets `key_stroke` or `grade` is refused with it.
      `--levels`, `--bench` and `--tune` run `kento pixels` once and `kento curves` once per try, so Stage 7's
      `kento trace` serves single traces and doesn't replace the two calls
- [x] In comic-spec: with kento's pixels, `--check` passes a level only when the fresh trace is the committed
      text. `apart`'s `CLOSE` allows for another build of ImageMagick, which kento's pixels don't need
- [x] `within` and `found_levels` call kento once per try; measure a `--levels` run against Python's. If the
      tries' rereading of the grids dominates, the coarseness search in the backlog moves to Next
- [x] For each artwork, the longest loop and the time kento spends in `corners` and in `fit`: the work budget in
      the backlog is set from the largest count they need, and the faster Douglas-Peucker moves to Next if any
      artwork comes near the budget or spends most of its time in `corners` (see Decisions)
- [x] On the machine that made the committed traces, run `--check` over all 27 artworks with ImageMagick's
      pixels and kento's curves: each of the 108 traces must be the committed text. Then the same comparison with
      kento's pixels, Python's curves against kento's
- [x] Each artwork that differs is followed to the step where the two part, with `--stages`, and fixed in kento
      or settled by the rule above
- [x] Before the comparison: `_worst`, `_reparameterise`, `trace` and `layers` in `trace_art.py` square by
      multiplying (`x*x` for `x**2`), as kento does (Stage 3's Deviations), and `_number` works in integers
      (Stage 4's); the committed traces that moves are made again. `within` bisects with `math.sqrt(lo*hi)` for
      `(lo*hi)**.5`, the platform's `pow`, so `--levels` searches the same coarsenesses on every machine (its
      `structure` score, from ImageMagick and rsvg-convert, still varies; the coarseness an entry holds settles
      the committed traces)
- Acceptance: comic-spec's tests pass with either fitter; all 108 traces are identical between the two fitters,
  with both sources of pixels; the timings are recorded under Deviations.

## Stage 7 — One command, and Python's fitter retired   [done]
Suggested model: Sonnet 5.5.
- [x] `kento trace <settings.json> <original> -o <trace.json>`: both stages in one process, the grids never
      written — files: `src/main.rs`, `src/lib.rs`
- [x] A stage case that `kento trace` writes the bytes `pixels` then `curves` write
- [x] The trace's JSON Schema, `schema/trace.schema.json` (ADR 0001), with a test that every fixture's trace is valid
      against it
- [x] `README.md` says how to trace a picture end to end; `docs/architecture.md` and `CLAUDE.md`'s opening
      describe both stages as built
- [x] In comic-spec, in its own session: kento's fitter becomes the default and Python's fitter and its tests
      go, once the maintainer decides there
- Acceptance: one command takes an original and settings to a trace, with the same bytes on every platform; the
  Definition of Done holds; the backlog's first-release item is unblocked.

---

## Deviations
- 2026-12-16, Stage 1 — `--stages` is decided but not yet an option of `kento curves`: Stage 1 has nothing between
  the grids and the trace to write. Stage 2 adds it with the loops.
- 2026-12-16, Stage 1 — A missing float bound in the plan: "finite" needs no check of its own, since JSON has no
  text for a float that isn't, and `serde_json` refuses a number too large for one (`1e999`), which a test holds.
- 2026-12-16, Stage 1 — Definition of Done commands run on macOS aarch64 on the stage's tree before its commit:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and
  `cargo test --release` passed (121 unit tests, 8 of the command line, 7 of `kento curves` through the binary,
  9 stage cases). No stage hash moved, with `float_roundtrip` on.
  The code is committed as 6790a9c.
- 2026-12-16, Stage 1 — Pre-merge review of `526a3ec..6790a9c`, thorough (`/code-review high`, then
  `minnel:code-reviewer` on Sonnet at high effort): no Critical, no Warning. The reviewer ran the Definition of
  Done commands again on 6790a9c and all passed. Suggestions: the grids are held more than once (502 MB peak
  with three at 100 megapixels, the reviewer's measure), a missing grid is reported before missing `curves`,
  and small points of wording. The reviewer took 4 min 3 s and 90,925 tokens; the
  `/code-review` run ran in the session and gave no figures of its own.
- 2026-12-16, Stage 1 — After the review, four of its Suggestions: `curves` in the library is handed a function
  that gives a grid's bytes by name, in place of all three files at once, so the settings are refused before a
  grid is read and each grid is held once and dropped when checked; `read_pgm` takes its bytes and keeps them as
  the picture; the message for a wrong count of names; and ADR 0001 says the schema is still to come. The
  Definition of Done commands passed again on that tree (the same counts). Left for later stages: a `bool` for
  `--stages` in the argument parser (Stage 2 changes it), a test of the read cap through the binary, whether a
  reversed focus box is refused (before Stage 3), and the half-pixel headroom under 2^53 (Stage 2).
- 2026-12-16, Stage 2 — No array of corners in the order first met: the walk reads the pixels a second time, in the
  same order, and starts a loop wherever an edge's corner still holds one. It is the same order, since every corner
  met before has been emptied, and the edges then take one byte a corner.
- 2026-12-16, Stage 2 — The slow reference walks along the cracks between pixels, looking at the two ahead, and
  holds the loops as a set, each turned to one starting point, over 2,000 random pictures. It says nothing of the
  order, which the expected files hold.
- 2026-12-16, Stage 2 — The expected files cover seven cases, at least one for each fixture picture, and not every
  stage case's grids: those hold 900 × 604 masks whose loops are over 800 KB of text. Once, by hand, kento's loops
  were also compared with Python's on the grids of all the stage cases (43 layers) and on 1,500 random grids of 2 to
  5 inks up to 24 × 24: no difference.
- 2026-12-16, Stage 2 — Without `--stages`, `kento curves` doesn't find the loops yet: nothing would use them
  before the fit. `min_area`'s test (`loops::at_least`) is likewise unused until `trace` in Stage 4.
- 2026-12-16, Stage 2 — Half-pixels and `MOST_UNITS`: nothing doubles. A half-pixel is in the grid's pixels, at
  most 32,768, and halved it is no further than the grid's side, so a midpoint scaled to the trace's units stays
  within the frame times the grid times ten to the `decimals`, so within 2^53, as long as the fit halves (exact in
  `f64`) before it scales. A cubic's control points may fall outside the picture, past that bound at a frame near
  2^53 units; Stage 4 decides whether that needs more than the bound gives.
- 2026-12-16, Stage 2 — Time and peak memory through the release binary on macOS aarch64, one ink over a 16,384 ×
  6,103 grid (99,991,552 pixels). The loops alone, measured with the stage's text swapped for a count in a build
  that was not committed: 200 MB peak (the grid and a byte a corner) on these grids. A single long loop costs more,
  being held whole: the pre-merge reviewer's comb (the top row and every other column, one loop of 100,007,938
  corners) peaked at 1.10 GB, and at 2.0 GB with `--stages`, so Stage 3 measures a longer one. The longest found, by
  the review's re-run: one loop of 133,313,936 corners (the top row, a tooth every third column, a leaf of one pixel
  every other row on each side), 2.62 GB with `--stages`; its peak without was not measured. Times: a checkerboard
  4.3 s (49,995,776 loops, 199,983,104 corners), noise of one half 3.6 s, noise of 150 in 256 3.2 s, a full grid 1.1
  s. Arrays by corner are what is built, so no change was asked for. With `--stages` as committed the text
  dominates: checkerboard 11.5 s, 2.2 GB peak, a 2.0 GB file; noise 7.3 s, 1.2 GB, a 1.0 GB file. The text is held
  whole, as the pixel stage holds its pictures.
- 2026-12-16, Stage 2 — Definition of Done commands run on macOS aarch64 on b7d91eb's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (133 unit tests, 8 of the command line, 8 of `kento curves` through the binary, 9 stage cases). No stage
  hash moved. Linux is left to CI.
- 2026-12-16, Stage 2 — Pre-merge review of `689dd65..cefdf03`, thorough: `/code-review high`, run in the session
  with no figures of its own (four nits), then `minnel:code-reviewer` on Sonnet at high effort (4 min 52 s,
  102,442 tokens): no Critical, three Warnings, four Suggestions. Fixed: the fixtures' recipe named a comic-spec
  commit that was not yet on GitHub, so it now names 3b6d115, whose `loops` is the same, and `make.py` reads the
  grids itself, since that commit has no `read_pgm`; stale docs; a test's name; wording; and the memory figure
  above. Not fixed, a limit: `--stages` holds every layer's text until all are traced, so it grows with the number
  of inks (the reviewer's measure: 1.34 GB for 1,000 × 1,000 noise of 256 inks, 14 MB for 2; at 100 megapixels
  that would be on the order of 130 GB, not measured, and the process would abort rather than give an `Error`).
  Writing each file as it is made would cure the memory, not the disk.
- 2026-12-16, Stage 2 — After the review's fixes, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo build --release`, `cargo test` and `cargo test --release` passed on f4c5bb8's tree (the same counts), and
  `make.py` at 3b6d115 wrote the expected files unchanged.
- 2026-12-16, Stage 2 — Re-run on `cefdf03..027e25c`, thorough: `/code-review high` (one nit, the wrapping), then
  the reviewer on Sonnet at high effort (2 min 10 s, 63,341 tokens): no Critical, one Warning (the longest loop,
  above), three Suggestions. The Warning and the wording were fixed afterwards and checked against the findings,
  with no third run. Left: the plan's "Out of scope" names comic-spec's `main` at 15e0d66, a commit that was not yet
  on GitHub.
- 2026-12-16, Stage 3 — Python's `x**2` is not kento's `x*x` on macOS: CPython's `**` calls the platform's `pow`,
  and macOS's `pow(x, 2)` is not correctly rounded, where `x*x` is. On Python 3.15.3, macOS 27.2.1 aarch64, 2,578
  of 2,000,000 random doubles in ±50 squared differently, and one cubic of the fixtures differed by a unit in the
  last place (jpeg-line-spray's line, the 212th loop, its first control point's y). So Python's own fit can differ
  between macOS and Linux. By the rule above, kento keeps `x*x`; `make.py` writes Python's two squares as
  products before it runs the fitter, and Stage 6 makes the same change in comic-spec. With that change every
  corner and cubic of the seven cases is Python's, bit for bit; `hypot` needed nothing. Stage 4 should watch
  `min_area/detail**2` in `trace` the same way, when `detail` is not a whole number.
- 2026-12-16, Stage 3 — Python's half of the `hypot` test, run once on Python 3.15.3, macOS aarch64: the SHA-256
  of `math.hypot(a/2, b/2)` for `a` and `b` from 0 to 4,000, each as 8 bytes big end first, `a` the outer loop, is
  `4857f01b5fe9a73ee29d57bcc6c099333e8e4d0a1b84891e29762de449c211ae` (2.1 s). Signs are left out: CPython's
  `hypot` takes the sizes first. kento's test computes the same hash from its square roots in 2.9 s unoptimised.
- 2026-12-16, Stage 3 — The fixtures moved from `tests/fixtures/loops/` to `tests/fixtures/curves/`, since they
  now hold corners and cubics, which bring them to 1.8 MB. `jpeg-only` and `png-line-spray` gained a focus with
  `detail` 3, the second's boxes at sides that 140/600 doesn't scale exactly; a first choice of boxes reached no
  loop, so it was moved, and now changes three of the four layers' cubics.
- 2026-12-16, Stage 3 — The fit on one long loop, through the release binary on macOS aarch64, in a build not
  committed that fits without `--stages` and counts what it made. The grid is a comb built to the review's
  description, not its own grid, at 16,384 × 6,103: the top row, a tooth at every column `x` with `x mod 3 = 0`, and
  a leaf of one pixel to its right on even rows and to its left on odd rows, so the holes between leaves touch at
  corners and join the outside. One loop of 133,326,140 points, 16,387 corners and
  111,268 cubics took 931 s, 2.34 GB peak. Nearly all of it is the Douglas-Peucker in `corners` (a sample of the
  running process showed nothing else), which is quadratic here, since each split peels off about one tooth: the
  same comb 1,024, 2,048 and 4,096 wide took 4.1 s, 15.4 s and 59.2 s (150 MB, 297 MB and 590 MB peak). The fit's
  own splits have the same worst case. Python's `_simplify` is the same algorithm. A work budget that refuses such
  a grid is in the backlog, ahead of the first release.
- 2026-12-16, Stage 3 — Definition of Done commands run on macOS aarch64 on 7313c1f's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (144 unit tests, 8 of the command line, 8 of `kento curves` through the binary, 9 stage cases). No stage
  hash moved. 62e998c changes only the backlog. Linux is left to CI.
- 2026-12-16, Stage 3 — Pre-merge review of `1fe505c..be97aa2`, thorough: `/code-review high`, run in the session
  with no figures of its own (six nits), then `minnel:code-reviewer` on Sonnet at high effort (10 min 14 s, 113,748
  tokens): no Critical, four Warnings, seven Suggestions. It reran the checks above on be97aa2's tree
  (the same counts), regenerated the fixtures unchanged, and fuzzed 1,560 random grids (about 450,000 loops, 88
  with no corner, focus `detail` 1 to 16) against Python with its squares as products: every corner and cubic the
  same. Warnings: `boxed`'s edges and `outline`'s no-corner branch are unguarded by any test that fails on a change;
  `--stages` at the limit takes about 4.5 GB, not 2.34 (34 bytes a corner measured on a 4,096-wide comb,
  extrapolated); and the reason given for refusing a box with no area is wrong for `x0 == x1`, whose edges hold
  points. Linux awaits CI.
- 2026-12-16, Stage 3 — After the review: `boxed`'s edges are tested with boxes that hold one loop point on an edge
  or a corner and boxes that stop short of it, and the test fails if the edges are made strict; a new case,
  `png-discs`, holds three loops with no corner, compared with Python, and fails if the smooth run's tangent is off
  by one; the refusal's reason is corrected (the commit that added it gives the wrong one); `Box` is `FocusBox`;
  the doc on `hypot`, `x**2` and `acos` says what was tested. `--stages` memory, through the release binary on the
  4,096-wide comb (33,334,588 corners): 1.22 GB peak as reviewed, 913 MB once each loop's text is written in place
  and its corners dropped before its fit, about 27 bytes a corner, so about 3.7 GB at 133 million (extrapolated, not
  run). The work budget in the backlog is to bound memory as well as time.
- 2026-12-16, Stage 3 — Definition of Done commands run on macOS aarch64 on 5045904's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (145 unit tests, 8 of the command line, 8 of `kento curves` through the binary, 9 stage cases). No stage
  hash moved.
- 2026-12-16, Stage 3 — Re-run on `f43e57b..5e063aa`, standard: `/code-review medium` (one nit, the record above,
  fixed in 5e063aa), then the reviewer on Sonnet at medium effort (20 s, 36,062 tokens): no Critical, no Warning. It
  ran `cargo test --release`, clippy and fmt again (the same counts) and confirmed each earlier finding fixed. One
  Suggestion, left: the `pow` claim is untested in the repository, though the count behind it is recorded above. No
  further run is due; later work is checked against the Definition of Done. Linux awaits CI.
- 2026-12-16, Stage 3 — CI on 9f1cb3b (run 49802438620): `test` passed on ubuntu-26.04 x86_64 and
  ubuntu-26.04-arm aarch64, so the fixtures' corners and cubics and the stage hashes are the same on Linux as on
  macOS. Merged as #9 (b04cf8c); the stage is done.
- 2026-12-16, Stage 4 — `trace` is `trace::traced` in `src/trace.rs`, and `layers` is the body of `curves` in
  `src/lib.rs`, which already asked for the grids one at a time. Without `--stages`, a loop the trace leaves out is
  not fitted, as in Python; with it, every loop is fitted, as decided in Stage 3.
- 2026-12-16, Stage 4 — The bound of 2^53 units a side is kept as it is, which Stage 2 left open, and path data is
  held in `i128`. The bound holds a cubic's ends, but a control point is within four chords of an end, a chord at
  most the grid's diagonal, and units are scaled by the frame over the grid's own width: up to about 2^69 units on a
  grid 1 pixel wide and 16,384 tall, past `i64`. Whether the fitter can make such a point is not known.
- 2026-12-16, Stage 4 — Python's `_number` divides by 10^`decimals` into a float before it formats, and past 2^52
  units that can move the last decimal place: 11 of 400 traces made at the widest frames the settings allow differed
  from kento's there, and none with an integer `_number` handed to Python. By the rule above, kento's integers are
  the definition. No artwork comes near: it takes a frame times the grid times 10^`decimals` of the order of 10^15.
- 2026-12-16, Stage 4 — The expected traces are made through Python's own `document`, with its `sizes` replaced to
  hand it pixels. Two things kento's settings allow and Python's cannot say: a line and a spray with tolerances of
  their own, and a `least` under `min_area / detail²`. The fixtures use neither, `make.py` refuses them, and unit
  tests cover the second. `make.py` also writes the two `detail**2` as products.
- 2026-12-16, Stage 4 — 32 traces sit beside the cases (four each, about 500 KB), with `curves/focus.json` lending
  a focus to the cases without one, and `png-line-spray`'s line given a `least`. Every trace matched the first time,
  and the loops, corners and cubics did not move. `tests/curves.rs` compares them, which does part of Stage 5's
  second item. Once, by hand and with a script not committed, kento's traces were also compared with Python's on
  3,000 random grids up to 69 × 69, with random frames, `decimals` 0 to 4, focuses and least areas: 35 MB of
  traces, no difference.
- 2026-12-16, Stage 4 — Definition of Done commands run on macOS aarch64 on 270d823: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (163 unit tests, 8 of the command line, 9 of `kento curves` through the binary, 9 stage cases). No stage
  hash moved. Linux is left to CI.
- 2026-12-16, Stage 4 — Pre-merge review of `b04cf8c..5fc726e`, thorough: `/code-review high`, run in the session
  with no figures of its own (three nits), then `minnel:code-reviewer` on Sonnet at high effort (11 min 41 s,
  146,797 tokens): no Critical, three Warnings, three Suggestions. The Warnings were a `least` under
  `min_area / detail²` that no test covered, a stale sentence in the README, and path data's `i64`, not shown to
  hold (above). The Suggestions: `document` held the trace about four times over, a case of `straight` no test
  covered, and two changelog entries that were one. All six are fixed in 843a4db.
- 2026-12-16, Stage 4 — Definition of Done commands run on macOS aarch64 on 843a4db's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (164 unit tests, 8 of the command line, 9 of `kento curves` through the binary, 9 stage cases). No stage
  hash moved.
- 2026-12-16, Stage 4 — Re-run on `5fc726e..5301e85`, standard: `/code-review medium`, run in the session with no
  figures of its own (no findings), then `minnel:code-reviewer` on Sonnet at medium effort (43 s, 53,404 tokens): no
  Critical, no Warning, two Suggestions. It derived the `i128` bound from the limits and cited the checks above. One
  Suggestion, the README still saying kento will write a trace, is fixed in its own words; the other, the same in
  `CLAUDE.md`, is left for Stage 7, which rewrites that opening. No further run is due. Linux awaits CI.
- 2026-12-16, Stage 4 — CI on 1c5052f (run 49808632334): `test` passed on ubuntu-26.04 x86_64 and
  ubuntu-26.04-arm aarch64, so the traces and the stage hashes are the same on Linux as on macOS. Merged as #10
  (e301a08); the stage is done.

- 2026-12-16, Stage 5 — The curve cases among the stage hashes are the cases in `tests/fixtures/curves`, each at 0
  and 1 decimals, `--stages` on the first: 88 hashes added, none moved. Between them they hold every kind the stage
  names; counted on their Python loops: holes in seven of the eight (png-line-spray has none), loops touching at a
  corner in seven (png-discs has none), loops of ten points or fewer in seven, a focus in two, and a line and a
  spray in two. Their stage files and traces are compared with Python's in the stage test, blessing or not: with a
  space added to one Python trace, `KENTO_BLESS=1` fails on it. The loops-and-cubics comparison in
  `tests/curves.rs` moved into the stage test, which makes the same one.
- 2026-12-16, Stage 5 — The refusals through the binary (a missing grid, a grid of the wrong size, a value that is
  no ink) have been in `tests/curves.rs` since Stage 1 (6790a9c); nothing was added. `README.md` and `CHANGELOG.md`
  have had the command since Stages 1 and 4; the Wasm job is CI, not a change a user sees, so the changelog gains
  nothing.
- 2026-12-16, Stage 5 — The Wasm job pins Wasmtime 51.0.1, the newest stable release: GitHub's `releases/latest`
  named 48.0.11, a backported patch published minutes after it. Tried on macOS aarch64 with Rust 1.100.0 and
  Wasmtime 51.0.1 from Homebrew on f4d28f4's tree, as the job runs it: the unit tests in Wasm, 164 and 6 of the
  binary's (its two `cfg(unix)` tests aren't built for WASI), 29 s with the build; then the stage and curve tests
  starting `kento.wasm`, 9 and 8, so every stage hash and every Python file matched. With `KENTO_WASM` naming a
  missing file, 8 of the 9 stage tests fail, so the run does use the module. WASI 0.2 imposes two limits, which the
  tests allow for and `docs/architecture.md` states: every failure exits 1 (WASI 0.2 carries only success or
  failure, and `-S cli-exit-with-code` changes nothing), and a path that isn't UTF-8 is refused by Wasmtime before
  kento starts.
- 2026-12-16, Stage 5 — Definition of Done commands run on macOS aarch64 on f4d28f4's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` and `cargo test --release`
  passed (164 unit tests, 8 of the binary, 8 of `kento curves`, 9 stage tests). No earlier stage hash moved.
  Linux and the Wasm job await CI, and macOS the merge.
- 2026-12-16, Stage 5 — Pre-merge review of `e301a08..9ad477a`, thorough: `/code-review high` (three findings,
  no figures of its own), then `minnel:code-reviewer` on Sonnet at high effort (5 min 42 s, 103,925 tokens): no
  Critical, two Warnings, five Suggestions. It reran fmt, clippy and the stage and curve tests on 9ad477a, ran the
  Wasm job's steps locally (a logging `wasmtime` shim saw 51 calls), checked that the 76 blessed hashes of Python
  files equal those files' hashes, and confirmed the no-NaN reasoning. Warnings: the stage test no longer checks
  that kento writes the same set of stage files as Python, so a bless can drop one unnoticed (reproduced); and the
  Wasm job hasn't run in Actions yet. Suggestions: under Wasm, test that a non-UTF-8 path is refused rather than
  skip; clippy for `wasm32-wasip2`; Wasmtime's download has no checksum pin; a `debug_assert!` that the cubics
  written are finite; the shared `scratch` helper.
- 2026-12-16, Stage 5 — After the review (83d8675, 4799dcb): the curve cases' stage file names must equal the `.txt`
  files in the case's Python folder, blessing or not (with a stray `3-cubics-3-line.txt` added to `png-discs`,
  `KENTO_BLESS=1` fails on it); under Wasm the non-UTF-8 path test checks that Wasmtime refuses the path, exit 1 and
  nothing written; the Wasm job lints for `wasm32-wasip2`; and Wasmtime is fetched from its release and checked
  against the SHA-256 GitHub records for the asset, in place of the setup action (the step run here with `shasum`
  standing in for `sha256sum` unpacks the Linux binary, and a wrong hash fails it; Wasmtime's own LICENSE in the
  tarball is Apache 2.0). Left: the `debug_assert!` on finite cubics and the shared `scratch`. The Warning that the
  Wasm job hasn't run in Actions closes with the pull request's CI.
- 2026-12-16, Stage 5 — Definition of Done commands run on macOS aarch64 on 4799dcb's tree: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` (and for `wasm32-wasip2`), `cargo build --release`, `cargo test` and
  `cargo test --release` passed (164, 8, 8, 9); the Wasm job's tests passed too (164 and 6 in Wasm, then 8 and 9
  starting `kento.wasm`). No stage hash moved.
- 2026-12-16, Stage 5 — Re-run on `2c903da..01acbdc`, standard: `/code-review medium` (one nit, no figures of its
  own), then `minnel:code-reviewer` on Sonnet at medium effort (30 s, 23,404 tokens): no Critical, no Warning. It
  confirmed each fix, the Wasmtime hash against GitHub's digest, and the stage tests (9 passed). The nit, rated a
  Suggestion, is left: under Wasm the non-UTF-8 test matches Wasmtime's wording, which can change only when the
  pin moves, and its exit-code and nothing-written checks stand without it. No further run is due. Linux and the
  Wasm job await the pull request's CI, and macOS the merge.
- 2026-12-16, Stage 5 — CI on 22b6a51 (run 49814361480): `test` passed on ubuntu-26.04 x86_64 and
  ubuntu-26.04-arm aarch64, and `wasm` passed every step on ubuntu-26.04 (164 and 6 unit tests in Wasm, then 8 and
  9 tests running `kento.wasm`). Merged as #11 (0f3d6b4); on main (run 49815285310) macOS arm64 passed too, and the
  Wasm job's tests. Every platform made the bytes in the one hash file; the stage is done.
- 2026-12-16, Stage 6 — For ADR 0002, on macOS aarch64, *Sailing Boats — Night* (its original checked against the
  entry's SHA-256) at its `high` level, with settings built from comic-spec's local `main` (15e0d66) as its tracer
  would: pixels 2.75 s and 893 MiB natively, 4.98 s and 1,008 MiB under the `wasmtime` CLI 51.0.1, 4.91 s and
  1,070 MiB through the `wasmtime` package 51.0.0 on Python 3.15.3; curves 0.20 s, 0.29 s and 0.28 s. The three
  made the same grids and the same 52,489-byte trace. Near kento's limits (a 12,000 × 12,500 gradient PNG, blocks
  and key 10,000 × 10,000, 16 inks, a line and a spray) the pixel stage peaked at 2.70 GiB resident in 27.8 s
  natively and 2.90 GiB in 31.4 s in Wasm, the same grids (the resident set understates Wasm's use; see the
  review below). Under the package a refusal comes back as `err`, its reason on stderr. comic-spec's local `main`
  is four commits ahead of its remote, the `--pixels kento` hook-up among them.
- 2026-12-16, Stage 6 — Definition of Done commands run on macOS aarch64 on 67f7d20's tree, which changes no Rust:
  `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo build --locked --release`,
  `cargo test --locked` and `cargo test --locked --release` passed (164, 8, 8, 9). The release workflow's version
  check was run here: it passes `v0.1.0` and refuses `v0.2.0` against `kento 0.1.0`. Neither workflow has run in
  Actions on this branch.
- 2026-12-16, Stage 6 — Pre-merge review of `0f3d6b4..b1ab971`, thorough: `/code-review high` (five findings,
  no figures of its own), then `minnel:code-reviewer` on Sonnet at high effort (5 min 6 s, 67,931 tokens): no
  Critical, two Warnings, four Suggestions. It cited the record on 67f7d20, ran the release's version check against
  a built `kento.wasm`, and checked the Wasmtime hash against GitHub's digest and the `wasmtime` package's licence
  and wheel sizes. Warnings: ADR 0002's memory headroom near the limits is measured as peak RSS, which leaves out
  pages allocated and never touched, so the case needs about 3.4 GiB of linear memory, not 2.90 (`wasmtime run -W
  max-memory-size` fails at 3.375 GiB and passes at 3.5 GiB; macOS's peak footprint was 3.40 GiB), and a 16-bit
  RGBA original at the largest settings may not fit in 4 GiB (derived, not run); and the release job builds and
  tests with `contents: write`. Suggestions: say how to recover a failed upload; check the runner is x86_64 in the
  Wasmtime action; the ADR should grant kento the original's folder too, read-only, and say the release builds and
  tests its own module; the curve stage's memory figures, the long line in the Stage 6 steps, prereleases and
  immutable releases.
- 2026-12-16, Stage 6 — After the review: Wasm memory near the limits measured with `wasmtime run -W
  max-memory-size`, lowered until the run fails (an allocation failure traps). The 8-bit case above fails at
  3,623,878,656 bytes and passes at 3,690,987,520 (3.38 to 3.44 GiB). A 16-bit RGBA 12,000 × 12,500 PNG with blocks
  9,798 × 10,206, 256 inks of which 254 are kept to boxes, key 10,000 × 10,000, a line and a spray, fails at
  3,120,496,640 and passes at 3,154,051,072 (2.91 to 2.94 GiB). Its time was 26.3 s natively, at 4.22 GiB
  resident, and 42.8 s in Wasm, the same grids. ADR 0002 now gives these figures and about 0.6 GiB to spare. The
  release builds and tests with a read-only token, and a second job, running none of kento's code, checks the
  hash and attaches the files (actions pinned by commit: `upload-artifact` v7.0.2, `download-artifact` v8.0.2);
  its header says how to recover a failed upload. The Wasmtime action refuses a runner that isn't x86_64 (run
  here, it refuses arm64). The ADR grants kento the original's folder read-only and says the release builds its
  own module. Left: the minor points. A Warning fix to the workflow, so one re-run is due.
- 2026-12-16, Stage 6 — Re-run on `0d933dc..ce7dde0`, standard: `/code-review medium` (two nits, no figures of
  its own), then `minnel:code-reviewer` on Sonnet at medium effort (37 s, 28,342 tokens): no Critical, no Warning,
  three Suggestions. It cited the record on 67f7d20, resolved the two new action pins to their tags, and checked
  the job split, the artifact paths, the recovery comment and the ADR's figures against this record. Suggestions:
  the attach job's hash check guards only the artifact's transit, as the build job writes both files, so
  architecture.md and this record overstate it (comic-spec's pin is what rejects a bad module); a
  `retention-days` of 7 to 14 for the artifact, long enough to re-run a failed attach; and optionally
  `--clobber`, which it judges defensible to leave out. No further run is due.
- 2026-12-16, Stage 6 — After the re-run: the release workflow's header and architecture.md say the attach
  job's hash check guards only the handover between the jobs, and that comic-spec's pin is what rejects a bad
  module (the record of the fixes above says the second job "checks the hash", which is true of that check only).
  The build's artifact is kept 14 days, and the header says a re-run of a failed attach needs it. `--clobber` is
  left out, so an attached asset is never replaced. Both are Suggestions, so no re-run is due.
- 2026-12-16, Stage 6 — kento 0.1.0 released: tag `v0.1.0` on 87ccce1 (#13, the changelog dated; light review
  on Sonnet, 10 s, 19,008 tokens, no Critical or Warning, recorded in the pull request). The release workflow's
  first run (49831652387) passed both jobs, `build` in 1 min 36 s and `attach` in 6 s. It attached `kento.wasm`
  (974,954 bytes) with SHA-256 `0a70312341d6f5586a247813f08042c592cdda3ca16829a37d077126c938297e`: the hash the
  build job printed after testing the file, and the one in `kento.wasm.sha256`. Downloaded here, the file
  matches that hash, reports `kento 0.1.0` under Wasmtime 51.0.1, and passes the curve and stage tests on macOS
  aarch64 (8 and 9). This is the hash comic-spec pins.
- 2026-12-16, Stage 6 — `kento.wasm` is built with `simd128` (`.cargo/config.toml`), which Wasmtime and the
  `wasmtime` package enable by default. No stage hash moved: the stage and curve tests pass on it (9 and 8), and
  the unit and binary tests in Wasm (164 and 6); on *Sailing Boats — Night* at `high` it made the same grids and
  trace as the scalar build and as ADR 0002's run. Its pixel stage took 6.40 to 6.65 s of CPU over five runs
  against the scalar build's 6.84 to 7.11, about 9% less, alternating the two on a machine at a load of 7 to 9
  (so both are slower than ADR 0002's 4.98 s); the curve stage didn't change (0.39 to 0.50 s for both). The
  module grows by 13.6 KB. `memchr` and `simd-adler32` gain SIMD paths, both exact integer work; zune-jpeg has
  none. The released file, and so comic-spec's pin, changes at the next release.
- 2026-12-16, Stage 6 — Pre-merge review of `19b853b..2c14272`, standard: `/code-review medium` (two nits, no
  figures of its own), then `minnel:code-reviewer` on Sonnet at medium effort (21 s, 25,125 tokens): no Critical,
  no Warning, three Suggestions. It cited the record of checks on 95f6e44 and found no `RUSTFLAGS` in the
  workflows. Suggestions: `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` in the environment makes Cargo ignore the
  config's `rustflags`, giving a scalar module without a word (correct, only slower); the changelog's "9% less
  time" is CPU time on one artwork; and the architecture bullet's new sentence runs past the file's wrapping.
- 2026-12-16, Stage 6 — After the review: `.cargo/config.toml`'s comment says `RUSTFLAGS` overrides its flags
  and how to keep SIMD when a build sets it; the changelog says "about 9% less CPU time on the largest artwork";
  the architecture bullet is rewrapped. The config still applies (the module built is byte-identical to the one
  timed). All three were Suggestions, so no re-run is due.
- 2026-12-16, Stage 6 — Before the repository goes public: `README.md` gains "Try it" (downloading and checking
  `kento.wasm`, running it under Wasmtime or building from source, a first trace of *The Great Wave* in two
  commands, and the settings in brief) and no longer lists blur or tone masks, which aren't built; `CLAUDE.md`
  loses its template's comments and placeholders. The commands were run with the released `kento.wasm` (its
  trace is `tests/fixtures/curves/jpeg-line-spray/trace-0.json`, and the native build's is the same); the
  download URL answers 404 until the repository is public. Stage 7's README step then makes the two commands one.
- 2026-12-16, Stage 6 — Pre-merge review of `5e7b09a..4e7f154`, light: `minnel:code-reviewer` on Sonnet at low
  effort (21 s, 25,932 tokens): no Critical, one Warning, three Suggestions. The Warning: the README's settings
  list put `line` and `spray` under `key`, where they are keys of their own beside it, and kento refuses unknown
  keys. Suggestions: say the download goes in the clone for the first trace; update the README when Stage 7 makes
  the two commands one (already a Stage 7 step); and check the reviewer's notes for personal data before going
  public (a search of every tracked file for email addresses and absolute paths had found none). The branch
  merged before the findings were fixed; the next entry fixes them.
- 2026-12-16, Stage 6 — After that review, on its own branch: the README's settings list gives `key`, `line` and
  `spray` a line of their own, in the wording the Warning suggested, and the first trace says `kento.wasm` is
  downloaded or copied to the clone's root. Prose only, with the suggested wording, so no re-run is due.
- 2026-12-16, Stage 6 — The hook-up is merged into comic-spec's `main` (8598cd2), which ticks three steps.
  `trace_art.py` runs both stages through `kento.wasm` in process, or the native kento `$KENTO` names, and refuses
  `key_stroke` and `grade` with kento's pixels; `--check` passes a level by kento's pixels only on the same text;
  and the fitter squares by multiplying, `_number` works in integers and `within` bisects with `math.sqrt`. That
  last change moved no committed trace: with ImageMagick's pixels, the old and new fitters gave the committed text
  for all 108 traces. A symlinked original is granted the linked file's folder. comic-spec's own reviews and checks
  are recorded in its commits. Its CI skips the tests that need kento, which it doesn't download.
- 2026-12-16, Stage 6 — `kento curves --work` reports, a line of JSON a layer on stderr, the loops fitted, the
  longest in points, the points the skeleton and the fit visited, and the seconds in `corners` and in the fit.
  The skeleton counts each point between a searched segment's ends and the first point's furthest; the fit counts
  a run's points three times a pass (the chord lengths with the first fit and its worst point, then each Newton
  step with its fit and worst point). The counts are returned by value; no stage hash moved.
- 2026-12-16, Stage 6 — The work each artwork needs, from comic-spec's `--check --pixels kento --curves kento`
  over all 27 artworks and their 108 levels (the originals read from disk, nothing downloaded), with a native
  release build and with this branch's `kento.wasm` under the Wasmtime CLI: the same counts from both, and the same
  `--check` output. The longest loop is 40,348 points (`sudden-shower`'s line); the most one grid needs is
  4,560,224 visits (the same layer at `high`), and the most one trace needs 14,497,848 (`yomei-gate` at `high`).
  Finding corners took 28% of the fitting time over all the traces, and at most 46% on one artwork
  (`harvesters`), so no artwork spends most of its fitting in `corners`, and the faster Douglas-Peucker stays in
  Later. Fitting ran at about 375 million visits a second natively and 259 million in Wasm, and fitting all four
  levels took at most 0.16 s in Wasm (`red-fuji`). Timed at a load of 3 to 8.
- 2026-12-16, Stage 6 — `--levels` in comic-spec, run in process on the released `kento.wasm` and profiled: on
  *The Great Wave* 8.7 s, 4.1 s of it in 23 `kento curves` runs, of which fitting took 0.7 s; on `yomei-gate`
  22.7 s, 17.2 s in 34 runs, fitting 1.5 s. Python's fitter took 96.8 s on *The Great Wave* (kento 7.9 s,
  timed outside the profiler), and printed the same levels; on `yomei-gate` it was stopped after 19 minutes.
  Each try reads the grids and finds every layer's loops again, and that dominates: on `yomei-gate`'s `high`
  grids a native run takes 0.36 s, 0.24 s with nothing fitted and no line, so most of a try is finding the
  loops of 15 inks in a 2.2-megapixel grid, which no coarseness changes. The coarseness search moves to Next.
- 2026-12-16, Stage 6 — Checks on c3bcbf8's tree: `cargo build --release` passed; `cargo test` passed (167 unit,
  9 binary, 9 curve, 9 stage); `cargo clippy --all-targets -- -D warnings`, natively and for `wasm32-wasip2`,
  clean; `cargo fmt --check` clean; the curve and stage tests with `KENTO_WASM` on the `kento.wasm` built from it
  passed (9 and 9).
- 2026-12-16, Stage 6 — Pre-merge review of `8e14e93..d4a3fc2`, standard: `/code-review medium` (four nits, no
  figures of its own), then `minnel:code-reviewer` on Sonnet at medium effort (22 s, 36,168 tokens): no Critical,
  no Warning. It cited the record of checks on c3bcbf8. Of the nits it rated two Suggestions: `--work` with
  `--stages` also counts the loops the trace leaves out, which `--stages` fits, and neither the usage nor the
  architecture says so (the 27 artworks were measured without `--stages`); and `Work`'s derived equality takes in
  its times, so two fits of one loop compare unequal. Two it left as nits: the clock read on every loop whether or
  not `--work` was asked for, needing no action; and the work lines printed before the trace is written.
- 2026-12-16, Stage 6 — After the review, all four fixed: the times move into `Times`, which isn't compared, and
  `Outline`, `Traced`, `Effort` and `Curved` no longer derive equality; the clock is read only when `kento::curves`
  is asked to time the fit (`outlined`, for `--work`); the work lines follow the trace's write, tested with a write
  that fails; and the usage and the architecture say `--stages` adds the loops the trace leaves out. On
  `yomei-gate`'s `high` grids the counts are the measurement's, and the trace is the same with and without
  `--work`. All were Suggestions or nits, so no re-run is due. Checks on the fix's tree: `cargo build --release`
  passed; `cargo test` passed (168 unit, 9 binary, 10 curve, 9 stage); `cargo clippy --all-targets -- -D
  warnings`, natively and for `wasm32-wasip2`, clean; `cargo fmt --check` clean; the curve and stage tests with
  `KENTO_WASM` passed (10 and 9).
- 2026-12-16, Stage 6 — Python's `loops` was quadratic: `next(iter(after))` stepped past every corner already
  deleted from the front of the dict, so `--check` on `yomei-gate` with Python's fitter took 173 s, 132 s of it in
  that call (`cProfile`); `_simplify` took 3.5 s. comic-spec's 6e35cc6, on its own branch, walks the keys with a
  cursor that skips deleted ones, which gives the same loops in the same order (its test keeps the old `loops` as
  the reference): 151.2 s to 26.7 s on that check, by that session's report.
- 2026-12-16, Stage 6 — The comparison, on this Mac, which reproduces every committed trace with ImageMagick
  7.1.2-38, against comic-spec's `trace_art.py` at 6e35cc6 (checked before each artwork), with the originals read
  from disk: `--check --pixels magick --curves kento` on all 27 artworks, kento's curves from the released
  `kento.wasm` in process, gave each of the 108 traces as the committed text (`up to date`); and from kento's
  pixels, Python's fitter and kento's gave the same text for each of the 108. No artwork differs, so none is
  followed to where the two part. Python's fitting took 520 s in all and kento's 39 s; the slowest Python trace was
  `yomei-gate` at `high`, 11.1 s. The two halves ran side by side, three artworks at a time each, in 287 s. That
  the committed traces, made by the old `loops`, come out again also checks the `loops` fix.
- 2026-12-16, Stage 6 — Accepted: comic-spec's suite on 6d9ff59 (its `loops` fix and reviewer notes over
  `main`) passed, 9,413 tests in 102 s with no trace test skipped, so its kento fitter's tests ran; all 108 traces
  are identical between the two fitters with both sources of pixels; the timings are above. kento's code is
  unchanged since the checks recorded on 29bfb53, and CI passed on 8b12921. Stage 7 is current.
- 2026-12-16, Stage 7 — `kento trace` takes no `--stages` and no `--work`: it refuses both, and the two commands
  give them. `kento::trace` checks for `curves` and `names` before decoding, then hands `curves` the PGM bytes
  `pixels` returned, each moved out as it is asked for, so the grids go through the same reading and checks as
  from a folder. The stage case runs `kento trace` on each curve case's original at 1 decimal and holds it to
  that case's `trace-1.json`; it adds no hash, since the bytes are those of a file already hashed.
- 2026-12-16, Stage 7 — `schema/trace.schema.json` is JSON Schema 2020-12, describing what kento writes: no
  `version`, integer sides from 1 to 2^53, at least one layer, names as the settings allow them, fills in
  capitals, and path data as `M` then `c`, `l`, `h` and `v` then `z`, a subpath at a time. Checked with comic-spec's
  Python `jsonschema` (`Draft202012Validator`): the schema is valid, all 32 fixture traces and comic-spec's 108
  committed traces pass, and a trace without `width`, with an extra member, a fill in small letters, an absolute
  `L`, or no layers fails.
- 2026-12-16, Stage 7 — The acceptance names the backlog's first-release item, which went when 0.1.0 was released;
  nothing in the backlog waits on this stage.
- 2026-12-16, Stage 7 — Checks on 7a49329's tree, with the schema beside it: `cargo build --release` passed;
  `cargo test` passed (170 unit, 10 binary, 10 curve, 9 stage); `cargo clippy --all-targets -- -D warnings`,
  natively and for `wasm32-wasip2`, clean; `cargo fmt --check` clean; the curve and stage tests with `KENTO_WASM`
  on the `kento.wasm` built from it passed (10 and 9). The schema's own test is still to come.
- 2026-12-16, Stage 7 — The schema's test, `tests/schema.rs`, uses the `jsonschema` crate 0.66.1 (MIT) as a
  dev-dependency, its default features off, so with no HTTP or TLS. It adds 56 crates to `Cargo.lock`, each
  licensed MIT, Apache-2.0, MIT-0, Zlib, BSD-2-Clause or Unlicense, or a choice including one (read from each
  crate's own `Cargo.toml`), and moves no existing one. The test checks the schema against the 2020-12
  meta-schema, the 32 fixture traces against the schema, and that ten traces kento never writes are refused; with
  the fill's pattern changed to small letters, both tests fail. It builds for `wasm32-wasip2` as well, which CI's
  Wasm lint and unit tests compile it for. Checks on the commit that adds it: `cargo build --locked --release`
  passed; `cargo test --locked` passed (170 unit, 10 binary, 10 curve, 2 schema, 9 stage); `cargo clippy --locked
  --all-targets -- -D warnings`, natively and for `wasm32-wasip2`, clean; `cargo fmt --check` clean; the unit tests
  in Wasm under Wasmtime passed (170 and 8); the curve and stage tests with `KENTO_WASM` passed (10 and 9).
- 2026-12-16, Stage 7 — Pre-merge review of `3b03c26..0301c0e`, standard: `/code-review medium` (four nits and one
  pre-existing), then `minnel:code-reviewer` on Sonnet at medium effort (25 s, 32,723 tokens):
  no Critical, no Warning. It cited the record of checks on 0301c0e and ran the schema test itself. It rated as
  Suggestions: `curves`' doc says no two grids are held together, which `trace` doesn't keep, since `pixels` has
  made them all; the CLI reads the original before the settings are checked for `curves`; the refusal says "trace
  the grids" when `trace` was given an original; the schema's `d` pattern checks the alphabet and the `M…z` shape,
  not the numbers, and doesn't say so; the refusal test slices the settings text; and the CLI's `trace` has no
  test of a failure. It agreed the missing work budget is pre-existing, now reached from an original, and that the
  backlog's item should name `trace`. Every licence the dev-dependency brings is permissive or offers a permissive
  choice.
- 2026-12-16, Stage 7 — After the review, all six Suggestions fixed: `kento::traceable` is public, and the CLI's
  `trace` calls it before it reads the original; the refusal reads "curves and names are needed to trace"; `trace`'s
  doc says the masks are held while the ink grid is traced; the refusal test has settings of its own; `tests/curves.rs`
  runs `kento trace` with pixel-only settings and no original (the settings are refused) and with no original (the
  path is named); and the schema's `d` pattern is the number grammar kento writes, shortest form, no `-0`, a space
  before a number unless it starts with a minus sign, and its description says so. All 32 fixture traces and
  comic-spec's 108 still pass it (Python `jsonschema`), and the schema test refuses fourteen bad traces. The
  backlog's work budget names `kento trace`. No re-run is due. Checks on the fix's tree: `cargo build --locked
  --release` passed; `cargo test --locked` passed (170 unit, 10 binary, 12 curve, 2 schema, 9 stage); `cargo
  clippy --locked --all-targets -- -D warnings`, natively and for `wasm32-wasip2`, clean; `cargo fmt --check`
  clean; the unit tests in Wasm under Wasmtime passed (170 and 8); the curve and stage tests with `KENTO_WASM`
  passed (12 and 9).
- 2026-12-16, Stage 7 — Merged in PR 19 as 7fefd31, whose tree is the reviewed branch's; CI passed on the branch
  (Linux aarch64 and x86_64, Wasm) and on `main` (adding macOS aarch64).
- 2026-12-16, Stage 7 — comic-spec retired Python's fitter in its own session: tcrossland/comic-spec#3, merged as
  ba925f6. Checked on comic-spec's remote: `scripts/trace_art.py` defines no `corners`, `fit`, `_least_squares` or
  `outline`, and has no `key_stroke` or `grade`; the PR's checks passed; no committed trace changed between f1b28ba
  and ba925f6. comic-spec still pins kento 0.1.0's `kento.wasm`, which gives the same bytes as `main`, since no
  stage hash has moved since.
- 2026-12-16, Stage 7 — Accepted: `kento trace` takes an original and settings to a trace, held in the stage test
  to the bytes `pixels` then `curves` write, the same on every platform CI runs; the Definition of Done holds on
  7fefd31; and the backlog had no first-release item left to unblock. The plan is done.
- 2026-12-16, Stage 7 — Pre-merge review of the plan's close, `7fefd31..6bdbbee`, light: `minnel:code-reviewer` on
  Sonnet at low effort (13 s, 23,408 tokens), no `/code-review` (docs only). No Critical, no Warning; it cited the checks above and CI on
  7fefd31, found no link left to the plan's old path, and noted that `src/fit.rs` names "the curve-fitting plan's
  Deviations" without a path, which still finds it, so nothing changes.

## Decisions
- 2026-12-16 — comic-spec runs `kento.wasm` in process through the `wasmtime` Python package, for both stages, from
  a kento release pinned by SHA-256; a native binary named by `$KENTO` stays as the override — because one file
  then serves every machine and is the build CI hashes, and no machine that traces needs Rust, for 1.8 times the
  pixel stage's time. [ADR 0002](../../design/0002-comic-spec-runs-kento-wasm.md) has the measurements.
- 2026-12-16 — A `curves.focus` box with no area (`x0 >= x1` or `y0 >= y1`) is refused — because comic-spec's
  `entered` refuses one already, asking for `x0 < x1` and `y0 < y1`, so no artwork has one. (A reversed box holds
  no point, but one with `x0 == x1` holds the points on its edge.) A box past the frame is
  still allowed, as far as `MOST_REACH`.
- 2026-12-16 — The fit's stage files are `2-corners-<place>-<name>.txt` and `3-cubics-<place>-<name>.txt`, a line
  for each loop in `1-loops-`, so line n of each is the same loop, every loop fitted before any `min_area`. A
  corners line is the indices, a space between, or `-` for a loop of ten points or fewer, where none are looked
  for; a cubics line is the cubics, a space between, each its eight floats as 16 hexadecimal digits with a comma
  between.
- 2026-12-16 — The quadratic Douglas-Peucker stays as Python wrote it, bounded by a work budget (backlog, Next),
  and an exact faster version waits under Later — because a faster Douglas-Peucker would not remove the worst
  case, since the fit's splits are quadratic too and their float sums can't be regrouped without changing the
  bits, so the budget is needed anyway; because no real artwork has been shown slow, only a grid built to be; and
  because a segment tree of hulls, an integer distance and Python's tie rule are a few hundred lines that could
  part from Python before Stage 6 has proved the port. It moves up if Stage 6's measure shows an artwork near the
  budget or spending most of its time in `corners`.
- 2026-12-16 — Midpoints stay in half pixels until a point is read, and a run is a place in its loop, not a copy —
  because Python's copies of runs would double the memory of a long loop, and the halving is exact either way.
- 2026-12-16 — The loops' stage files are `1-loops-<place>-<name>.txt`, a loop a line and its corners as `x,y`
  with a space between; `<place>` is the layer's place in the trace, the paper being 0 — because two ink names that
  differ only in case would be one file on macOS without it. Every loop is written, before any `min_area`.
- 2026-12-16 — kento owns the trace format and its JSON Schema: [ADR 0001](../../design/0001-kento-owns-the-trace-format.md).
- 2026-12-16 — One settings file, still version 1, for both commands: `names` and `curves` are optional members
  that `kento pixels` checks and ignores, and `kento curves` needs — because the curve stage must know the frame,
  the inks and the grids' sizes anyway, and a caller searching for a coarseness rewrites one small file a try.
  Adding optional members changes no existing setting's meaning, so the version stays.
- 2026-12-16 — `curves` holds `grid` (1 to 256), `decimals` (0 to 4, 0 if absent), `tolerance` and `min_area` for
  the inks, an optional `focus` (`boxes` in the frame's units, `detail` 1 to 16), and optional `line` and `spray`,
  each a `fill`, a `tolerance`, a `min_area` and an optional `least`. A tolerance is 0 to 1,000,000 pixels and an
  area 0 to 10^12, and the frame times the grid times ten to the `decimals` is at most 2^53 a side, so every
  coordinate is a whole number a float holds exactly.
- 2026-12-16 — kento works out what Python's `trace` works out, and the caller what `layers` does: a run in the
  focus is fitted to `tolerance / detail`, and an ink's patch there kept from `min_area / detail²`, both in kento;
  the line's and the spray's `least` come from the caller — because Python's `layers` takes them from the
  artwork's finest level, which kento never sees.
- 2026-12-16 — A layer's fill is written `#RRGGBB` in capitals, however the settings spell it — because an ink is
  held as three bytes, and every fill in comic-spec's 108 committed traces is in capitals already (checked
  2026-12-16), so their text is unchanged.
- 2026-12-16 — An ink's name is 1 to 64 ASCII letters, digits, `-` or `_`, no two alike, and never `line` or
  `spray` — because such a name is the same bytes in JSON from Python and from kento, with nothing to escape, and
  all 98 layer names in the committed traces fit.
- 2026-12-16 — The grids are read as general binary PGMs (comments and any white space in the header), not only
  the header kento writes, and then held to the settings: the blocks' or the key's size exactly, every pixel an
  ink or, in a mask, 0 or 1 — because Stage 6 hands kento grids ImageMagick sorted, written by `trace_art.py`. A
  mask is read only when `curves` traces it, and a file over 100,001,024 bytes is not read further.
- 2026-12-16 — `--stages <dir>` on `kento curves` will write text files, numbered as the pixel stage's are: each
  layer's loops as corners, its sharp corners' indices, and its cubics with each float as 16 hexadecimal digits.
- 2026-12-16 — `float_roundtrip` is on for every setting, the pixel stage's included: without it `serde_json` read
  220,082 of 2,000,000 floats written to 17 digits a unit in the last place off (measured with serde_json 1.0.157
  on macOS aarch64), and four of those are in the test.

## Corrections
- (none yet)
