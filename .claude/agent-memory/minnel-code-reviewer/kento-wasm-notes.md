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

Stage 6 (claude/curves-hookup, b1ab971, 2026-12-16): release.yml, local `.github/actions/wasmtime`, ADR 0002.
- Peak RSS understates the 4 GiB cap in Wasm. The ADR's near-limits case (12,000 x 12,500 PNG, blocks and key
  10,000 x 10,000, 16 inks) shows 2.90 GiB RSS but `wasmtime run -W max-memory-size=N` bisects the real linear
  memory to between 3.375 and 3.5 GiB (fails at 3,623,878,656, passes at 3,758,096,384). macOS "peak memory
  footprint" (3.40 GiB) matches it; RSS does not (calloc'd fresh pages are never touched). Measure Wasm memory with
  `max-memory-size`, not `time -l` RSS. Notes' 16-bit RGBA largest-settings case is 3.75 GiB native RSS, so it
  likely exceeds 4 GiB in Wasm (derived, not run).
- Wasmtime 51.0.1 x86_64-linux asset digest on GitHub equals the hash in the action. `wasmtime run kento.wasm
  --version` passes the flag to the module. `wasmtime` PyPI 51.0.0: licence in METADATA is `Apache-2.0 WITH
  LLVM-exception`; wheels 8.2 MB (macOS arm64), 9.5 MB (manylinux1 x86_64), 8.5 MB (manylinux2014 aarch64).
- `gh api repos/<owner>/<repo>/immutable-releases` shows whether immutable releases are on (off here); on, attaching
  assets after publish would fail.
- A workflow's token-in-build-job and upload-recovery points came from /code-review; tag-triggered workflows can't
  be run before the first release, so say so in the report.

CI `stable` job (PR 61, 2026-12-19): RUSTUP_TOOLCHAIN=stable over rust-toolchain.toml. Verified from the run log
(`gh run view --job <id> --log`, filter the "Downloaded" noise): the install step printed rustc 1.100.1 and the
release tests (259 + 21 unit, 26 curves, 10 stages) ran on it. Branch protection on main requires only `test` x2 and
`wasm`; `stable`, `web`, `gallery` are advisory (`gh api repos/<o>/<r>/branches/main/protection`). The version check
`rustc --version` = `rustc +stable --version` is sound: if the env var were ignored the pin would differ from stable.
Local `stable` toolchain can lag the runner's (1.100.0 here vs 1.100.1), so a local run may not test the new compiler.
