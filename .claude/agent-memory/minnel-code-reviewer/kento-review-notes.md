---
name: kento-review-notes
description: Recurring checks and verified facts for reviewing kento (Rust, determinism-focused pixel tracer); dated 2026-12-15, the decoder 2026-12-21
metadata:
  type: project
---

Facts verified on 2026-12-15 against 8bb4a26 (feat/pixel-stage, Stage 1); recheck if the code has moved.

Decoder (src/decode.rs): JPEG through kento-jpeg since 54f255b, reviewed 2026-12-21 on 2dfe361..31da484; PNG through
`image`.
- kento-jpeg 0.1.0 licence read from its own Cargo.toml: `Apache-2.0 AND IJG`, no dependencies, `forbid(unsafe_code)`.
  `open(file, Limits)` reads headers only, so kento's wide-open limits then `within` is safe (pixels product is u64).
- JPEG memory: 12000x12500 4:4:4 progressive noise JPEG (88 MiB), `kento rectify --size 100x100`: 1.46 GB, 4.5 s.
  Docs' memory claim (decoder raises none) holds; kento-jpeg's own doc says 6 to 9 B/px progressive, 11 for CMYK.
- PNG: limits work before pixel decode (the header-only PNG test). Peak RSS at the 100 MP limit of 2026-12-15 was
  2.0 GB (16-bit RGBA). Licence read: png MIT OR Apache-2.0.

CLI: arguments are `OsString`; `-o` followed by anything starting with `-` is refused.

Settings: the `only` free-ink rule is gone (paper is never in `only`, so a free ink exists).

Habits for this repo: the commit trailer follows the session's attribution line, which names the main session's
model; starting the reviewer with `model: sonnet` doesn't change it, so don't flag it. Run `cargo test --locked` in
debug as well as release; check `gh pr checks` and the run's steps for the second platform before accepting a
cross-platform claim; compare settings validation with comic-spec's `scripts/trace_art.py`; to compare against an
older commit or try a mutant, `git archive <sha> | tar -x` into a scratch folder and build there with `--offline`
and its own CARGO_TARGET_DIR (`cargo test --offline --lib <module>::` for a mutant); check the PR body and plan
"Dependencies" line when a dependency is added (both have gone stale after one was).

Shell on this Mac: sed fails on edits with `&` and `|`, so write mutants with Python. There is no numpy; make test
PNGs with PIL's `Image.frombytes` or stdlib zlib. `python3 -I` can't import a sibling script.

Stage 2 (rectify) facts verified 2026-12-15 on the uncommitted tree over 7f632f0; recheck if src/rectify.rs has moved:
- `levelled` and `saturated` match ImageMagick 7.1.2-38 (Q16-HDRI) byte for byte on 65,536 random RGB pixels, for
  nine level pairs and ten saturations up to 1000%. `squared` has no half-pixel offset against `-distort
  Perspective` (offset 0 gave the least mean difference, about 0.5 levels, max 14 to 21). Method: build kento
  release, write PNGs with PIL (`python3 -I` needs PYTHONPATH for local modules), compare .ppm outputs.
- aarch64 release disassembly of `squared`: separate fmul/fadd/fdiv, no fused multiply-add. Heckbert denominator at
  the square's four corners was positive for 550k fuzzed quads the convexity check accepted (min 2e-15, near
  triangles). clippy.toml's disallowed-methods fire (checked in a scratch crate); `sqrt`, `mul_add` are not flagged.
- Peak RSS at 100 MP (10000 x 10000 PNG) with corners, levels and saturation: 1.65 GB, `{}` 1.35 GB.
- Convexity check is a bare `> 0.0` on float cross products, so near-collinear decimal points (for example 0.1 and
  0.2 with 0.3 scaled) can pass; the map then returns flat garbage without an error.

Memory at the 150 MP limit, and what bounds the file's length: [[kento-memory-notes]].

`kento decode` (reviewed 2026-12-28 on 48e1b91): the PPM is `decode::decode` alone. `great-wave-progressive.jpg` and
`great-wave-restart.jpg` are resized or re-encoded pictures, not lossless re-codes of `great-wave.jpg` (see
`tests/fixtures/README.md`), so they cannot stand in for a "same data, coded another way" test.
