# Backlog

Ordered top to bottom. The top item is what gets picked up next.
Tag each item — type: feat/fix/debt/chore, value: H/M/L, effort: H/M/L — and a
one-line "why now". Optional ID (BL-NN) only if you want plans or commits to
reference items. Next may group its items under a heading for the release they are
meant for ("### <version>"), earliest first, with the rest under "### Unscheduled";
the release ritual lists any item still under a version's heading when that version
is cut. Later is never grouped by release. When an item ships, move its user-facing
outcome to CHANGELOG.md (Unreleased), then delete the line here. Now names the
active plan's file, and reads "(none — no active plan)" when no plan is live.

## Now (this plan)
(none — no active plan)

## Next

### 0.3.0
- `kento svg <trace.json>`: a trace as a standalone SVG, each layer a path with its fill and `fill-rule="evenodd"` — feat — value: L, effort: L — why now: the trace's format is kento's (ADR 0001), but a caller has to wrap it to look at it, as comic-spec's `svg` does
- Refusals as JSON on standard error (`--errors json`): what was refused and why, such as the limit and the layer, beside the message — feat — value: L, effort: L — why now: under WASI 0.2 a refusal reaches its caller only as failure and text, so comic-spec tells refusals apart by their wording
- Bound the settings file's size as `draw::MOST_TRACE_FILE` bounds a trace: `read` in `src/main.rs` reads it whole — debt — value: L, effort: L — why now: `schema/settings.schema.json` invites settings written by hand or by other callers, and the untrusted-input invariant names the original and the trace but not the settings, so a settings file is read whole however large
- Measure whether dropping the spare copy of the ink grid in `blocks.rs` lowers the peak memory — debt — value: L, effort: L — why now: a measurement, small beside the rest of 0.3.0; the pixel-stage plan's Stage 7 review judged it unlikely to lower the peak, so change nothing unless it does

### Unscheduled
- Centreline strokes: a thin line traced along its middle as one stroked path with a width, in place of two filled edges, with its curves and joins fitted — feat — value: M, effort: H — why now: when comic-spec takes up its item for centrelines, which waits on kento; it extends the trace's format (ADR 0001), so it needs a new schema version and an ADR. comic-spec's version 2 is graded layers (a `grade` where other layers have a `fill`), so a stroke needs version 3 whichever comes first; the graded layers below can follow it, or share its plan as an earlier stage
- Graded layers: a region whose bands are one tone grading evenly, traced as one layer with a grade (two ends in the frame, and stops that are each an ink at a share of the way) in place of a band per ink; linear first, then radial (a centre and a radius) for a tone that grades round a cheek or a slope — feat — value: M, effort: H — why now: when comic-spec takes up gradients round a form. A graded tone is traced today as bands, one per ink. comic-spec already draws a version 2 trace's linear grade, but nothing writes one since its Python tracer's grading pass went. That pass graded a region when one gradient came within a set multiple of its bands' error, left as bands any patch the gradient missed by far, and fitted again. Here the fit is a mean over many pixels, so its sums need a fixed order to give the same bytes everywhere. It extends the trace's format ([ADR 0001](design/0001-kento-owns-the-trace-format.md)), so it needs a new schema version and an ADR; a radial grade needs another version or a kind on the grade

## Later / maybe
- A browser tuning page: kento through wasm-bindgen, with the settings on sliders and the ink grid and masks redrawn as they move — feat — value: M, effort: H — why now: only if comic-spec's artworks are still to be retraced and tuned by eye; it shows the bytes CI makes, not an approximation
- Douglas-Peucker in O(n log² n) with the same output: the furthest point by integer cross product, found on convex hulls in a segment tree over the loop, the first of equals by a left-first descent — feat — value: L, effort: M — why now: only if a real artwork's loops make the skeleton slow (in the curve-fitting plan's Stage 6 none spent more than 46% of its fitting there, and the longest loop was 40,348 points); the work budget covers crafted grids, and the fit's float sums can't be sped up this way without changing its bits
- `kento.wasm` as a WASI component whose WIT mirrors `pixels` and `curves`, the grids passed in memory, in place of the command line comic-spec runs (ADR 0002) — feat — value: L, effort: M — why now: only if writing the grids to a folder and reading failures from stderr prove awkward in comic-spec
- Blur for tone masks (comic-spec's `toned`) and wavelet denoising — feat — value: L, effort: M — why now: port each when an artwork entry sets `grade` or `denoise`
- Relative sizes in the settings, as shares of the width — feat — value: L, effort: M — why now: comic-spec passes pixels for now
- Measure `libm`'s share of a run (the resize weights' `sin`, Oklab's `pow` and `cbrt`, the corners' `acos`) — debt — value: L, effort: L — why now: only if a run is slow and a profile points at them; a faster routine must stay deterministic (a table, or a cheaper exact function), since a flag for the platform's maths would write bytes no hash or Python file checks, against the same-bytes invariant
- A painterly trial: trace Van Gogh's *The Starry Night* (public domain; Wikimedia Commons' 1280 px Google Art Project thumbnail) at the original's own size, with 12–16 inks, a first palette from `kento survey` and more picked a region at a time with `kento survey --focus`, `"space": "Oklab"`, the cypress's and the lights' inks kept to their boxes with `only`, `line` and `spray` for the brushstrokes, `focus` on the village and stars and `rectify.region` to crop the canvas edge; score each change with `kento score` against the original, its `focus` over the village and stars and `--line` against the line `pixels` finds — chore — value: L, effort: M — why now: a first trace (six inks by k-means, 640 × 507 blocks) lost the cypress's colours and the strokes, and no run yet shows how many points and bytes such a trace takes against the curve stage's work limits
- kento's image operations as a library: `raster`, the resizer, median and mode, the rasteriser, the colour conversions and SSIM, each documented with its guarantee (integers per pixel, floats only where IEEE 754 or `libm` fixes the result, the same bytes on every target). Today every module is `pub`, functions take the whole `Settings`, some preconditions are `assert!`s only the command line guarantees (`score::scored`, `survey::survey`, `blocks::sorted`), and the crate has `publish = false` — feat — value: L, effort: M — why now: only if another project wants the operations, or comic-spec links kento in place of running it
- `kento draw`'s even-odd fold works on a pixel's mean winding, as FreeType's does, not on each point's: where edges of overlapping or self-crossing subpaths in one layer share a pixel, its coverage can be off by up to 230 of 255 — fix — value: L, effort: M — why now: only if `draw` is given traces kento didn't write; kento's own layers don't overlap, and the architecture page states the limit
- The edges each pair of inks shares in the ink grid, as JSON, for comic-spec's `--order` to choose the order the layers are laid in — feat — value: L, effort: L — why now: only if `--order` is slow on a large grid; comic-spec reads `blocks.pgm` back and counts them a pixel at a time in Python, in integers, so its result is already the same everywhere
- `kento score` with several traces against one reference, a line of JSON each, the original decoded and rectified once — feat — value: L, effort: L — why now: only if a measure shows the decoding and rectifying take a real share of comic-spec's tuning and bench runs, which score many traces of one artwork

## Parked (with reason)
- (none)
