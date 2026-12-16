---
name: kento-wasm-notes
description: Stage 5 of the curve plan (curve stage hashes, Wasm CI job, KENTO_WASM harness, no-NaN doc claim) as verified, with how to re-check; dated 2026-12-16
metadata:
  type: project
---

Verified 2026-12-16 on 9ad477a (claude/curves-hashes); recheck if `tests/common/mod.rs`, `curve_hashed` in
tests/stages.rs or the `wasm` job in ci.yml has moved. See [[kento-curves-notes]].

- Wasm steps run locally as CI writes them (Rust 1.100.0, Wasmtime 51.0.1 from Homebrew, macOS aarch64): 164 + 6 unit
  tests in 21 s, 9 stage and 8 curve tests against `kento.wasm`. A logging `wasmtime` shim on PATH shows the stage
  test really starts the module (51 calls). `cargo clippy --target wasm32-wasip2 --all-targets -D warnings` is clean.
- All 76 curve hashes that are Python files (stage .txt, traces; the `-focus` trace when settings.json has its own
  focus) equal the sha256 of the committed Python file. The 12 others are the grids.
- Mutation: dropping the line/spray stage files in `curves` (src/lib.rs) fails the stage test unblessed but PASSES
  with `KENTO_BLESS=1`, and the bless writes the shorter list. The old curves.rs test asserted file-name equality;
  the new one only compares files kento wrote. Any "can't drift from Python" claim holds for content, not for the set.
- libtest hides a passing test's output, so "print a skip line" does not show in a Wasm job's results.
- Wasmtime releases: the `releases/latest` tag on GitHub can be an old line's patch (48.0.11 on 2026-12-04, minutes
  after 51.0.1). The bytecodealliance setup action adds the `v` itself, so `version: "51.0.1"` works (source read).
  It downloads by tag with no hash pin, unlike the SHA-pinned actions.
- The no-NaN claim in architecture.md holds for src/fit.rs (every `/` guarded: unit, simplify, corners, det, by_chord,
  reparameterise; `acos` argument clamped); `to_bits` is used for output only in `cubics_line`; no `total_cmp` or
  `partial_cmp` in src. Tolerance is 0 to 1e7 and detail 1 to 16 by validation, so no infinity either.
- No Actions run existed for the branch at review time (no PR, not pushed): Linux and the Wasm job were untested in CI.
