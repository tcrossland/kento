---
name: kento-review-notes
description: Recurring checks and verified facts for reviewing kento (Rust, determinism-focused pixel tracer); dated 2026-12-15
metadata:
  type: project
---

Facts verified on 2026-12-15 against 8bb4a26 (feat/pixel-stage, Stage 1); recheck if the code has moved.

Decoder (src/decode.rs, JPEG through zune-jpeg 0.5.15 directly, PNG through `image`):
- Strict mode refuses truncation of more than about 9 bytes. A cut of 4 to 9 bytes still exits 0 with the last
  MCU decoded from padded bits (about 280 sample bytes differ at the bottom right); 1 to 3 bytes decode the same.
  Docs saying "a damaged JPEG is refused" overstate this. Missing EOI and trailing garbage are accepted.
- Colour: grey, CMYK, progressive, 4:4:4 / 4:2:2 / 4:4:0, odd sizes, restart markers, ICC and EXIF files all gave
  byte-identical stage output between `image`'s old path and the direct path. `set_use_unsafe(false)` turns off
  AVX2 and NEON together. NEON == scalar on all of those and on 3000 mutated files, no panics. Only the
  two 4:2:0 fixtures are in the unit test; x86 AVX2 is covered by CI for those two only.
- Limits work before pixel decode for both formats (checked with real 12000x9000 and 30000x30000 files and the
  header-only PNG test). Peak RSS at the 100 MP limit measured 1.2 GB (baseline JPEG), 1.5 GB (progressive),
  1.7 GB (CMYK progressive), 2.0 GB (16-bit RGBA PNG), against the "300 MB decoded" in the plan.
- zune's own width/height refusal gives a message with "If use `set_limits`..." and Debug-quoted text; kento's
  own limit message differs. Licences read: zune-jpeg and zune-core MIT OR Apache-2.0 OR Zlib; png MIT OR Apache-2.0.

CLI: arguments are `OsString`; `-o` followed by anything starting with `-` is refused.

Settings: the `only` free-ink rule is gone (paper is never in `only`, so a free ink exists).

Habits for this repo: the commit trailer follows the session's attribution line, which names the main session's
model; starting the reviewer with `model: sonnet` doesn't change it, so don't flag it. Run `cargo test --locked` in
debug as well as release; check `gh pr checks` and the run's steps for the second platform before accepting a
cross-platform claim; compare settings validation with comic-spec's `scripts/trace_art.py`; to compare against an
older commit or try a mutant, `git archive <sha> | tar -x` into a scratch folder and build there with `--offline`
and its own CARGO_TARGET_DIR (`cargo test --offline --lib <module>::` for a mutant); check the PR body and plan
"Dependencies" line when a dependency is added (both went stale after zune-jpeg and png were added).

Shell on this Mac: BSD sed needs `sed -i ''` and fails on edits with `&` and `|`, so write mutants with Python. zsh
doesn't word-split an unquoted `$f`: pass flags as separate words. There is no numpy; make test PNGs with PIL's
`Image.frombytes` or stdlib zlib. `python3 -I` can't import a sibling script.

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
