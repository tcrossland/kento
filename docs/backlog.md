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
- [Curve fitting](plans/curve-fitting.md): `kento curves` writes a trace from the ink grid and masks, the same text as comic-spec's Python fitter

## Next

### Unscheduled
- A work budget for the fit: refuse a grid whose point visits, as `kento curves --work` counts them, pass a fixed count, with an `Error`, in `kento curves` and `kento trace` alike (`trace` reaches the fit from an original), sized for memory as well as time (`--stages` at the limit takes about 3.7 GB natively, and in `kento.wasm` an allocation past 4 GiB traps rather than giving an `Error`) — fix — value: H, effort: L — why now: both are quadratic in the worst case, so a crafted 100-megapixel grid runs for tens of minutes (Stage 3's comb); a count, unlike a timeout, is the same on every platform. The most any of comic-spec's grids needs is 4,560,224 visits (Stage 6), so 10^9 a grid leaves 219 times that, about 4 s in `kento.wasm`
- The coarseness search in kento: `kento curves --budget <bytes>` bisects comic-spec's `within` with the grids read and each layer's loops found once, scaling the tolerances by the coarseness as `sizes` does, in Python's order (`x*by` and `x*by*by`) — feat — value: M, effort: M — why now: Stage 6 found that each `--levels` try finds every loop again, which takes most of the run (17.2 s of `yomei-gate`'s 22.7 s, fitting 1.5 s of it); keeping the loops between tries must still fit the memory a grid at the limit allows

## Later / maybe
- A browser tuning page: kento through wasm-bindgen, with the settings on sliders and the ink grid and masks redrawn as they move — feat — value: M, effort: H — why now: only if retracing and tuning the artworks by eye (the brief's step 3) is still to do; it shows the bytes CI makes, not an approximation
- Douglas-Peucker in O(n log² n) with the same output: the furthest point by integer cross product, found on convex hulls in a segment tree over the loop, the first of equals by a left-first descent — feat — value: L, effort: M — why now: only if a real artwork's loops make the skeleton slow (in Stage 6 none spent more than 46% of its fitting there, and the longest loop was 40,348 points); the work budget covers crafted grids, and the fit's float sums can't be sped up this way without changing its bits
- `kento.wasm` as a WASI component whose WIT mirrors `pixels` and `curves`, the grids passed in memory, in place of the command line comic-spec runs (ADR 0002) — feat — value: L, effort: M — why now: only if writing the grids to a folder and reading failures from stderr prove awkward in comic-spec
- Blur for tone masks (comic-spec's `toned`) and wavelet denoising — feat — value: L, effort: M — why now: port each when an artwork entry sets `grade` or `denoise`
- Relative sizes in the settings, as shares of the width — feat — value: L, effort: M — why now: comic-spec passes pixels for now
- Measure whether dropping the spare copy of the ink grid in `blocks.rs` lowers the peak memory — debt — value: L, effort: L — why now: Stage 7's review judged it unlikely to; measure before changing it
- Measure `libm`'s share of a run (the resize weights' `sin`, Oklab's `pow` and `cbrt`, the corners' `acos`) — debt — value: L, effort: L — why now: only if a run is slow and a profile points at them; a faster routine must stay deterministic (a table, or a cheaper exact function), since a flag for the platform's maths would write bytes no hash or Python file checks, against the same-bytes invariant

## Parked (with reason)
- (none)
