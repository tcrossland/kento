---
name: kento-draw-notes
description: kento draw (src/draw.rs, advisory plan Stage 2) as verified 2026-12-17 on 7cb73a6; coverage vs a reference, the even-odd fold artefact, Wasm time and memory beyond the doc's claims, mutants
metadata:
  type: project
---

Verified 2026-12-17 on 7cb73a6 (claude/draw); recheck if src/draw.rs has moved. See [[kento-wasm-notes]], [[kento-memory-notes]].

- Correctness: on simple (non-self-crossing) random polygons placed off the canvas on all four sides, `draw --mask` is
  within 3 levels of a supersampled even-odd reference (exact horizontally, 48 to 64 vertical samples), lines and
  cubics (cubics <= 7). So clipping at top, bottom, left and right is right. Method: random star polygons with
  decimals <= 2, reference in pure Python (no numpy here), skip polygons whose edges cross (check proper segment
  intersection), compare per pixel. rsvg-convert is installed: fixtures differ 0.04 to 0.18 levels mean, max 21.
- The fold is applied to a pixel's mean winding, as in FreeType/stb: where two edges of overlapping or
  self-crossing loops share a pixel the coverage is wrong, by up to 230 of 255 in random overlapping polygons (two
  triangles XORed: kento 29, truth 227). Exact for windings in {0,1,2} nested loops. Kento's own traces stay
  within 21 on fixtures. The docs say "even-odd" with no caveat.
- Fuzz: 1,500 byte-mutated fixture traces: exit 0 or 1 only. Extreme numbers (30 digits, points at +-2^32 px,
  widths to 2^53): debug (overflow checks on) and release give the same exit, message and hash on 1,100 runs.
- Mutants: removing the y-clip x interpolation, or the y of the x-edge cuts, survives the unit tests; only the
  stage hashes (fixtures cross the frame at --size 333x250) kill them. No unit test clips at top or bottom.
- Cost beyond the doc (macOS aarch64, release; Wasmtime 51.0.1): the step count excludes parsing and scaling, so
  256 MiB of `l0 0` runs takes 1.8 s native, 7.0 s Wasm; 256 MiB of unit squares (`l1 0` then ` 0 1-1 0 0-1`)
  4.9 s native, 10.4 s Wasm, and neither is refused. Doc says 2^32 steps take 3.9 to 4.8 s "whichever work".
  Each `line()` also allocates a `Vec`.
- Memory: 7.2M empty layers (37 bytes each, 266 MB, canvas 10,000 x 10,000) is refused after 2 s at 1.19 GB
  native, 1.42 GB Wasm, against the doc's "most memory a drawing holds" 926 MB / 1,245 MB. Still far under 4 GiB.
  Parsed layers are all held before any is drawn.
- Reads wider than the schema: lower-case hex fills (shared `settings::Ink`), `layers: []`. Own size over
  u32::MAX is clamped, so the message names 4294967295.
- CLAUDE.md still names only the two-stage layout and the original as the untrusted input (Stage 1 left it too).
- The branch was not pushed at review time, so Linux hashes for the 20 `draw-` entries were untested.
