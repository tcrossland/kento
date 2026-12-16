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
- [ ] Make the stage pictures only when `--stages` asks for them — debt — value: M, effort: M — why now: every run holds a copy of the decoded original, up to 450 MB
- [ ] Borrow the original in `rectified` when there is no `region`, rather than copying it — debt — value: M, effort: L — why now: the copy is up to 450 MB
- [ ] Bound the original file's length before reading it — fix — value: M, effort: L — why now: the whole file is held in memory, however long it is

## Later / maybe
- (none)

## Parked (with reason)
- (none)
