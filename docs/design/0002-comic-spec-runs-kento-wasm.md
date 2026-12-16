# ADR 0002 — comic-spec runs kento as `kento.wasm`, under the `wasmtime` package

**Status:** accepted   **Date:** 2026-12-16

## Context

comic-spec's tracer, `scripts/trace_art.py`, is to hand kento an artwork's grids and read back the trace. It
already runs `kento pixels` behind `--pixels kento`, as a subprocess, from a binary named by `$KENTO` or found on
the `PATH`. Before the curve stage is hooked up the same way, this records how comic-spec runs kento, since the
answer decides what kento releases and what every machine that traces must install.

The options are a native binary run as a subprocess, `kento.wasm` run by the `wasmtime` Python package, and kento
built as a Python extension with PyO3. Since the curve-fitting plan's Stage 5, CI builds kento for
`wasm32-wasip2` and holds `kento.wasm` to the same hashes and expected files as the native builds on Linux and
macOS.

Measured on macOS aarch64 on 2026-12-16, on comic-spec's largest artwork, *Sailing Boats — Night* (a 125.3 MP
original), at its `high` level: blocks 1,200 × 1,704, a key of 2,400 × 3,408, a line and a spray, from the
settings comic-spec's tracer gives. Times are the second of two runs; memory is the largest resident set.

| | native | `kento.wasm`, `wasmtime` CLI 51.0.1 | `kento.wasm`, `wasmtime` package 51.0.0 |
|---|---|---|---|
| `kento pixels` | 2.75 s, 0.87 GiB | 4.98 s, 0.98 GiB | 4.91 s, 1.05 GiB (the Python process) |
| `kento curves` | 0.20 s, 23 MiB | 0.29 s, 39 MiB | 0.28 s, 100 MiB (the Python process) |
| compiling the module | | 0.10 s, cached by the CLI | 0.09 s in each process, unless kept with `Component.serialize` |

All three made the same grids and the same 52,489-byte trace.

Near kento's limits, wasm32's 4 GiB of memory is the bound that matters, and the largest resident set
understates what Wasm uses of it: memory kento allocates and never touches counts against the 4 GiB but not
towards the resident set. So the memory each case needs in Wasm was found by lowering Wasmtime's
`max-memory-size` until the run failed. Both cases made the same grids natively and in Wasm.

| original, 12,000 × 12,500 | settings | time, native and Wasm | Wasm memory needed |
|---|---|---|---|
| 8-bit RGB | blocks and key 10,000 × 10,000, 16 inks, a line and a spray | 27.8 s, 31.4 s | 3.38 to 3.44 GiB |
| 16-bit RGBA | blocks 9,798 × 10,206 with 254 of 256 inks kept to boxes, key 10,000 × 10,000, a line and a spray | 26.3 s, 42.8 s | 2.91 to 2.94 GiB |

The `wasmtime` package (Bytecode Alliance; `Apache-2.0 WITH LLVM-exception` in its own PyPI metadata) installed
and ran on Python 3.15.3, though its classifiers stop at 3.14. Its wheels are about 9 MB for each of macOS
aarch64, Linux x86_64 and Linux aarch64. It runs `kento.wasm` as a WASI 0.2 component: `add_wasip2` on a
component linker, the folder granted with `WasiConfig.preopen_dir`, and the CLI's `wasi:cli/run` export called.

## Decision

comic-spec runs `kento.wasm` in process, through the `wasmtime` package, for both stages. It takes `kento.wasm`
from a kento release, pinned by SHA-256 as an original is. It grants kento only two folders: the one it works in,
and the original's, read-only (`preopen_dir` with `fs_mutable=False`).
`$KENTO` naming a native binary stays, for working on kento itself.

## Consequences

- One file serves every machine. The release builds it from its tag and holds it to the same hashes as the
  native builds before attaching it. No machine that traces needs Rust, and no native binary is shipped, signed
  or kept for each platform.
- The pixel stage takes about 1.8 times as long and the curve stage about 1.45 times: 5 s rather than 2.75 s for
  the largest artwork's pixels. A `--levels` run, which fits each try, pays the curve stage's share on each.
- comic-spec gains a dependency of about 9 MB, `wasmtime`, whose releases follow Wasmtime's own. It must be
  pinned, and a new version checked against the hashes before it is taken.
- Memory is capped at 4 GiB. The two cases measured near kento's limits fit, the larger with about 0.6 GiB to
  spare, but neither is shown to be the worst case. A later change that raises the limits, or the memory a
  stage needs, must be measured in Wasm too, with `max-memory-size`, not the resident set.
- WASI 0.2 carries only success or failure out of kento, so comic-spec reads why from kento's stderr, not from
  an exit code. An I/O error's message names WASI's error number (`os error 44`, not 2).
- kento must publish releases with `kento.wasm` attached: the backlog's first release becomes the first thing
  this needs.

## Alternatives considered

- A native binary, run as a subprocess — rejected as the default because every machine that traces would need
  Rust, or a binary per platform from each release, signed for macOS, and the binary it runs would not be the
  one CI hashed. It stays as the `$KENTO` override.
- `kento.wasm` under the `wasmtime` CLI, as a subprocess — rejected because it asks every machine to install the
  CLI as well, and gives nothing the package doesn't.
- PyO3 — rejected because it adds Python bindings to kento and a wheel per platform to build, for a workload of
  seconds whose start-up cost is already negligible.
