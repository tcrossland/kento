---
name: kento-rectify-notes
description: Advisory-measures Stage 1 (kento rectify, optional inks/blocks): what was verified, memory at the limits, recurring doc-staleness and test-precedent checks; dated 2026-12-16
metadata:
  type: project
---

Reviewed 2026-12-16 at 271ad72 (claude/widen-scope-1361c3, range 96f780e..HEAD). Recheck if `picture`,
`picture_size`, `sortable` in src/lib.rs or `Takes` in src/main.rs have moved. See [[kento-review-notes]],
[[kento-memory-notes]].

- Pre-read refusals are `sortable` (pixels, trace, and curves_within) and `picture_size` (rectify), all before
  `read_at_most`. Library tests prove refusal before decode (garbage bytes); only `traceable` had a binary-level
  test with a missing original (tests/curves.rs, "the original isn't there, and the settings are refused first").
  When a new pre-read check is added, look for the same kind of test.
- Probed by hand: `--size` 0x5, 16385x1, 16384x6104 refused (exit 1, before the file is opened); 16384x6103,
  00004x0003 accepted; `"blocks": null` now means absent (was refused); `"inks": null` is still refused.
- Memory of `rectify` at the largest size (release, aarch64): 12,000 x 12,500 flat PNG to 16384x6103: 1.63 GB,
  5.7 s; 6,000 x 16,000 to the same size: 1.03 GB. Resize now picks the pass order that keeps the in-between
  picture small, so the 5.5 GB in [[kento-resize-notes]] no longer holds for `pixels` either (not re-measured).
- Docs go stale in the same places each widening: the modules table row for settings.rs ("for both stages"),
  and the exit-code table in docs/architecture.md. Grep "both stages" and "two stages" after a new command.
- A new stage hash set is blessed on macOS only before the PR; the Linux and Wasm hashes are checked by CI, so
  look at `gh pr checks` before calling the "same on every platform" acceptance met.
