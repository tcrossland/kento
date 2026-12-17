---
name: kento-compare-notes
description: kento compare and score --diff (browser-page plan Stage 1, 6611994): memory of two traces, comic-spec hash re-run, a rounding mutant only the stage hashes kill, doc spots; dated 2026-12-17
metadata:
  type: project
---

Verified 2026-12-17 on 6611994 / bd072d6 (claude/compare); recheck if `compare_within` in src/draw.rs or
`score::difference` has moved. See [[kento-draw-notes]], [[kento-score-notes]], [[kento-memory-notes]].

- Memory of `compare` at 100 MP (`--size 10000x10000`), worst case derived then built once: two 257 MiB traces of
  7,283,351 empty layers each (`{"name":"a","fill":"#000000","d":""}`, 37 B), refused in the first drawing after
  layer 21. Single `draw` of one: 1.45 GB native, 1.56 GB Wasm. `compare` of two: 2.50 GB native, 2.35 GB Wasm
  (55% of 4 GiB), about 1.6x, not 2x, as the 700 MB canvas (300 picture + 400 cells) is shared. Both files and both
  parsed traces are held before either is drawn; `main::compare` also keeps both file Vecs through the drawing.
  Other mixes (first draws fully, second huge; path data not layers) come to 1.8 GB or less. The architecture's
  "most memory a drawing holds" (1,423 MB Wasm) is no longer the most a command holds.
- Re-ran the fixtures/README command against comic-spec 4697c93 (`../comic-spec` from the worktree): `compare.json`
  reproduces byte for byte, so `difference_pixels` equals kento's compare on the 8 cases at their frame.
- `score::difference` unit test pins four values whose product has a fraction under .5 (82.1, 129.1, 253.15), so
  `.round()` to `.floor()` survives `cargo test --lib`; the stage hashes (`score-*/diff.pgm`) kill it (86 s debug).
  A pixel with a fraction over .5 would pin it in a unit test.
- `faded()` is pinned both ways: 240 gives 250 (10.5 to even), killing `round` for `round_ties_even`.
- tests/stages.rs: `compare_hashed` was inserted between `score_hashed` and its doc comment, so the score's doc
  sits on `compare_hashed` and `score_hashed` has none. Look for this after any insert above a function.
- `--diff`'s write happens after the whole score (the output path is not tried first), like `draw`'s write.
