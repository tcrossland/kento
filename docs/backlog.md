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

### Unscheduled
- Curve fitting: kento writes SVG path data from the ink grid and masks, identical to comic-spec's Python fitter on every committed trace — feat — value: H, effort: H — why now: the second half of the tracer; it gets a plan of its own
- Decide which repository owns the trace format and its JSON Schema, kento or comic-spec — chore — value: M, effort: L — why now: settle it before kento writes traces
- A first release, v0.1.0, once the README says how to try it — chore — value: M, effort: L — why now: gives visitors a version to cite and download once the repository is public

## Later / maybe
- Blur for tone masks (comic-spec's `toned`) and wavelet denoising — feat — value: L, effort: M — why now: port each when an artwork entry sets `grade` or `denoise`
- Relative sizes in the settings, as shares of the width — feat — value: L, effort: M — why now: comic-spec passes pixels for now
- Measure whether dropping the spare copy of the ink grid in `blocks.rs` lowers the peak memory — debt — value: L, effort: L — why now: Stage 7's review judged it unlikely to; measure before changing it

## Parked (with reason)
- (none)
