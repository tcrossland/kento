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
- A work budget for the fit: count the point visits in `fit.rs`'s Douglas-Peucker and least-squares splits, and refuse a grid past a fixed count with an `Error`, sized for memory as well as time (`--stages` at the limit takes about 3.7 GB) — fix — value: H, effort: L — why now: both are quadratic in the worst case, so a crafted 100-megapixel grid runs for tens of minutes (Stage 3's comb); a count, unlike a timeout, is the same on every platform. Set it from the largest count comic-spec's artworks need, measured in Stage 6
- A first release, v0.1.0, once the README says how to try it — chore — value: M, effort: L — why now: gives visitors a version to cite and download once the repository is public

## Later / maybe
- Douglas-Peucker in O(n log² n) with the same output: the furthest point by integer cross product, found on convex hulls in a segment tree over the loop, the first of equals by a left-first descent — feat — value: L, effort: M — why now: only if a real artwork's loops make the skeleton slow; the work budget covers crafted grids, and the fit's float sums can't be sped up this way without changing its bits
- Blur for tone masks (comic-spec's `toned`) and wavelet denoising — feat — value: L, effort: M — why now: port each when an artwork entry sets `grade` or `denoise`
- Relative sizes in the settings, as shares of the width — feat — value: L, effort: M — why now: comic-spec passes pixels for now
- Measure whether dropping the spare copy of the ink grid in `blocks.rs` lowers the peak memory — debt — value: L, effort: L — why now: Stage 7's review judged it unlikely to; measure before changing it

## Parked (with reason)
- (none)
